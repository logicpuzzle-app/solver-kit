//! puzz.link URL を受け取り、数独 (npgenerator) / スリザーリンク (slitherlink-kit) /
//! ヤジリン (yajilin-kit) / ぬりかべ / 美術館 / ましゅ / へやわけ / 橋をかけろ / スターバトル / ぬりみさき(各 kit)を解いて、
//! 難易度判定つきの JSON を返す wasm バインディング。
//!
//! 難易度較正の出どころ: 数独は tmp/npgen-puzsq-sudoku-fit.md(puzsq 211 問)、
//! スリザーリンクとヤジリンは各 kit 側(1,585 問 / 8,814 問)。
//! モデル版はパズル種ごとに独立で、結果 JSON の difficulty_version が示す。
mod shikaku;
use shikaku::{is_shikaku, solve_shikaku, solve_shikaku_first, solve_shikaku_more, solve_shikaku_rating};
mod dbchoco;
use dbchoco::{is_dbchoco, solve_dbchoco, solve_dbchoco_first, solve_dbchoco_more, solve_dbchoco_rating};
mod lits;
use lits::{is_lits, solve_lits, solve_lits_first, solve_lits_more, solve_lits_rating};
mod shakashaka;
use shakashaka::{
    is_shakashaka, solve_shakashaka, solve_shakashaka_first, solve_shakashaka_more,
    solve_shakashaka_rating,
};

/// 手筋ソルバーに渡す上限の選び方(シャカシャカ・LITS・ダブルチョコ)。
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    /// 既定の上限。解ききれなければ `more_pending` を立てて返す。
    First,
    /// 上限なし。既定の上限で解ききれなかった盤面に使う。
    More,
    /// 既定の上限で解き、解ききれなければ続けて上限なしで解く(1 回の呼び出しで済ませるとき)。
    /// 上限なしでも解ききれなければ、既定の上限での結果を返す。
    Both,
}

mod nurimisaki;
use nurimisaki::{
    is_nurimisaki, solve_nurimisaki, solve_nurimisaki_first, solve_nurimisaki_rating,
    solve_nurimisaki_steps,
};
mod starbattle;
use starbattle::{is_starbattle, solve_starbattle, solve_starbattle_first, solve_starbattle_rating};

use serde::Serialize;
use wasm_bindgen::prelude::*;

use yajilin_kit::board::{to_id, Board};
use yajilin_kit::difficulty::{
    human_band as yj_band, human_difficulty as yj_difficulty,
    human_rating_hundredths as yj_rating_hundredths, HUMAN_DIFFICULTY_VERSION,
};
use yajilin_kit::puzzlink::decode_url as yj_decode_url;
use yajilin_kit::search::count_solutions;
use yajilin_kit::solution::extract_solution;
use yajilin_kit::solver::{
    run_all, SolveOptions, SolveStatus, HUMAN_DEEP_BUDGET, HUMAN_RESORT_BUDGET,
};

/// puzsq 較正 (2026-08-03) の手詰まりペナルティと★バンド閾値。
/// tmp/npgen-puzsq-sudoku-fit.md 参照。値を変えたら必ず再較正すること。
const SUDOKU_STUCK_PENALTY: f64 = 700.0;
const SUDOKU_BANDS: [f64; 4] = [887.0, 10404.0, 23257.0, 42401.0];

/// DP_eff → puzsq 1〜5 スケール(×100)の補間アンカー。yajilin-kit の
/// PUZSQ_RATING_POINTS と同じ流儀で、★の切り替わる境界(バンド閾値)を x.5 に置く。
/// 上端は較正コーパスの ★4/★5 上限(〜16万)を 5.49 に対応させた。
const SUDOKU_RATING_POINTS: [(f64, i32); 6] = [
    (0.0, 50),
    (887.0, 150),
    (10404.0, 250),
    (23257.0, 350),
    (42401.0, 450),
    (160000.0, 549),
];

/// DPN → puzsq 1〜5 スケール(×100)。境界は slitherlink-kit の band() の
/// バンド閾値(easy/medium/hard/expert/fiendish)。上端はバンド上限比を
/// 数独と揃えて 24,000 → 5.49。
const SLITHER_RATING_POINTS: [(f64, i32); 6] = [
    (0.0, 50),
    (396.0, 150),
    (1145.0, 250),
    (2412.0, 350),
    (7948.0, 450),
    (24000.0, 549),
];

/// アンカー列に沿った線形補間。範囲外は端の値に丸める。
fn interp_rating_hundredths(points: &[(f64, i32)], score: f64) -> i32 {
    if score <= points[0].0 {
        return points[0].1;
    }
    let last = points[points.len() - 1];
    if score >= last.0 {
        return last.1;
    }
    for i in 1..points.len() {
        let (x1, y1) = points[i];
        if score < x1 {
            let (x0, y0) = points[i - 1];
            return (f64::from(y0) + (score - x0) / (x1 - x0) * f64::from(y1 - y0)).round()
                as i32;
        }
    }
    last.1
}

/// 数独の難易度モデル版。v1 = puzsq 211 問での較正(tmp/npgen-puzsq-sudoku-fit.md)。
const SUDOKU_DIFFICULTY_VERSION: u32 = 1;
/// スリザーリンクの難易度モデル版。v1 = slitherlink-kit 同梱の 1,585 問較正。
const SLITHER_DIFFICULTY_VERSION: u32 = 1;

/// ヤジリンの唯一解判定の探索ノード上限(yajilin-kit CLI と同じ値)。
const YJ_UNIQUENESS_NODES: i32 = 250_000;

/// スリザーリンクの唯一解判定の探索ノード上限(slitherlink-kit CLI の既定値)。
const SL_UNIQUENESS_NODES: i32 = 200_000;

#[derive(Serialize)]
struct SudokuResult {
    kind: &'static str,
    size: usize,
    block_width: usize,
    block_height: usize,
    problem: Vec<i32>,
    /// 手筋ソルバーの到達盤面(手詰まりなら 0 が残る)
    solution: Vec<i32>,
    /// バックトラックで求めた完全解(解が存在するとき)
    full_solution: Option<Vec<i32>>,
    /// 厳密な解の個数: "0" / "1" / "2+" / "?"(探索上限到達)
    solutions: &'static str,
    answer_kind: &'static str,
    dp: f64,
    unsolved: usize,
    dp_eff: f64,
    stars: u32,
    /// puzsq 1〜5 スケールの推定 ×100(例: 387 = 3.87)
    rating_hundredths: i32,
    difficulty_version: u32,
}

/// 厳密な解数カウント(バックトラック、最小候補セル選択)。
/// 戻り値は (見つけた解の数(limit で打ち切り), 最初の解, 探索を打ち切ったか)。
fn count_sudoku_solutions(
    size: usize,
    units_of: &[Vec<usize>],
    units: &[Vec<usize>],
    problem: &[i32],
    limit: usize,
    node_cap: u64,
) -> (usize, Option<Vec<i32>>, bool) {
    let ncells = size * size;
    let full: u32 = if size >= 32 { u32::MAX } else { (1u32 << size) - 1 };
    // ユニットごとの使用済みマスク
    let mut used = vec![0u32; units.len()];
    let mut grid: Vec<i32> = problem.to_vec();
    for (cell, &v) in problem.iter().enumerate() {
        if v > 0 {
            let bit = 1u32 << (v - 1);
            for &u in &units_of[cell] {
                if used[u] & bit != 0 {
                    return (0, None, false); // 与えられたヒントが矛盾
                }
                used[u] |= bit;
            }
        }
    }
    let mut count = 0usize;
    let mut first: Option<Vec<i32>> = None;
    let mut nodes = 0u64;
    let mut aborted = false;

    fn rec(
        grid: &mut Vec<i32>,
        used: &mut Vec<u32>,
        units_of: &[Vec<usize>],
        full: u32,
        ncells: usize,
        limit: usize,
        node_cap: u64,
        count: &mut usize,
        first: &mut Option<Vec<i32>>,
        nodes: &mut u64,
        aborted: &mut bool,
    ) {
        if *count >= limit || *aborted {
            return;
        }
        *nodes += 1;
        if *nodes > node_cap {
            *aborted = true;
            return;
        }
        // 最小候補のセルを選ぶ
        let mut best_cell = usize::MAX;
        let mut best_mask = 0u32;
        let mut best_n = u32::MAX;
        for cell in 0..ncells {
            if grid[cell] != 0 {
                continue;
            }
            let mut mask = full;
            for &u in &units_of[cell] {
                mask &= !used[u];
            }
            let n = mask.count_ones();
            if n < best_n {
                best_n = n;
                best_cell = cell;
                best_mask = mask;
                if n <= 1 {
                    break;
                }
            }
        }
        if best_cell == usize::MAX {
            *count += 1;
            if first.is_none() {
                *first = Some(grid.clone());
            }
            return;
        }
        let mut mask = best_mask;
        while mask != 0 {
            let bit = mask & mask.wrapping_neg();
            mask ^= bit;
            let v = bit.trailing_zeros() as i32 + 1;
            grid[best_cell] = v;
            for &u in &units_of[best_cell] {
                used[u] |= bit;
            }
            rec(grid, used, units_of, full, ncells, limit, node_cap, count, first, nodes, aborted);
            for &u in &units_of[best_cell] {
                used[u] &= !bit;
            }
            grid[best_cell] = 0;
            if *count >= limit || *aborted {
                return;
            }
        }
    }
    rec(
        &mut grid, &mut used, units_of, full, ncells, limit, node_cap,
        &mut count, &mut first, &mut nodes, &mut aborted,
    );
    (count, first, aborted)
}

/// 行・列・ブロックのユニットを構築する。
fn sudoku_units(size: usize, bw: usize, bh: usize) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let mut units: Vec<Vec<usize>> = Vec::new();
    for r in 0..size {
        units.push((0..size).map(|c| r * size + c).collect());
    }
    for c in 0..size {
        units.push((0..size).map(|r| r * size + c).collect());
    }
    for br in (0..size).step_by(bh) {
        for bc in (0..size).step_by(bw) {
            units.push(
                (0..bh)
                    .flat_map(|dr| (0..bw).map(move |dc| (br + dr) * size + bc + dc))
                    .collect(),
            );
        }
    }
    let mut units_of = vec![Vec::new(); size * size];
    for (ui, u) in units.iter().enumerate() {
        for &cell in u {
            units_of[cell].push(ui);
        }
    }
    (units_of, units)
}

#[derive(Serialize)]
struct YajilinClue {
    x: i32,
    y: i32,
    dir: i32,
    num: i32,
}

/// 手順の 1 手。線と線なしは、左のマス(横)または上のマス(縦)で表す。
#[derive(Serialize)]
struct YajilinStep {
    /// 手筋の種類(yajilin-kit の STEP_*)
    kind: u8,
    /// その手筋の段階(1〜9)
    level: u8,
    /// 基本手筋の手かどうか(画面でまとめて進める)
    basic: bool,
    blacks: Vec<[i32; 2]>,
    whites: Vec<[i32; 2]>,
    hlines: Vec<[i32; 2]>,
    vlines: Vec<[i32; 2]>,
    hbars: Vec<[i32; 2]>,
    vbars: Vec<[i32; 2]>,
    /// キットが記録した理由(日本語の名前)
    reasons: Vec<&'static str>,
}

fn yajilin_steps(steps: &[yajilin_kit::solver::SolveStep]) -> Vec<YajilinStep> {
    let cells =
        |cells: &[yajilin_kit::position::Position]| cells.iter().map(|p| [p.x, p.y]).collect();
    steps
        .iter()
        .map(|step| YajilinStep {
            kind: step.kind,
            level: step.level,
            basic: step.kind == yajilin_kit::solver::STEP_BASIC,
            blacks: cells(&step.blacks),
            whites: cells(&step.whites),
            hlines: cells(&step.horizontal_lines),
            vlines: cells(&step.vertical_lines),
            hbars: cells(&step.horizontal_bars),
            vbars: cells(&step.vertical_bars),
            reasons: step.reasons.clone(),
        })
        .collect()
}

#[derive(Serialize)]
struct YajilinResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    clues: Vec<YajilinClue>,
    blacks: Vec<[i32; 2]>,
    /// (x,y) と (x+1,y) を結ぶ線
    hlines: Vec<[i32; 2]>,
    /// (x,y) と (x,y+1) を結ぶ線
    vlines: Vec<[i32; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    band: &'static str,
    /// puzsq 1〜5 スケールの推定 ×100(唯一解でないときは None)
    rating_hundredths: Option<i32>,
    /// 解くのに要ったいちばん上の手筋の段階(1〜10。10 は手筋では未完)。難易度を測っていないときは 0。
    level: u8,
    /// 1 段めの結果でだけ真。答えと解の数は出ていて、難易度を測っている。
    rating_pending: bool,
    /// 盤面が大きすぎて難易度を測らなかったとき真。
    rating_skipped: bool,
    /// 人間の手筋で解ききれたときの手順。1 段めの結果と、解ききれなかったときは None。
    steps: Option<Vec<YajilinStep>>,
    /// 難易度モデルの版(yajilin-kit の HUMAN_DIFFICULTY_VERSION)
    difficulty_version: u32,
}

/// 難易度を測る盤面の大きさの上限(マス数)。較正に使った盤面の範囲で、これより大きいと測定に何十分もかかる。
const YJ_RATING_MAX_CELLS: i32 = 1300;

thread_local! {
    /// 1 段めの結果。続けて同じ入力で 2 段めが呼ばれたら、解き直さずにこれを使う。
    static YAJILIN_COUNTED: std::cell::RefCell<Option<(String, YajilinResult)>> =
        const { std::cell::RefCell::new(None) };
}

#[derive(Serialize)]
struct SlitherResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    /// マスごとのヒント(-1 はなし)
    clues: Vec<i8>,
    /// 点 (x,y)-(x+1,y) の線
    hlines: Vec<[usize; 2]>,
    /// 点 (x,y)-(x,y+1) の線
    vlines: Vec<[usize; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    /// 盤面サイズ・0ヒント率で正規化したスコア(バンドはこちらで判定)
    dpn: f64,
    band: &'static str,
    stars: u32,
    /// puzsq 1〜5 スケールの推定 ×100(例: 314 = 3.14)
    rating_hundredths: i32,
    difficulty_version: u32,
}

fn solve_slitherlink(input: &str) -> Result<String, String> {
    use slitherlink_kit::difficulty::{
        band as sl_band, clue_counts, difficulty as sl_difficulty, normalized_difficulty,
    };
    use slitherlink_kit::engine::EdgeState;
    use slitherlink_kit::puzzlink::decode_url as sl_decode_url;
    use slitherlink_kit::search::count_solutions as sl_count_solutions;
    use slitherlink_kit::solver::{
        run_all as sl_run_all, SolveOptions as SlOptions, SolveStatus as SlStatus,
    };

    let board = sl_decode_url(input)?;
    let outcome = sl_run_all(
        &board,
        None,
        SlOptions {
            no_trial: false,
            max_passes: 0,
            no_local_pattern: false,
        },
    );
    let dp = sl_difficulty(&outcome);
    let (zero_clues, total_clues) = clue_counts(&board.clues);
    let dpn = normalized_difficulty(i64::from(dp), board.clues.len(), zero_clues, total_clues);
    let status = match outcome.status {
        SlStatus::Completed => "COMPLETED",
        SlStatus::Stopped => "STOPPED",
        SlStatus::Broken => "BROKEN",
    };
    // 完解 = 手筋(すべて健全)で一意性が証明済み。手詰まりのときだけ探索する。
    let solutions = if outcome.status == SlStatus::Completed {
        "1"
    } else {
        let counted = sl_count_solutions(&board, 2, SL_UNIQUENESS_NODES);
        if counted.aborted {
            "?"
        } else {
            match counted.solutions.len() {
                0 => "0",
                1 => "1",
                _ => "2+",
            }
        }
    };
    let mut hlines = Vec::new();
    let mut vlines = Vec::new();
    let edges = outcome.answer.edges();
    for y in 0..=board.rows {
        for x in 0..board.cols {
            if edges[board.h_id(x, y)] == EdgeState::Line {
                hlines.push([x, y]);
            }
        }
    }
    for y in 0..board.rows {
        for x in 0..=board.cols {
            if edges[board.v_id(x, y)] == EdgeState::Line {
                vlines.push([x, y]);
            }
        }
    }
    let band_name = sl_band(dpn);
    let stars = match band_name {
        "intro" | "easy" => 1,
        "medium" => 2,
        "hard" => 3,
        "expert" => 4,
        _ => 5,
    };
    let out = SlitherResult {
        kind: "slitherlink",
        cols: board.cols,
        rows: board.rows,
        clues: board.clues.clone(),
        hlines,
        vlines,
        status,
        solutions,
        dp,
        dpn,
        band: band_name,
        stars,
        rating_hundredths: interp_rating_hundredths(&SLITHER_RATING_POINTS, dpn),
        difficulty_version: SLITHER_DIFFICULTY_VERSION,
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

fn strip_query(input: &str) -> &str {
    let text = input.trim();
    match text.find('?') {
        Some(at) => &text[at + 1..],
        None => text,
    }
}

/// pzpr の Number16 デコード(variety-common/Encode.js 準拠、盤面値の範囲のみ)。
fn decode_number16(body: &str, ncells: usize) -> Result<Vec<i32>, String> {
    let chars: Vec<char> = body.chars().collect();
    let mut cells = vec![0i32; ncells];
    let mut c = 0usize;
    let mut i = 0usize;
    let hex = |slice: &[char]| -> Result<i32, String> {
        let text: String = slice.iter().collect();
        i32::from_str_radix(&text, 16).map_err(|_| format!("不正なエンコード: {text}"))
    };
    while i < chars.len() && c < ncells {
        let ca = chars[i];
        if ca.is_ascii_hexdigit() {
            cells[c] = ca.to_digit(16).unwrap() as i32;
            i += 1;
            c += 1;
        } else if ca == '-' {
            if i + 3 > chars.len() {
                return Err("エンコードが途中で切れています".into());
            }
            cells[c] = hex(&chars[i + 1..i + 3])?;
            i += 3;
            c += 1;
        } else if ca == '.' {
            return Err("『?』ヒント入りの盤面には対応していません".into());
        } else if ('g'..='z').contains(&ca) {
            c += ca.to_digit(36).unwrap() as usize - 15;
            i += 1;
        } else {
            i += 1;
        }
    }
    Ok(cells)
}

fn sudoku_stars(dp_eff: f64) -> u32 {
    let mut stars = 1;
    for cut in SUDOKU_BANDS {
        if dp_eff >= cut {
            stars += 1;
        }
    }
    stars
}

fn solve_sudoku(query: &str) -> Result<String, String> {
    let parts: Vec<&str> = query.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() < 4 {
        return Err("sudoku/幅/高さ/盤面 の形式ではありません".into());
    }
    let w: usize = parts[1].parse().map_err(|_| "サイズが読めません".to_string())?;
    let h: usize = parts[2].parse().map_err(|_| "サイズが読めません".to_string())?;
    if w != h {
        return Err(format!("{w}x{h}: 正方形の盤面のみ対応しています"));
    }
    let size = w;
    // ブロック分割: 平方数はデフォルト(√n×√n)、6x6 のみ横3×縦2
    let (block_kind, bw, bh) = match size {
        4 | 9 | 16 | 25 => (0u32, 0usize, 0usize),
        6 => (1u32, 3usize, 2usize),
        _ => return Err(format!("{size}x{size} のブロック分割には対応していません")),
    };
    let body = parts[3..].join("/");
    let problem = decode_number16(&body, size * size)?;
    if problem.iter().all(|&v| v == 0) {
        return Err("盤面が空です".into());
    }
    if problem.iter().any(|&v| v > size as i32) {
        return Err("盤面の数字がサイズを超えています".into());
    }
    // 厳密な解数を先に数える(npgen の answer_kind は生成用の手筋ベース判定のため)
    let (real_bw, real_bh) = if block_kind == 0 {
        let root = (size as f64).sqrt() as usize;
        (root, root)
    } else {
        (bw, bh)
    };
    let (units_of, units) = sudoku_units(size, real_bw, real_bh);
    let (count, first, aborted) =
        count_sudoku_solutions(size, &units_of, &units, &problem, 2, 5_000_000);
    if !aborted && count == 0 {
        return Err("解がありません".into());
    }
    let result = npgen::solve_puzzle(
        size as u32,
        problem.clone(),
        block_kind,
        bw as u32,
        bh as u32,
        Vec::new(),
        Vec::new(),
        true,  // vertical
        true,  // horizontal
        false, // diagonal
        false,
        0,   // seed
        127, // 全手筋
        7,   // 全一意性判定
    )
    .map_err(|_| "解けませんでした".to_string())?;

    let solution = result.solution();
    let unsolved = solution.iter().filter(|&&v| v == 0).count();
    let dp = result.difficulty();
    let dp_eff = dp + SUDOKU_STUCK_PENALTY * unsolved as f64;
    let answer_kind = match result.answer_kind() {
        0 => "unique",
        1 => "no_answer",
        2 => "multiple",
        3 => "irregular",
        _ => "no_judge",
    };
    let solutions = if aborted {
        "?"
    } else {
        match count {
            0 => "0",
            1 => "1",
            _ => "2+",
        }
    };
    let out = SudokuResult {
        kind: "sudoku",
        size,
        block_width: real_bw,
        block_height: real_bh,
        problem,
        solution,
        full_solution: first,
        solutions,
        answer_kind,
        dp,
        unsolved,
        dp_eff,
        stars: sudoku_stars(dp_eff),
        rating_hundredths: interp_rating_hundredths(&SUDOKU_RATING_POINTS, dp_eff),
        difficulty_version: SUDOKU_DIFFICULTY_VERSION,
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

fn yajilin_answers(board: &Board, status: SolveStatus) -> &'static str {
    if status == SolveStatus::Completed {
        return "1";
    }
    let found = count_solutions(board, 2, YJ_UNIQUENESS_NODES);
    if found.aborted {
        return "?";
    }
    match found.solutions.len() {
        0 => "0",
        1 => "1",
        _ => "2+",
    }
}

/// 答えの黒マスと線を、画面に渡す形(黒マス、横の線、縦の線)に直す。
type YajilinMarks = (Vec<[i32; 2]>, Vec<[i32; 2]>, Vec<[i32; 2]>);

fn yajilin_marks(board: &Board, answer: &yajilin_kit::answer_model::AnswerModel) -> YajilinMarks {
    let solution = extract_solution(answer);
    let mut blacks = Vec::new();
    let mut hlines = Vec::new();
    let mut vlines = Vec::new();
    for y in 0..board.rows {
        for x in 0..board.cols {
            let id = to_id(yajilin_kit::position::Position { x, y });
            if solution.blacks.contains(&id) {
                blacks.push([x, y]);
            }
            if solution.horizontal.contains(&id) {
                hlines.push([x, y]);
            }
            if solution.vertical.contains(&id) {
                vlines.push([x, y]);
            }
        }
    }
    (blacks, hlines, vlines)
}

fn yajilin_status(status: SolveStatus) -> &'static str {
    match status {
        SolveStatus::Completed => "COMPLETED",
        SolveStatus::Stopped => "STOPPED",
        SolveStatus::Broken => "BROKEN",
    }
}

/// 1 段め: 3 つの移植で共通の解き方で答えと解の数を出す。難易度はまだ測らない。
fn count_yajilin(input: &str) -> Result<YajilinResult, String> {
    let board = yj_decode_url(input)?;
    let outcome = run_all(
        &board,
        None,
        SolveOptions {
            human: false,
            no_trial: false,
            max_passes: 0,
            human_deep_budget: 0,
            human_resort_budget: 0,
        },
    );
    let solutions = yajilin_answers(&board, outcome.status);

    let mut clues = Vec::new();
    for y in 0..board.rows {
        for x in 0..board.cols {
            let cell = board.cell[(y * board.cols + x) as usize];
            if cell.qnum != -1 {
                clues.push(YajilinClue {
                    x,
                    y,
                    dir: cell.qdir,
                    num: cell.qnum,
                });
            }
        }
    }
    let (blacks, hlines, vlines) = yajilin_marks(&board, &outcome.answer);
    // 解の数を決めきれなかった盤面も、手筋で解ききれれば唯一解と分かるので、測定に回す。
    let rateable = solutions == "1" || solutions == "?";
    let skipped = rateable && board.cols * board.rows > YJ_RATING_MAX_CELLS;
    Ok(YajilinResult {
        kind: "yajilin",
        cols: board.cols,
        rows: board.rows,
        clues,
        blacks,
        hlines,
        vlines,
        status: yajilin_status(outcome.status),
        solutions,
        dp: 0,
        band: "",
        rating_hundredths: None,
        level: 0,
        rating_pending: rateable && !skipped,
        rating_skipped: skipped,
        steps: None,
        difficulty_version: HUMAN_DIFFICULTY_VERSION,
    })
}

/// 2 段め: 人間の手筋の段階で解き直して難易度を測る。1 段めが解ききれなかった盤面は、こちらの答えに差し替える。
fn rate_yajilin(input: &str, mut out: YajilinResult) -> YajilinResult {
    if !out.rating_pending {
        return out;
    }
    out.rating_pending = false;
    let Ok(board) = yj_decode_url(input) else {
        return out;
    };
    let outcome = run_all(
        &board,
        None,
        SolveOptions {
            human: true,
            no_trial: false,
            max_passes: 0,
            human_deep_budget: HUMAN_DEEP_BUDGET,
            human_resort_budget: HUMAN_RESORT_BUDGET,
        },
    );
    match outcome.status {
        SolveStatus::Broken => return out,
        // 手筋で解ききれた盤面は唯一解。
        SolveStatus::Completed => out.solutions = "1",
        SolveStatus::Stopped => {}
    }
    if out.status != "COMPLETED" {
        let (blacks, hlines, vlines) = yajilin_marks(&board, &outcome.answer);
        out.blacks = blacks;
        out.hlines = hlines;
        out.vlines = vlines;
        out.status = yajilin_status(outcome.status);
    }
    if out.solutions != "1" {
        return out;
    }
    let score = yj_difficulty(&outcome, &board);
    out.dp = score;
    out.band = yj_band(score);
    out.rating_hundredths = Some(yj_rating_hundredths(score));
    out.level = outcome.stats.human_level;
    if outcome.status == SolveStatus::Completed {
        out.steps = Some(yajilin_steps(&outcome.steps));
    }
    out
}

fn solve_yajilin(input: &str) -> Result<String, String> {
    let out = count_yajilin(input)?;
    serde_json::to_string(&rate_yajilin(input, out)).map_err(|e| e.to_string())
}

fn solve_yajilin_first(input: &str) -> Result<String, String> {
    let mut out = count_yajilin(input)?;
    // 先に返すのは、唯一解で解答図ができあがっているときだけ。途中までの図は、測り終えてからまとめて返す。
    if out.rating_pending && !(out.solutions == "1" && out.status == "COMPLETED") {
        out = rate_yajilin(input, out);
    }
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    YAJILIN_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), out));
    });
    Ok(json)
}

fn solve_yajilin_rating(input: &str) -> Result<String, String> {
    let kept = YAJILIN_COUNTED.with(|slot| slot.borrow_mut().take());
    let out = match kept {
        Some((kept_input, out)) if kept_input == input => out,
        _ => count_yajilin(input)?,
    };
    serde_json::to_string(&rate_yajilin(input, out)).map_err(|e| e.to_string())
}

fn is_yajilin(query: &str) -> bool {
    // バリアント(yajilin/b/... など)は数字でない区分が挟まる
    query.starts_with("yajilin/")
}

#[derive(Serialize)]
struct NurikabeResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    /// マスごとのヒント(-1 はなし、-2 は `?`)
    clues: Vec<i32>,
    /// かべ(黒)のマス
    blacks: Vec<[i32; 2]>,
    /// シマ(白)と確定したマス。ヒントのマスは含まない
    whites: Vec<[i32; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    /// 解くのに要った読みの段階(1〜8)。難易度スコアの主軸
    level: u8,
    /// 手筋も仮置きも尽きて残った未確定マス
    unknown: usize,
    /// 格子点の余裕(2×数字の和 + 2×数字の個数 − 内側の格子点の数)。数えられない盤面では None
    lattice_slack: Option<i32>,
    /// 格子点の勘定で確定したマスの数
    lattice_cells: i32,
    /// かべの数の余裕(かべのマス数 + 1 + 横 + 縦 − 各シマを囲む最小の長方形のタテ + ヨコ の合計)。
    /// 数えられない盤面では None
    wall_count_slack: Option<i32>,
    /// かべの数の勘定で確定したマスの数
    wall_count_cells: i32,
    /// 余裕の割り振り(かべの数の余裕をどのシマが使うかの場合分け)で調べた枝の数
    split_branches: i32,
    /// puzsq 1〜5 スケールの推定 ×100(唯一解でないときは None)
    rating_hundredths: Option<i32>,
    difficulty_version: u32,
}

/// ぬりかべの唯一解判定の探索ノード上限。
///
/// CLI は 2,000 万を使うが、ここは応答性を優先して 200 万にしてある。
/// 手筋が途中までしか埋められなかった問題は枝刈りが効かず、2,000 万だと
/// 45 秒かかることがあった。200 万なら最大 4.5 秒で、打ち切りになる問題の数は変わらない。
/// 打ち切ったら "?" を返し、難易度は出さない。
const NURIKABE_SEARCH_NODES: usize = 2_000_000;

/// 美術館の一意性判定に使うノード上限。手が尽きたときだけ走る。
const AKARI_SEARCH_NODES: u64 = 2_000_000;

fn solve_nurikabe(input: &str) -> Result<String, String> {
    use nurikabe_kit::difficulty::{
        difficulty as nk_difficulty, puzsq_rating_hundredths as nk_rating, DIFFICULTY_VERSION as NK_VERSION,
    };
    use nurikabe_kit::puzzlink::decode_url as nk_decode_url;
    use nurikabe_kit::search::count_solutions_from as nk_count_from;
    use nurikabe_kit::solver::{run_all as nk_run_all, SolveOptions as NkOptions, SolveStatus as NkStatus};

    let board = nk_decode_url(input)?;
    let outcome = nk_run_all(&board, NkOptions::default());
    let score = nk_difficulty(&outcome);
    let status = match outcome.status {
        NkStatus::Completed => "COMPLETED",
        NkStatus::Stopped => "STOPPED",
        NkStatus::Broken => "BROKEN",
    };

    // 手筋の確定はすべて健全な推論なので、どの解もそれを満たす。
    // よって途中盤面から探索を始めてよく、枝刈りが効いて桁違いに速い
    // (10x10 で 11 秒 → 25 ミリ秒)。
    //
    // 矛盾を見つけたときは解が無いことが確定しているので、探索そのものを省く。
    // ここで最初から数え直すと、解の無い大盤面で 2 分以上かかっていた。
    let solutions = if outcome.status == NkStatus::Broken {
        "0"
    } else {
        let found = nk_count_from(&board, &outcome.answer, 2, NURIKABE_SEARCH_NODES);
        if found.aborted {
            "?"
        } else {
            match found.solutions.len() {
                0 => "0",
                1 => "1",
                _ => "2+",
            }
        }
    };

    let clues = board.clues.clone();
    let mut blacks = Vec::new();
    let mut whites = Vec::new();
    for index in 0..board.cell_count() {
        let (x, y) = board.position(index);
        if outcome.answer.is_black(index) {
            blacks.push([x, y]);
        } else if outcome.answer.is_white(index) && !board.is_clue(x, y) {
            whites.push([x, y]);
        }
    }

    let lattice_cells = [nurikabe_kit::reasons::LATTICE_TIGHT, nurikabe_kit::reasons::LATTICE_SHORT]
        .iter()
        .map(|reason| outcome.recorder.counts.get(reason).copied().unwrap_or(0))
        .sum();

    let wall_count_cells = [
        nurikabe_kit::reasons::WALL_COUNT_REACH,
        nurikabe_kit::reasons::WALL_COUNT_RIM,
        nurikabe_kit::reasons::WALL_COUNT_FILL,
    ]
    .iter()
    .map(|reason| outcome.recorder.counts.get(reason).copied().unwrap_or(0))
    .sum();

    let out = NurikabeResult {
        kind: "nurikabe",
        cols: board.cols,
        rows: board.rows,
        clues,
        blacks,
        whites,
        status,
        solutions,
        dp: score,
        level: outcome.level,
        unknown: outcome.answer.unknown_count(),
        lattice_slack: nurikabe_kit::techniques::lattice::slack(&board),
        lattice_cells,
        wall_count_slack: nurikabe_kit::techniques::wall_count::root_slack(&board),
        wall_count_cells,
        split_branches: outcome.stats.split_branches,
        // 「一意でないと分かった」ときだけ評価を伏せる。数えきれなかった(`?`)のは
        // 複数あるという証拠ではないので、評価は出す(CLI と同じ規則)。
        rating_hundredths: (solutions != "2+" && solutions != "0").then(|| nk_rating(score)),
        difficulty_version: NK_VERSION,
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct AkariResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    /// マスごとの中身(-1 は白マス、-2 は数字なしのかべ、0〜4 は数字つきのかべ)
    cells: Vec<i32>,
    /// 照明を置くマス
    lamps: Vec<[i32; 2]>,
    /// 照明を置かないと確定した白マス
    empties: Vec<[i32; 2]>,
    /// 照明に照らされているマス。照射は照明の配置から導く派生量
    lit: Vec<[i32; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    /// 解くのに要った読みの段階(1〜8)。難易度スコアの主軸
    level: u8,
    unknown: usize,
    rating_hundredths: Option<i32>,
    difficulty_version: u32,
}

fn solve_akari(input: &str) -> Result<String, String> {
    use akari_kit::difficulty::{
        difficulty as ak_difficulty, puzsq_rating_hundredths as ak_rating,
        DIFFICULTY_VERSION as AK_VERSION,
    };
    use akari_kit::puzzlink::decode_url as ak_decode_url;
    use akari_kit::search::count_solutions_from as ak_count_from;
    use akari_kit::solver::{
        run_all as ak_run_all, SolveOptions as AkOptions, SolveStatus as AkStatus,
    };

    let board = ak_decode_url(input)?;
    let outcome = ak_run_all(&board, AkOptions::default());
    let score = ak_difficulty(&outcome);
    let status = match outcome.status {
        AkStatus::Completed => "COMPLETED",
        AkStatus::Stopped => "STOPPED",
        AkStatus::Broken => "BROKEN",
    };

    // 手筋がすべて健全な演繹である以上、完解できたなら解は一意。
    // だから探索が要るのは手が尽きたときだけで、そこも途中盤面から始めれば速い。
    let solutions = match outcome.status {
        AkStatus::Completed => "1",
        AkStatus::Broken => "0",
        AkStatus::Stopped => {
            let found = ak_count_from(&board, outcome.answer.clone(), 2, AKARI_SEARCH_NODES);
            if found.aborted {
                "?"
            } else {
                match found.solutions.len() {
                    0 => "0",
                    1 => "1",
                    _ => "2+",
                }
            }
        }
    };

    let lit_flags = outcome.answer.lit(&board);
    let mut lamps = Vec::new();
    let mut empties = Vec::new();
    let mut lit = Vec::new();
    for index in 0..board.cell_count() {
        let (x, y) = board.position(index);
        if board.is_wall(index) {
            continue;
        }
        if outcome.answer.is_lamp(index) {
            lamps.push([x, y]);
        } else if outcome.answer.is_empty(index) {
            empties.push([x, y]);
        }
        if lit_flags[index] {
            lit.push([x, y]);
        }
    }

    let out = AkariResult {
        kind: "akari",
        cols: board.cols,
        rows: board.rows,
        cells: board.cells.clone(),
        lamps,
        empties,
        lit,
        status,
        solutions,
        dp: score,
        level: outcome.level,
        unknown: outcome.answer.unknown_count(),
        // 「一意でないと分かった」ときだけ評価を伏せる。数えきれなかった(`?`)のは
        // 複数あるという証拠ではないので、評価は出す(CLI と同じ規則)。
        rating_hundredths: (solutions != "2+" && solutions != "0").then(|| ak_rating(score)),
        difficulty_version: AK_VERSION,
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

const MASYU_SEARCH_NODES: u64 = 2_000_000;

#[derive(Serialize)]
struct MasyuResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    /// 白丸のマス
    whites: Vec<[i32; 2]>,
    /// 黒丸のマス
    blacks: Vec<[i32; 2]>,
    /// 線の入った水平辺(左側のマスの座標)
    hlines: Vec<[i32; 2]>,
    /// 線の入った垂直辺(上側のマスの座標)
    vlines: Vec<[i32; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    /// 解くのに要った読みの段階(1〜7)。難易度スコアの主軸
    level: u8,
    /// 未確定の辺の数(ましゅの確定率の分母はマスではなく辺)
    unknown: usize,
    rating_hundredths: Option<i32>,
    difficulty_version: u32,
}

fn solve_masyu(input: &str) -> Result<String, String> {
    use masyu_kit::board::{BLACK, DOWN, NO_EDGE, RIGHT, WHITE};
    use masyu_kit::difficulty::{difficulty as ms_difficulty, DIFFICULTY_VERSION as MS_VERSION};
    use masyu_kit::puzzlink::decode_url as ms_decode_url;
    use masyu_kit::search::count_solutions_from as ms_count_from;
    use masyu_kit::solver::{
        run_all as ms_run_all, SolveOptions as MsOptions, SolveStatus as MsStatus,
    };

    let board = ms_decode_url(input)?;
    let outcome = ms_run_all(&board, MsOptions::default());
    let score = ms_difficulty(&outcome);
    let status = match outcome.status {
        MsStatus::Completed => "COMPLETED",
        MsStatus::Stopped => "STOPPED",
        MsStatus::Broken => "BROKEN",
    };

    // 手筋がすべて健全な演繹である以上、完解できたなら解は一意。
    // だから探索が要るのは手が尽きたときだけで、そこも途中盤面から始めれば速い。
    let solutions = match outcome.status {
        MsStatus::Completed => "1",
        MsStatus::Broken => "0",
        MsStatus::Stopped => {
            let found = ms_count_from(&board, outcome.answer.clone(), 2, MASYU_SEARCH_NODES);
            if found.aborted {
                "?"
            } else {
                match found.solutions.len() {
                    0 => "0",
                    1 => "1",
                    _ => "2+",
                }
            }
        }
    };

    let mut whites = Vec::new();
    let mut blacks = Vec::new();
    let mut hlines = Vec::new();
    let mut vlines = Vec::new();
    for cell in 0..board.cell_count() {
        let (x, y) = board.position(cell);
        match board.at(cell) {
            WHITE => whites.push([x as i32, y as i32]),
            BLACK => blacks.push([x as i32, y as i32]),
            _ => {}
        }
        for (dir, out) in [(RIGHT, &mut hlines), (DOWN, &mut vlines)] {
            let edge = board.incident(cell)[dir];
            if edge != NO_EDGE && outcome.answer.is_line(edge) {
                out.push([x as i32, y as i32]);
            }
        }
    }

    let out = MasyuResult {
        kind: "masyu",
        cols: board.cols as i32,
        rows: board.rows as i32,
        whites,
        blacks,
        hlines,
        vlines,
        status,
        solutions,
        dp: score,
        level: outcome.level,
        unknown: outcome.answer.unknown_count(),
        // 「一意でないと分かった」ときだけ評価を伏せる。数えきれなかった(`?`)のは
        // 複数あるという証拠ではないので、評価は出す(CLI と同じ規則)。
        rating_hundredths: (solutions != "2+" && solutions != "0")
            .then(|| masyu_kit::rating::rating_hundredths(&board, &outcome)),
        difficulty_version: MS_VERSION,
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

/// へやわけの一意性判定に使うノード上限。手が尽きたときだけ走る(CLI と同じ値)。
const HEYAWAKE_SEARCH_NODES: u64 = 2_000_000;

#[derive(Serialize)]
struct HeyawakeTechnique {
    level: u8,
    key: &'static str,
    extent: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum HeyawakeSeed {
    Room(Vec<[i32; 2]>),
    Window(Vec<[i32; 2]>),
    Cell([i32; 2]),
}

#[derive(Serialize)]
struct HeyawakeStep {
    #[serde(flatten)]
    technique: HeyawakeTechnique,
    #[serde(skip_serializing_if = "Option::is_none")]
    rule: Option<char>,
    cells: Vec<[i32; 3]>,
    seed: Option<HeyawakeSeed>,
    assume: Vec<[i32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rounds: Option<usize>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    borrowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    region_penalty: Option<serde_json::Value>,
}

fn heyawake_steps(
    board: &heyawake_kit::board::Board,
    moves: &[heyawake_kit::human::driver::Move],
) -> Vec<HeyawakeStep> {
    use heyawake_kit::answer_model::CellState;
    use heyawake_kit::human::driver::Seed;

    let position = |cell| {
        let (x, y) = board.position(cell);
        [x, y]
    };
    let colours = |cells: &[(usize, CellState)]| {
        cells
            .iter()
            .map(|&(cell, state)| {
                let [x, y] = position(cell);
                [x, y, i32::from(state == CellState::Black)]
            })
            .collect()
    };
    let mut decided = vec![false; board.cell_count()];
    moves
        .iter()
        .map(|step| {
            let (level, extent, _, key) = step.rated_technique(board);
            let mut windows: Vec<_> = step
                .region_windows()
                .flat_map(|id| board.windows()[id].iter().copied())
                .collect();
            let region = step.region_penalty_info(board);
            let seed = if let Some(info) = &region {
                Some(HeyawakeSeed::Window(info.cells.clone()))
            } else if windows.is_empty() {
                match step.seed() {
                    Seed::Room(room) => Some(HeyawakeSeed::Room(
                        board
                            .room(room)
                            .cells
                            .iter()
                            .copied()
                            .filter(|&cell| !step.uses_remaining_shape() || !decided[cell])
                            .map(position)
                            .collect(),
                    )),
                    Seed::Window(window) => Some(HeyawakeSeed::Window(
                        board.windows()[window]
                            .iter()
                            .copied()
                            .map(position)
                            .collect(),
                    )),
                    Seed::Cell(cell) => Some(HeyawakeSeed::Cell(position(cell))),
                    Seed::Board => None,
                }
            } else {
                windows.sort_unstable();
                windows.dedup();
                Some(HeyawakeSeed::Window(
                    windows.into_iter().map(position).collect(),
                ))
            };
            for &(cell, _) in step.cells() {
                decided[cell] = true;
            }
            let (assumption, rounds) = match key {
                "short_read" | "either_way" | "cell_assumption" | "cases" | "whole_board" => {
                    step.failed_assumption()
                }
                _ => (&[][..], None),
            };
            HeyawakeStep {
                technique: HeyawakeTechnique { level, key, extent },
                rule: step
                    .stage()
                    .strip_prefix("H1")
                    .and_then(|rule| rule.chars().next()),
                cells: colours(step.cells()),
                seed,
                assume: colours(assumption),
                rounds,
                borrowed: key == "borrowed",
                region_penalty: region.map(|info| serde_json::json!({
                    "cells": info.cells, "room_count": info.room_count,
                    "P": info.p, "N": info.n, "rest": info.rest, "reasons": info.reasons
                })),
            }
        })
        .collect()
}

#[derive(Serialize)]
struct HeyawakeResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    /// 左右に隣り合うマスの間に部屋の境界があるか。行優先で `rows * (cols - 1)` 個
    vborders: Vec<u8>,
    /// 上下に隣り合うマスの間に部屋の境界があるか。行優先で `(rows - 1) * cols` 個
    hborders: Vec<u8>,
    /// 部屋の数字 `[x, y, 数]`。x・y は数字を書くマス(いちばん左の列の、いちばん上)
    clues: Vec<[i32; 3]>,
    /// 黒マス
    blacks: Vec<[i32; 2]>,
    /// 白と確定したマス
    whites: Vec<[i32; 2]>,
    status: &'static str,
    solutions: &'static str,
    dp: i32,
    /// 使った手筋の段階(1〜12)。13〜16 は仮置き、17 は解けなかった。
    level: u8,
    /// 手筋が尽きた時点で残っていた未確定マス
    unknown: usize,
    rating_hundredths: Option<i32>,
    /// 難易度をこれから測る(`solve_url_first` の結果だけで真になる)。
    rating_pending: bool,
    top_technique: Option<HeyawakeTechnique>,
    /// 旧モデルで割り引き対象だった最大充填の型。
    packing_pattern: bool,
    difficulty_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    steps: Option<Vec<HeyawakeStep>>,
}

thread_local! {
    /// `solve_url_first` が判定した盤面。続きの `solve_url_rating` が解き直さずに難易度を測る。
    static HEYAWAKE_JUDGED: std::cell::RefCell<Option<(String, heyawake_kit::board::Board, heyawake_kit::rating::Judged)>> =
        const { std::cell::RefCell::new(None) };
}

fn judge_heyawake(input: &str) -> Result<(heyawake_kit::board::Board, heyawake_kit::rating::Judged), String> {
    let board = heyawake_kit::puzzlink::decode_url(input)?;
    // 手筋で止まったら先に途中盤面から解を数え、一意と分かったときだけ仮置きで難易度を測る
    // (複数解の盤面で仮置きを回すと分単位で戻らない)。CLI の既定と同じ。
    let judged = heyawake_kit::rating::judge_first(&board, HEYAWAKE_SEARCH_NODES);
    Ok((board, judged))
}

/// `rating` が `None` で `pending` が真なら、難易度はこれから測る(答えと解の数だけ先に返す)。
fn heyawake_json(
    board: &heyawake_kit::board::Board,
    judged: &heyawake_kit::rating::Judged,
    rating: Option<&heyawake_kit::rating::Rating>,
    pending: bool,
) -> Result<String, String> {
    use heyawake_kit::difficulty::{
        is_packing_pattern as hw_pattern, DIFFICULTY_VERSION as HW_VERSION,
    };
    use heyawake_kit::solver::SolveStatus as HwStatus;

    let outcome = &judged.outcome;
    let status = match outcome.status {
        HwStatus::Completed => "COMPLETED",
        HwStatus::Stopped => "STOPPED",
        HwStatus::Broken => "BROKEN",
    };
    let solutions = judged.solutions.label();

    let mut clues = Vec::new();
    for room in &board.rooms {
        let Some(clue) = room.clue else { continue };
        // pzpr と同じく、いちばん左の列のいちばん上のマスに書く(長方形でない部屋でも同じ場所になる)
        let label = room
            .cells
            .iter()
            .map(|&cell| board.position(cell))
            .min()
            .ok_or("空の部屋があります")?;
        clues.push([label.0, label.1, clue]);
    }
    let mut blacks = Vec::new();
    let mut whites = Vec::new();
    for index in 0..board.cell_count() {
        let (x, y) = board.position(index);
        if outcome.answer.is_black(index) {
            blacks.push([x, y]);
        } else if outcome.answer.is_white(index) {
            whites.push([x, y]);
        }
    }

    let out = HeyawakeResult {
        kind: "heyawake",
        cols: board.cols,
        rows: board.rows,
        vborders: board.vertical_borders.iter().map(|&b| b as u8).collect(),
        hborders: board.horizontal_borders.iter().map(|&b| b as u8).collect(),
        clues,
        blacks,
        whites,
        status,
        solutions,
        dp: rating.map_or(0, |r| r.difficulty_hundredths),
        level: outcome.level,
        unknown: outcome.answer.unknown_count(),
        // 「一意でないと分かった」ときだけ評価を伏せる(CLI と同じ規則)。
        rating_hundredths: rating.map(|r| r.difficulty_hundredths),
        rating_pending: pending,
        top_technique: rating.map(|r| HeyawakeTechnique {
            level: r.human.max_level,
            key: r.human.key,
            extent: r.human.extent,
        }),
        packing_pattern: hw_pattern(board, outcome),
        difficulty_version: HW_VERSION,
        steps: rating
            .and_then(|r| r.moves.as_deref())
            .map(|moves| heyawake_steps(board, moves)),
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

fn solve_heyawake(input: &str) -> Result<String, String> {
    let (board, judged) = judge_heyawake(input)?;
    let rating = judged.rate_with_moves(&board)?;
    heyawake_json(&board, &judged, rating.as_ref(), false)
}

/// 1 段め: 答えと解の数まで。難易度を測る盤面なら `rating_pending` を真にして、判定を取っておく。
fn solve_heyawake_first(input: &str) -> Result<String, String> {
    let (board, judged) = judge_heyawake(input)?;
    let pending = judged.will_rate();
    let json = heyawake_json(&board, &judged, None, pending)?;
    HEYAWAKE_JUDGED.with(|slot| {
        *slot.borrow_mut() = pending.then(|| (input.to_string(), board, judged));
    });
    Ok(json)
}

/// 2 段め: 取っておいた判定から難易度を測る。別の盤面なら最初から解く(`solve_heyawake` と同じ結果)。
fn solve_heyawake_rating(input: &str) -> Result<String, String> {
    let kept = HEYAWAKE_JUDGED.with(|slot| slot.borrow_mut().take());
    let (board, judged) = match kept {
        Some((kept_input, board, judged)) if kept_input == input => (board, judged),
        _ => judge_heyawake(input)?,
    };
    let rating = judged.rate_with_moves(&board)?;
    heyawake_json(&board, &judged, rating.as_ref(), false)
}

/// 解を数える探索の上限。超えたら解の数は `?`(SDK が cspuz に任せる)。
const HASHI_SEARCH_NODES: u64 = 5_000_000;
/// 難易度の判定で使う仮定の深さ(移植元の画面の既定と同じ)。
const HASHI_TRIAL_DEPTH: u32 = 4;
/// 版 1: 移植元(hashi-solver)の星をそのまま使う。
/// 版 2: 判定の記録(星・手数・手筋の種類・仮定を除いた難しい手)から、パズルスクエアの申告難易度に合わせる(hashi_kit::puzsq_rating)。
/// 版 3: 移植元の新しい版(手筋の追加、難易度の作り直し)に合わせて当てはめ直した。盤面の星は手筋優先・先読み優先の低いほうを使う。
const HASHI_DIFFICULTY_VERSION: u32 = 3;

#[derive(Serialize, Clone)]
struct HashiTechnique {
    /// 手筋のコード(移植元の結果コード)
    code: &'static str,
    /// 日本語の手筋名
    label: String,
    /// この手の難しさ。`rating_hundredths` と同じ目盛り
    rating_hundredths: i32,
    /// 仮定の深さ。仮定を使わない手は 0
    depth: usize,
}

#[derive(Serialize, Clone)]
struct HashiStep {
    code: &'static str,
    label: String,
    stars_hundredths: Option<i32>,
    basic: bool,
    bridges: Vec<[i32; 5]>,
    blocked: Vec<[i32; 5]>,
    checked: Vec<[i32; 2]>,
    targets: Vec<[i32; 2]>,
    trial: Option<HashiTrial>,
}

#[derive(Serialize, Clone)]
struct HashiTrial {
    depth: usize,
    rows: Vec<HashiTrialRow>,
    terminal: Option<HashiTrialTerminal>,
}

#[derive(Serialize, Clone)]
struct HashiTrialRow {
    code: &'static str,
    label: &'static str,
    kind: &'static str,
    depth: usize,
    bridges: Vec<[i32; 5]>,
    blocked: Vec<[i32; 5]>,
}

#[derive(Serialize, Clone)]
struct HashiTrialTerminal {
    code: &'static str,
    label: &'static str,
}

fn hashi_point(board: &hashi_kit::Board, id: usize) -> [i32; 2] {
    let island = &board.islands[id];
    [island.x as i32, island.y as i32]
}

type HashiEdges = Vec<[i32; 5]>;

fn hashi_changes(
    board: &hashi_kit::Board,
    targets: &[usize],
    draws: &[[i32; 4]],
) -> (HashiEdges, HashiEdges) {
    use std::collections::BTreeMap;
    // Positive draws are logged at the drawing endpoint. If both endpoints
    // describe the same edge, count the shared change only once.
    let mut added = BTreeMap::<(usize, usize), [i32; 2]>::new();
    let mut blocked = BTreeMap::<(usize, usize), i32>::new();
    for (&id, draw) in targets.iter().zip(draws) {
        for (dir, &delta) in draw.iter().enumerate() {
            if delta == 0 {
                continue;
            }
            let Some(to) = board.neighbor(id, dir) else { continue };
            let edge = (id.min(to), id.max(to));
            if delta > 0 {
                added.entry(edge).or_default()[usize::from(id > to)] += delta;
            } else {
                let count = blocked.entry(edge).or_default();
                *count = (*count).max(-delta);
            }
        }
    }
    let bridge = |((a, b), count)| {
        let [x1, y1] = hashi_point(board, a);
        let [x2, y2] = hashi_point(board, b);
        [x1, y1, x2, y2, count]
    };
    (
        added.into_iter().map(|(edge, counts)| (edge, counts[0].max(counts[1]))).map(bridge).collect(),
        blocked.into_iter().map(bridge).collect(),
    )
}

fn hashi_trial(board: &hashi_kit::Board, branch: &hashi_kit::TrialHistory) -> HashiTrial {
    fn flatten(
        board: &hashi_kit::Board,
        branch: &hashi_kit::TrialHistory,
        depth: usize,
        rows: &mut Vec<HashiTrialRow>,
    ) {
        for row in &branch.rows {
            let (bridges, blocked) = hashi_changes(board, &row.targets, &row.draws);
            rows.push(HashiTrialRow {
                code: row.code,
                label: hashi_kit::labels::technique_label(row.code),
                kind: row.kind,
                depth,
                bridges,
                blocked,
            });
            if let Some(inner) = &row.branch {
                flatten(board, inner, depth + 1, rows);
            }
        }
    }
    let mut rows = Vec::new();
    flatten(board, branch, 1, &mut rows);
    HashiTrial {
        depth: branch.depth,
        rows,
        terminal: branch.terminal.map(|code| HashiTrialTerminal {
            code,
            label: hashi_kit::labels::technique_label(code),
        }),
    }
}

fn hashi_steps(board: &hashi_kit::Board, history: &[hashi_kit::History]) -> Vec<HashiStep> {
    history.iter().map(|step| {
        let (bridges, blocked) = hashi_changes(board, &step.targets, &step.draws);
        let stars_hundredths = step.stars.map(hashi_solver_hundredths);
        HashiStep {
            code: step.code,
            label: step.name.clone(),
            stars_hundredths,
            basic: stars_hundredths.is_none_or(|stars| stars < 150),
            bridges,
            blocked,
            checked: step.checked.iter().map(|&id| hashi_point(board, id)).collect(),
            targets: step.targets.iter().map(|&id| hashi_point(board, id)).collect(),
            trial: step.branch.as_ref().map(|branch| hashi_trial(board, branch)),
        }
    }).collect()
}

#[derive(Serialize, Clone)]
struct HashiResult {
    kind: &'static str,
    cols: i32,
    rows: i32,
    /// 島 `[x, y, 数字]`。数字なしの島は -1
    islands: Vec<[i32; 3]>,
    /// 橋 `[x1, y1, x2, y2, 本数]`。唯一解のときだけ入る
    bridges: Vec<[i32; 5]>,
    status: &'static str,
    solutions: &'static str,
    /// 答えが決まっていなければ 1、決まっていれば 0
    unknown: usize,
    rating_hundredths: Option<i32>,
    /// 移植元の星(手筋優先の判定)。表示の目盛り(★1.0〜★5.9)
    hashi_solver_stars: Option<f64>,
    /// 移植元の星(先読み優先の判定)。同じ目盛り
    hashi_solver_lookahead_stars: Option<f64>,
    steps: Option<Vec<HashiStep>>,
    /// 難易度をこれから測る(`solve_url_first` の結果だけで真になる)。
    rating_pending: bool,
    top_technique: Option<HashiTechnique>,
    /// 難易度の判定の手数
    step_count: Option<usize>,
    difficulty_version: u32,
}

thread_local! {
    /// `solve_url_first` が数えた結果。続きの `solve_url_rating` が数え直さずに難易度を測る。
    static HASHI_COUNTED: std::cell::RefCell<Option<(String, HashiResult, Vec<hashi_kit::Bridge>)>> =
        const { std::cell::RefCell::new(None) };
}

/// 移植元の内部評価(1.0〜5.0)を、solver の表示(★n が n.00〜n.99)から 0.5 を引いた値の 100 倍にする。
/// 区切りは移植元の表示(★1.0〜★5.9)と同じで、小数を 2 桁まで残す。
fn hashi_solver_hundredths(stars: f64) -> i32 {
    let value = stars.clamp(1.0, 5.0);
    let grade = (value + 0.5).floor();
    let fraction = if grade == 1.0 {
        (value - 1.0) * 2.0
    } else if grade == 5.0 {
        (value - 4.5) * 2.0
    } else {
        value - grade + 0.5
    };
    ((grade + fraction.clamp(0.0, 0.99)) * 100.0).round() as i32 - 50
}

/// 1 段め: 解を数え、唯一解なら答えを入れる。難易度はまだ測らない。
fn count_hashi(input: &str) -> Result<(HashiResult, Vec<hashi_kit::Bridge>), String> {
    let board = hashi_kit::Board::parse(input)?;
    let found = hashi_kit::count_solutions(&board, 2, HASHI_SEARCH_NODES);
    // 上限で打ち切っても、2 つ見つけたあとなら複数解と言える。
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let answer = if solutions == "1" { found.first.unwrap_or_default() } else { Vec::new() };
    let at = |id: usize| (board.islands[id].x as i32, board.islands[id].y as i32);
    let out = HashiResult {
        kind: "hashi",
        cols: board.width as i32,
        rows: board.height as i32,
        islands: board
            .islands
            .iter()
            .map(|island| [island.x as i32, island.y as i32, island.number.map_or(-1, i32::from)])
            .collect(),
        bridges: answer
            .iter()
            .map(|bridge| {
                let (x1, y1) = at(bridge.from);
                let (x2, y2) = at(bridge.to);
                [x1, y1, x2, y2, i32::from(bridge.count)]
            })
            .collect(),
        status: if solutions == "?" { "STOPPED" } else { "COMPLETED" },
        solutions,
        unknown: usize::from(solutions != "1"),
        rating_hundredths: None,
        hashi_solver_stars: None,
        hashi_solver_lookahead_stars: None,
        steps: None,
        rating_pending: solutions == "1",
        top_technique: None,
        step_count: None,
        difficulty_version: HASHI_DIFFICULTY_VERSION,
    };
    Ok((out, answer))
}

/// 2 段め: 唯一解の盤面を手筋で解き直して難易度を測る。手筋の答えが探索の答えと違えば、難易度は出さない。
fn rate_hashi(input: &str, mut out: HashiResult, answer: &[hashi_kit::Bridge]) -> HashiResult {
    out.rating_pending = false;
    if out.solutions != "1" {
        return out;
    }
    let Ok(rated) = hashi_kit::rate(input, HASHI_TRIAL_DEPTH) else {
        return out;
    };
    let key = |bridges: &[hashi_kit::Bridge]| {
        let mut keys: Vec<_> = bridges
            .iter()
            .map(|b| (b.from.min(b.to), b.from.max(b.to), b.count))
            .collect();
        keys.sort_unstable();
        keys
    };
    let (Some(rating), true) = (&rated.rating, rated.state == hashi_kit::State::Solved) else {
        return out;
    };
    if key(&rated.bridges) != key(answer) {
        return out;
    }
    let Ok(board) = hashi_kit::Board::parse(input) else { return out };
    // 先読み優先でも解き直す。完解して同じ答えになったときだけ使い、だめなら手筋優先の記録だけで測る。
    let lookahead = hashi_kit::rate_mode(input, HASHI_TRIAL_DEPTH, hashi_kit::Mode::Lookahead)
        .ok()
        .filter(|other| {
            other.rating.is_some() && other.state == hashi_kit::State::Solved && key(&other.bridges) == key(answer)
        });
    out.rating_hundredths = hashi_kit::puzsq_rating(&rated, lookahead.as_ref().unwrap_or(&rated))
        .map(|shown| (shown * 100.0).round() as i32 - 50);
    out.hashi_solver_stars = Some(hashi_kit::display_stars(rating.stars));
    out.hashi_solver_lookahead_stars = lookahead
        .as_ref()
        .and_then(|other| other.rating.as_ref())
        .map(|other| hashi_kit::display_stars(other.stars));
    out.steps = Some(hashi_steps(&board, &rated.history));
    out.step_count = Some(rated.history.len());
    out.top_technique = usize::try_from(rated.top).ok().and_then(|at| rated.history.get(at)).map(|step| {
        HashiTechnique {
            code: step.code,
            label: step.name.clone(),
            rating_hundredths: hashi_solver_hundredths(step.stars.unwrap_or(rating.stars)),
            depth: step.branch.as_ref().map_or(0, |branch| branch.depth),
        }
    });
    out
}

fn solve_hashi(input: &str) -> Result<String, String> {
    let (out, answer) = count_hashi(input)?;
    serde_json::to_string(&rate_hashi(input, out, &answer)).map_err(|e| e.to_string())
}

fn solve_hashi_first(input: &str) -> Result<String, String> {
    let (out, answer) = count_hashi(input)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    HASHI_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), out, answer));
    });
    Ok(json)
}

fn solve_hashi_rating(input: &str) -> Result<String, String> {
    let kept = HASHI_COUNTED.with(|slot| slot.borrow_mut().take());
    let (out, answer) = match kept {
        Some((kept_input, out, answer)) if kept_input == input => (out, answer),
        _ => count_hashi(input)?,
    };
    serde_json::to_string(&rate_hashi(input, out, &answer)).map_err(|e| e.to_string())
}

fn is_hashi(query: &str) -> bool {
    // hashikake が pzpr の本来の名前で、hashi と bridges はその別名
    ["hashi/", "hashikake/", "bridges/"].iter().any(|p| query.starts_with(p))
}

fn is_heyawake(query: &str) -> bool {
    // heyawacky(不定形へやわけ)は pzpr で heyawake の別名。盤面の書き方も規則も同じ
    query.starts_with("heyawake/") || query.starts_with("heyawacky/")
}

/// 2 段に分けて解くときの 1 段め。難易度の測定に時間がかかる種類(ヤジリン・へやわけ・橋をかけろ・スターバトル・ぬりみさき)は、答えと解の数までを返す
/// (`rating_pending` が真)。続けて同じ入力で `solve_url_rating` を呼ぶと、難易度まで入った結果が返る。
/// ほかの種類は `solve_url` と同じ結果を返す。
#[wasm_bindgen]
pub fn solve_url_first(input: &str) -> Result<String, JsError> {
    if is_yajilin(strip_query(input)) {
        solve_yajilin_first(input).map_err(|message| JsError::new(&message))
    } else if is_heyawake(strip_query(input)) {
        solve_heyawake_first(input).map_err(|message| JsError::new(&message))
    } else if is_hashi(strip_query(input)) {
        solve_hashi_first(input).map_err(|message| JsError::new(&message))
    } else if is_starbattle(strip_query(input)) {
        solve_starbattle_first(input).map_err(|message| JsError::new(&message))
    } else if is_shakashaka(strip_query(input)) {
        solve_shakashaka_first(input).map_err(|message| JsError::new(&message))
    } else if is_lits(strip_query(input)) {
        solve_lits_first(input).map_err(|message| JsError::new(&message))
    } else if is_shikaku(strip_query(input)) {
        solve_shikaku_first(input).map_err(|message| JsError::new(&message))
    } else if is_dbchoco(strip_query(input)) {
        solve_dbchoco_first(input).map_err(|message| JsError::new(&message))
    } else if is_nurimisaki(strip_query(input)) {
        solve_nurimisaki_first(input).map_err(|message| JsError::new(&message))
    } else {
        solve_url(input)
    }
}

/// `solve_url_first` の続き。結果は `solve_url` と同じ。ただしシャカシャカ・LITS・ダブルチョコで、手筋ソルバーが
/// 既定の上限で解ききれなかったときは、そこまでの結果に `more_pending` を立てて返す(続きは `solve_url_more`)。
#[wasm_bindgen]
pub fn solve_url_rating(input: &str) -> Result<String, JsError> {
    if is_yajilin(strip_query(input)) {
        solve_yajilin_rating(input).map_err(|message| JsError::new(&message))
    } else if is_heyawake(strip_query(input)) {
        solve_heyawake_rating(input).map_err(|message| JsError::new(&message))
    } else if is_hashi(strip_query(input)) {
        solve_hashi_rating(input).map_err(|message| JsError::new(&message))
    } else if is_starbattle(strip_query(input)) {
        solve_starbattle_rating(input).map_err(|message| JsError::new(&message))
    } else if is_shakashaka(strip_query(input)) {
        solve_shakashaka_rating(input).map_err(|message| JsError::new(&message))
    } else if is_lits(strip_query(input)) {
        solve_lits_rating(input).map_err(|message| JsError::new(&message))
    } else if is_shikaku(strip_query(input)) {
        solve_shikaku_rating(input).map_err(|message| JsError::new(&message))
    } else if is_dbchoco(strip_query(input)) {
        solve_dbchoco_rating(input).map_err(|message| JsError::new(&message))
    } else if is_nurimisaki(strip_query(input)) {
        solve_nurimisaki_rating(input).map_err(|message| JsError::new(&message))
    } else {
        solve_url(input)
    }
}

/// 既定の上限で解ききれなかった盤面の手順を、長い上限で求める(ぬりみさき)。
/// 難易度は変えない。ほかの種類には `{"solved":false}` を返す。
#[wasm_bindgen]
pub fn solve_url_steps(input: &str) -> Result<String, JsError> {
    if is_nurimisaki(strip_query(input)) {
        solve_nurimisaki_steps(input).map_err(|message| JsError::new(&message))
    } else {
        Ok(r#"{"solved":false}"#.to_string())
    }
}

/// `solve_url_rating` の結果で `more_pending` が真だった盤面(既定の上限で解ききれなかった
/// シャカシャカ・LITS・ダブルチョコ)を、上限なしで解き直す。結果の形は `solve_url_rating` と同じ。
/// 作業量の合計では止まらないので、待てないときは呼び出し側が Worker ごと止める。解ききれなければ、
/// 既定の上限で止まったときと同じ形(手順なし)の結果を返す。
/// ほかの種類は `solve_url` と同じ結果を返す。
#[wasm_bindgen]
pub fn solve_url_more(input: &str) -> Result<String, JsError> {
    let query = strip_query(input);
    if is_shakashaka(query) {
        solve_shakashaka_more(input).map_err(|message| JsError::new(&message))
    } else if is_lits(query) {
        solve_lits_more(input).map_err(|message| JsError::new(&message))
    } else if is_shikaku(query) {
        solve_shikaku_more(input).map_err(|message| JsError::new(&message))
    } else if is_dbchoco(query) {
        solve_dbchoco_more(input).map_err(|message| JsError::new(&message))
    } else {
        solve_url(input)
    }
}

/// puzz.link URL(または `?` 以降のクエリ)を解いて JSON を返す。
#[wasm_bindgen]
pub fn solve_url(input: &str) -> Result<String, JsError> {
    let query = strip_query(input);
    let result = if query.starts_with("sudoku/") {
        solve_sudoku(query)
    } else if is_yajilin(query) {
        solve_yajilin(input)
    } else if query.starts_with("slither/") {
        solve_slitherlink(input)
    } else if query.starts_with("nurikabe/") {
        solve_nurikabe(input)
    } else if query.starts_with("akari/") {
        solve_akari(input)
    } else if ["mashu/", "masyu/", "pearl/"].iter().any(|p| query.starts_with(p)) {
        solve_masyu(input)
    } else if is_heyawake(query) {
        solve_heyawake(input)
    } else if is_hashi(query) {
        solve_hashi(input)
    } else if is_starbattle(query) {
        solve_starbattle(input)
    } else if is_shakashaka(query) {
        solve_shakashaka(input)
    } else if is_lits(query) {
        solve_lits(input)
    } else if is_shikaku(query) {
        solve_shikaku(input)
    } else if is_dbchoco(query) {
        solve_dbchoco(input)
    } else if is_nurimisaki(query) {
        solve_nurimisaki(input)
    } else {
        Err(format!(
            "対応していないパズルです(数独 / ヤジリン / スリザーリンク / ぬりかべ / 美術館 / ましゅ / へやわけ / 橋をかけろ / スターバトル / ぬりみさき): {}",
            query.chars().take(40).collect::<String>()
        ))
    };
    result.map_err(|message| JsError::new(&message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sudoku_roundtrip() {
        // puzsq id 12088 (★4)
        let json = solve_sudoku("sudoku/9/9/j2h3g4j1g29k45h1i8h9h76i38h9h6i1h59k73g2j8g2h1j").unwrap();
        assert!(json.contains("\"kind\":\"sudoku\""));
    }

    #[test]
    fn yajilin_parses() {
        let json = solve_yajilin("yajilin/10/10/r31d32k22b31d23b31k33r12c40c13n").unwrap();
        assert!(json.contains("\"kind\":\"yajilin\""));
        assert!(json.contains("\"status\":\"COMPLETED\""));
        assert!(json.contains("\"difficulty_version\":6"));
    }

    #[test]
    fn yajilin_two_stages_match_one_call() {
        let input = "yajilin/10/10/r31d32k22b31d23b31k33r12c40c13n";
        let whole: serde_json::Value =
            serde_json::from_str(&solve_yajilin(input).unwrap()).unwrap();
        let first: serde_json::Value =
            serde_json::from_str(&solve_yajilin_first(input).unwrap()).unwrap();
        assert_eq!(first["rating_pending"], true);
        assert!(first["rating_hundredths"].is_null());
        assert_eq!(first["blacks"], whole["blacks"]);
        assert!(YAJILIN_COUNTED.with(|slot| slot.borrow().is_some()));
        let second: serde_json::Value =
            serde_json::from_str(&solve_yajilin_rating(input).unwrap()).unwrap();
        assert!(YAJILIN_COUNTED.with(|slot| slot.borrow().is_none()));
        assert_eq!(second, whole);
        assert_eq!(whole["rating_pending"], false);
        assert_eq!(whole["solutions"], "1");
        assert!((1..=9).contains(&whole["level"].as_u64().unwrap()));
        assert!((50..=549).contains(&whole["rating_hundredths"].as_i64().unwrap()));
        // 手順は測り終えた結果にだけ入る。黒マスを足し合わせると答えの黒マスになる。
        assert!(first["steps"].is_null());
        let steps = whole["steps"].as_array().unwrap();
        let mut blacks: Vec<_> =
            steps.iter().flat_map(|step| step["blacks"].as_array().unwrap().clone()).collect();
        let mut answer = whole["blacks"].as_array().unwrap().clone();
        let key = |cell: &serde_json::Value| (cell[1].as_i64(), cell[0].as_i64());
        blacks.sort_by_key(key);
        answer.sort_by_key(key);
        assert_eq!(blacks, answer);
        assert!(steps.iter().any(|step| step["basic"] == true));
        // 1 段めを経ずに 2 段めだけ呼んでも同じ結果になる。
        let alone: serde_json::Value =
            serde_json::from_str(&solve_yajilin_rating(input).unwrap()).unwrap();
        assert_eq!(alone, whole);
    }

    #[test]
    fn yajilin_without_a_unique_answer_is_not_rated() {
        // ヒントのない盤面は答えがいくつもある。
        let json: serde_json::Value =
            serde_json::from_str(&solve_yajilin_first("yajilin/4/4/p").unwrap()).unwrap();
        assert_eq!(json["solutions"], "2+");
        assert_eq!(json["rating_pending"], false);
        assert!(json["rating_hundredths"].is_null());
    }

    #[test]
    fn slitherlink_parses() {
        // puzsq-corpus.tsv id 296 (★1)。ネイティブ CLI: DP 849 / BAND easy / COMPLETED
        let json =
            solve_slitherlink("https://puzz.link/p?slither/6/6/g1b2bhbg0d3dgch1b0c").unwrap();
        assert!(json.contains("\"kind\":\"slitherlink\""));
        assert!(json.contains("\"status\":\"COMPLETED\""));
        assert!(json.contains("\"dp\":849"));
        assert!(json.contains("\"band\":\"easy\""));
    }

    #[test]
    fn heyawake_parses() {
        let result: serde_json::Value = serde_json::from_str(
            &solve_heyawake("https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k").unwrap(),
        ).unwrap();
        assert_eq!(result["kind"], "heyawake");
        assert_eq!(result["status"], "COMPLETED");
        assert_eq!(result["level"], 5);
        assert_eq!(result["difficulty_version"], 10);
        assert_eq!(result["rating_hundredths"], 174);
        assert_eq!(result["top_technique"], serde_json::json!({
            "level": 2, "key": "standard", "extent": 6
        }));
    }

    #[test]
    fn heyawake_region_penalty_step_describes_the_region() {
        // A randomly generated, self-authored board with a region penalty move.
        let result: serde_json::Value = serde_json::from_str(
            &solve_heyawake("heyawake/5/5/h760ffgv12g01202").unwrap(),
        ).unwrap();
        assert_eq!(result["solutions"], "1");
        let step = result["steps"].as_array().unwrap().iter()
            .find(|step| step["key"] == "region_penalty").unwrap();
        assert_eq!(step["level"], 4);
        assert_eq!(step["cells"], serde_json::json!([[0, 4, 1]]));
        let region = &step["region_penalty"];
        assert_eq!(region["room_count"], 4);
        assert_eq!(region["P"], 13);
        assert_eq!(region["N"], 6);
        assert_eq!(region["rest"], 1);
        assert_eq!(region["reasons"], serde_json::json!(["lines"]));
        assert_eq!(step["seed"]["window"], region["cells"]);
    }

    #[test]
    fn heyawake_ratings_follow_solution_count() {
        // Two cells in one room, with a zero clue or no clue, and an impossible one-cell clue.
        for (input, count, status, rating) in [
            // 1 部屋で数字 0 の盤面は解くところがないので、下限になる。
            ("heyawake/2/1/00", "1", "COMPLETED", Some(50)),
            ("heyawake/2/1/0g", "2+", "STOPPED", None),
            ("heyawake/1/1/2", "0", "BROKEN", None),
        ] {
            let result: serde_json::Value = serde_json::from_str(&solve_heyawake(input).unwrap()).unwrap();
            assert_eq!(result["status"], status);
            assert_eq!(result["solutions"], count);
            assert_eq!(result["rating_hundredths"], serde_json::json!(rating));
            assert_eq!(result["top_technique"].is_object(), rating.is_some());
            assert_eq!(result.get("steps").is_some(), rating.is_some());
            if rating.is_some() {
                assert_eq!(result["steps"], serde_json::json!([{
                    "key": "basic", "level": 1, "extent": 0, "rule": "a",
                    "cells": [[0, 0, 0], [1, 0, 0]],
                    "seed": { "room": [[0, 0], [1, 0]] }, "assume": []
                }]));
            }
        }
    }

    #[test]
    fn heyawake_two_stages_match_the_single_call() {
        for (input, pending) in [
            ("https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k", true),
            ("heyawake/2/1/00", true),
            ("heyawake/2/1/0g", false),
            ("heyawake/1/1/2", false),
        ] {
            let whole: serde_json::Value = serde_json::from_str(&solve_heyawake(input).unwrap()).unwrap();
            let first: serde_json::Value = serde_json::from_str(&solve_heyawake_first(input).unwrap()).unwrap();
            // 1 段めは答えと解の数まで。難易度と最高手筋はまだ無い。
            assert_eq!(first["rating_pending"], pending);
            assert!(first["rating_hundredths"].is_null() && first["top_technique"].is_null());
            assert!(first.get("steps").is_none());
            for key in ["status", "solutions", "blacks", "whites", "level", "unknown", "clues"] {
                assert_eq!(first[key], whole[key], "{input} {key}");
            }
            // 2 段めは、取っておいた判定からでも、最初からでも、1 回で解いた結果と同じ。
            assert_eq!(HEYAWAKE_JUDGED.with(|slot| slot.borrow().is_some()), pending);
            let kept: serde_json::Value = serde_json::from_str(&solve_heyawake_rating(input).unwrap()).unwrap();
            assert!(HEYAWAKE_JUDGED.with(|slot| slot.borrow().is_none()));
            let fresh: serde_json::Value = serde_json::from_str(&solve_heyawake_rating(input).unwrap()).unwrap();
            assert_eq!(kept, whole);
            assert_eq!(fresh, whole);
            assert_eq!(whole["rating_pending"], false);
        }
        // 別の盤面の判定を使い回さない。
        solve_heyawake_first("heyawake/2/1/00").unwrap();
        let other = "https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k";
        assert_eq!(solve_heyawake_rating(other).unwrap(), solve_heyawake(other).unwrap());
    }

    #[test]
    fn hashi_two_stages_match_the_single_call() {
        // 自作の盤面。唯一解(数字だけ・数字なしの島つき)、解なし、複数解。
        for (input, solutions) in [
            ("https://puzz.link/p?hashi/5/5/3h42q12h2g22g", "1"),
            ("hashikake/5/5/3h42q12h2g22g/", "1"),
            ("bridges/5/5/1i.l1h3j1k", "1"),
            ("hashi/3/1/1g2", "0"),
            ("hashi/3/3/3g3i3g3", "2+"),
        ] {
            let whole: serde_json::Value = serde_json::from_str(&solve_hashi(input).unwrap()).unwrap();
            let first: serde_json::Value = serde_json::from_str(&solve_hashi_first(input).unwrap()).unwrap();
            assert_eq!(whole["solutions"], solutions, "{input}");
            assert_eq!(first["rating_pending"], solutions == "1");
            assert!(first["rating_hundredths"].is_null() && first["top_technique"].is_null());
            for key in ["kind", "cols", "rows", "islands", "bridges", "status", "solutions", "unknown"] {
                assert_eq!(first[key], whole[key], "{input} {key}");
            }
            assert_eq!(whole["bridges"].as_array().unwrap().is_empty(), solutions != "1");
            assert_eq!(HASHI_COUNTED.with(|slot| slot.borrow().is_some()), solutions == "1");
            let kept: serde_json::Value = serde_json::from_str(&solve_hashi_rating(input).unwrap()).unwrap();
            assert!(HASHI_COUNTED.with(|slot| slot.borrow().is_none()));
            let fresh: serde_json::Value = serde_json::from_str(&solve_hashi_rating(input).unwrap()).unwrap();
            assert_eq!(kept, whole);
            assert_eq!(fresh, whole);
            assert_eq!(whole["rating_pending"], false);
            assert_eq!(whole["difficulty_version"], 3);
            assert!(first["steps"].is_null() && first["hashi_solver_stars"].is_null());
            if solutions != "1" {
                assert!(whole["steps"].is_null() && whole["hashi_solver_stars"].is_null());
            }
        }
        let easy: serde_json::Value =
            serde_json::from_str(&solve_hashi("hashi/5/5/3h42q12h2g22g").unwrap()).unwrap();
        assert_eq!(easy["islands"].as_array().unwrap().len(), 8);
        assert!(easy["rating_hundredths"].as_i64().unwrap() >= 50);
        assert!(easy["top_technique"]["code"].is_string());
        // 旗つき(変種)と壊れた URL はエラー。
        assert!(solve_hashi("hashi/v:/3/1/1g1").is_err());
        assert!(solve_hashi("hashi/3/1/9").is_err());
    }

    #[test]
    fn hashi_rating_and_step_bridges_match_the_solution() {
        use std::collections::BTreeMap;
        let mut saw_trial = false;
        for input in [
            "hashi/5/5/3h42q12h2g22g",
            "bridges/5/5/1i.l1h3j1k",
            "hashi/10/10/g2h4h3h2h2g.q2r2h.g1i2p3h4g3g4g4p1h2h1h1j1h2h",
            "hashi/9/9/g1g2i3q2h3h4p1k2g1m1h1h3g.g4o3i4i2",
            // 手筋優先でも仮定(先読み)の手が出る盤面。
            "hashi/6/6/l2g1g2m4i5m2g.g2g",
        ] {
            let rated = hashi_kit::rate(input, HASHI_TRIAL_DEPTH).unwrap();
            let rating = rated.rating.clone().unwrap();
            let (first, answer) = count_hashi(input).unwrap();
            assert!(first.steps.is_none());
            let result = rate_hashi(input, first, &answer);
            assert_eq!(result.solutions, "1", "{input}");
            assert_eq!(result.difficulty_version, 3);
            let lookahead = hashi_kit::rate_mode(input, HASHI_TRIAL_DEPTH, hashi_kit::Mode::Lookahead).unwrap();
            assert_eq!(
                result.rating_hundredths,
                hashi_kit::puzsq_rating(&rated, &lookahead).map(|shown| (shown * 100.0).round() as i32 - 50)
            );
            assert_eq!(result.hashi_solver_stars, Some(hashi_kit::display_stars(rating.stars)));
            assert_eq!(
                result.hashi_solver_lookahead_stars,
                Some(hashi_kit::display_stars(lookahead.rating.unwrap().stars))
            );
            let steps = result.steps.unwrap();
            assert_eq!(Some(steps.len()), result.step_count);
            let mut sum = BTreeMap::new();
            for step in steps {
                for [x1, y1, x2, y2, count] in step.bridges {
                    *sum.entry([x1, y1, x2, y2]).or_insert(0) += count;
                }
                if let Some(trial) = step.trial {
                    saw_trial = true;
                    assert_eq!(trial.rows[0].kind, "start");
                    assert_eq!(trial.rows[0].depth, 1);
                }
            }
            let expected: BTreeMap<_, _> = result.bridges.into_iter().map(|[x1,y1,x2,y2,n]| ([x1,y1,x2,y2],n)).collect();
            assert_eq!(sum, expected, "{input}");
        }
        assert!(saw_trial);
    }

    #[test]
    fn hashi_rating_scale_matches_the_shown_stars() {
        // 移植元の内部評価 → 表示(★n は n.00〜n.99)から 0.5 を引いた値。
        for (stars, shown) in [(1.0, 100), (1.25, 150), (1.5, 200), (2.0, 250), (2.49, 299), (2.5, 300), (4.0, 450), (4.5, 500), (4.75, 550), (5.0, 599)] {
            assert_eq!(hashi_solver_hundredths(stars), shown - 50, "{stars}");
        }
    }
}
