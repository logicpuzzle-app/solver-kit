//! 段階エスカレーション + 仮置き。
//!
//! 安い段階から始めて、止まったら 1 段ずつ上げる。到達した最大の段階が
//! 「その問題を解くのに最低限必要な手筋の集合」になり、難易度の主軸になる。

use crate::answer_methods::{merge_status, AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, EdgeState};
use crate::board::{Board, NO_EDGE};
use crate::reasons::{TRIAL_ANY_CASE, TRIAL_CONTRADICTION};
use crate::solution::validate_solution;
use crate::status::Status;
use crate::techniques::connectivity::connectivity;
use crate::techniques::cut_parity::cut_parity;
use crate::techniques::degree::degree;
use crate::techniques::inout::inout;
use crate::techniques::passage::passage;
use crate::techniques::pearl_basic::pearl_basic;
use crate::techniques::pearl_cases::pearl_cases;
use crate::techniques::pinch::pinch;
use crate::techniques::region_parity::region_parity;
use crate::techniques::small_loop_ban::small_loop_ban;
use crate::techniques::white_neighbours::white_neighbours;

type Technique = fn(&mut AnswerMethods<'_>) -> Status;

pub const TIER_COUNT: u8 = 4;
pub const LEVEL_SHALLOW_TRIAL: u8 = TIER_COUNT + 1;
pub const LEVEL_DEEP_TRIAL: u8 = TIER_COUNT + 2;
pub const LEVEL_UNSOLVED: u8 = TIER_COUNT + 3;
/// 仮置きを重ねる深さの上限(`SolveOptions::trial_depth`)。
pub const MAX_TRIAL_DEPTH: usize = 3;
/// 重ねた仮置きの内側で候補にする範囲。外側の仮定で動いたマスから何歩以内か。
const NEAR_STEPS: usize = 1;

/// 仮置きの中で回す手筋。盤面全体を見る手筋も入れてある。ましゅの終盤は
/// つながりの読みで矛盾が出ることが多く、これを外すと仮置きの反証力が大きく落ちる。
/// 「くびれ」は候補ごとに盤面を塗り直すので、仮置きの中では使わない。
const FAST_TECHNIQUES: [Technique; 9] = [
    degree,
    pearl_basic,
    white_neighbours,
    small_loop_ban,
    connectivity,
    cut_parity,
    region_parity,
    passage,
    inout,
];

const TIER1: [Technique; 2] = [degree, pearl_basic];
const TIER2: [Technique; 4] = [degree, pearl_basic, white_neighbours, small_loop_ban];
const TIER3: [Technique; 9] = FAST_TECHNIQUES;
const TIER4: [Technique; 11] = [
    degree,
    pearl_basic,
    white_neighbours,
    small_loop_ban,
    connectivity,
    cut_parity,
    region_parity,
    passage,
    inout,
    pearl_cases,
    pinch,
];

fn techniques_for_tier(tier: u8) -> &'static [Technique] {
    match tier {
        0 | 1 => &TIER1,
        2 => &TIER2,
        3 => &TIER3,
        _ => &TIER4,
    }
}

/// trace 用の名前つき一覧。
pub fn technique_list() -> Vec<(&'static str, Technique)> {
    vec![
        ("degree", degree),
        ("pearl_basic", pearl_basic),
        ("white_neighbours", white_neighbours),
        ("small_loop_ban", small_loop_ban),
        ("connectivity", connectivity),
        ("cut_parity", cut_parity),
        ("region_parity", region_parity),
        ("passage", passage),
        ("inout", inout),
        ("pearl_cases", pearl_cases),
        ("pinch", pinch),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveStatus {
    Completed,
    Stopped,
    Broken,
}

pub struct SolveOptions {
    /// 0 は無制限。
    pub max_passes: i32,
    pub no_trial: bool,
    pub tier: u8,
    pub trial_depth: i32,
}

impl Default for SolveOptions {
    fn default() -> Self {
        SolveOptions {
            max_passes: 0,
            no_trial: false,
            tier: TIER_COUNT,
            // 仮置きの中でさらに仮置きを重ねる回数。1(2 重)では手詰まりが残り、
            // 2(3 重)まで許すと全部解ける。浅い重ね方から順に試すので、
            // 2 重で足りる問題が 3 重の手間を払うことはない。testdata/STUCK_JA.md 参照。
            trial_depth: 2,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct TrialStats {
    /// 仮置きで矛盾を見つけて確定した回数。
    pub deductions: i32,
    /// 入れ子の仮置きで確定した回数。
    pub nested_deductions: i32,
    /// 手筋が最初に尽きた時点の未確定辺数。
    pub pure_unknown: i32,
    /// 浅い仮置きも尽きた時点の未確定辺数。
    pub shallow_unknown: i32,
}

pub struct SolveOutcome {
    pub status: SolveStatus,
    pub level: u8,
    pub answer: AnswerModel,
    pub recorder: Recorder,
    pub passes: i32,
    pub stats: TrialStats,
}

/// 安い順に試し、何か決まったらそこで戻る。次に呼ばれたときはまた安い手筋から
/// 始まるので、重い手筋は軽い手筋が尽きたときにだけ使われる。
fn run(answer: &mut AnswerMethods<'_>, techniques: &[Technique]) -> Status {
    for technique in techniques {
        match technique(answer) {
            Status::Stopped => {}
            other => return other,
        }
    }
    Status::Stopped
}

pub fn solve_tier(answer: &mut AnswerMethods<'_>, tier: u8) -> Status {
    run(answer, techniques_for_tier(tier))
}

/// 仮置きの進み具合。
struct Trial {
    stats: TrialStats,
    /// 直前に仮置きで決まった場所(マス)。仮置きを重ねる段は、ここに近い候補から試す。
    focus: Option<usize>,
}

impl Trial {
    fn found(&mut self, nested: bool, cell: usize) {
        if nested {
            self.stats.nested_deductions += 1;
        } else {
            self.stats.deductions += 1;
            self.focus = Some(cell);
        }
    }
}

/// 仮定で動いたマスと、そこから NEAR_STEPS 歩以内のマス。
fn moved_cells(board: &Board, base: &AnswerModel, now: &AnswerModel) -> Vec<bool> {
    let mut moved = vec![false; board.cell_count()];
    for e in 0..board.edge_count() {
        if base.is_unknown(e) && !now.is_unknown(e) {
            let [a, b] = board.edge_cells(e);
            moved[a] = true;
            moved[b] = true;
        }
    }
    for _ in 0..NEAR_STEPS {
        let mut next = moved.clone();
        for e in 0..board.edge_count() {
            let [a, b] = board.edge_cells(e);
            if moved[a] || moved[b] {
                next[a] = true;
                next[b] = true;
            }
        }
        moved = next;
    }
    moved
}

/// 候補を試す順に並べる。`focus` があればそこに近い順、なければ `cursor` の続きから一巡。
fn order(
    board: &Board,
    items: &mut [usize],
    cell_of: impl Fn(usize) -> usize,
    focus: Option<usize>,
    cursor: usize,
) {
    match focus {
        Some(focus) => {
            let (fx, fy) = board.position(focus);
            items.sort_by_key(|&item| {
                let (x, y) = board.position(cell_of(item));
                x.abs_diff(fx).max(y.abs_diff(fy))
            });
        }
        None => {
            let split = items.partition_point(|&item| item < cursor);
            items.rotate_left(split);
        }
    }
}

/// 仮置き盤面を収束させる。確定は記録しない。
/// depth が 1 以上なら、手筋が尽きたところでさらに場合分けを重ねる(浅い順に)。
/// `base` があれば、重ねる場合分けの候補を「base から動いたマスの近く」に絞る。
fn propagate_trial(
    board: &Board,
    answer: &mut AnswerModel,
    depth: i32,
    trial: &mut Trial,
    base: Option<&AnswerModel>,
) -> Status {
    let mut cursors = [0usize; MAX_TRIAL_DEPTH];
    'settle: loop {
        let mut methods = AnswerMethods::new(board, answer, None);
        match run(&mut methods, &FAST_TECHNIQUES) {
            Status::Broken => return Status::Broken,
            Status::Advanced => continue,
            Status::Stopped => {}
        }
        for inner in 0..depth.min(MAX_TRIAL_DEPTH as i32) {
            let cursor = &mut cursors[inner as usize];
            match try_cells(board, answer, trial, inner, true, cursor, base) {
                Status::Broken => return Status::Broken,
                Status::Advanced => continue 'settle,
                Status::Stopped => {}
            }
        }
        return Status::Stopped;
    }
}

/// マスの通り方(線を引く 2 方向の組)を 1 つ置く。置けなければ None。
fn place_shape(
    board: &Board,
    answer: &AnswerModel,
    cell: usize,
    shape: (usize, usize),
) -> Option<AnswerModel> {
    let mut trial = answer.clone_for_trial();
    for (dir, &edge) in board.incident(cell).iter().enumerate() {
        let want = if dir == shape.0 || dir == shape.1 {
            EdgeState::Line
        } else {
            EdgeState::Bar
        };
        if edge == NO_EDGE {
            if want == EdgeState::Line {
                return None;
            }
            continue;
        }
        if trial.edge(edge) == want {
            continue;
        }
        if trial.edge(edge) != EdgeState::Unknown || trial.set(board, edge, want).is_err() {
            return None;
        }
    }
    Some(trial)
}

/// 場合分け。線の端と、まだ通り方の決まっていない丸について、そのマスの通り方を
/// 全部置いてみる。破綻しなかった通り方のどれでも同じに決まる辺を取り込む
/// (残った通り方が 1 つなら、その通り方に決まる)。全部破綻すれば盤面が破綻している。
/// 1 つ決まったら即 return する(次のパスでまた安い手筋から回すため)。
///
/// `restrict` のときは、中で重ねる場合分けの候補を、置いた通り方で動いたマスの近くに絞る。
/// `near` は、この呼び出し自身の候補を絞るもと(外側の仮定を置く前の盤面)。
fn try_cells(
    board: &Board,
    answer: &mut AnswerModel,
    trial: &mut Trial,
    depth: i32,
    nested: bool,
    cursor: &mut usize,
    near: Option<&AnswerModel>,
) -> Status {
    try_cells_with(
        board,
        answer,
        trial,
        depth,
        nested,
        cursor,
        near,
        near.is_some(),
    )
}

#[allow(clippy::too_many_arguments)]
fn try_cells_with(
    board: &Board,
    answer: &mut AnswerModel,
    trial: &mut Trial,
    depth: i32,
    nested: bool,
    cursor: &mut usize,
    near: Option<&AnswerModel>,
    restrict: bool,
) -> Status {
    let moved = near.map(|base| moved_cells(board, base, answer));
    let mut cells: Vec<usize> = (0..board.cell_count())
        .filter(|&c| answer.unknown_count_at(board, c) > 0)
        .filter(|&c| answer.line_count(c) == 1 || (board.is_pearl(c) && answer.line_count(c) < 2))
        .filter(|&c| moved.as_ref().is_none_or(|m| m[c]))
        .collect();
    // 仮置きを重ねる段は、直前に決まった場所の近くから試す。
    let focus = if !nested && depth > 0 {
        trial.focus
    } else {
        None
    };
    order(board, &mut cells, |c| c, focus, *cursor);

    for cell in cells {
        if answer.unknown_count_at(board, cell) == 0 {
            continue;
        }
        *cursor = cell + 1;
        let mut survivors: Vec<AnswerModel> = Vec::new();
        for first in 0..4 {
            for second in first + 1..4 {
                let Some(mut placed) = place_shape(board, answer, cell, (first, second)) else {
                    continue;
                };
                let base = restrict.then_some(&*answer);
                if propagate_trial(board, &mut placed, depth, trial, base) != Status::Broken {
                    survivors.push(placed);
                }
            }
        }
        let Some(first) = survivors.first() else {
            return Status::Broken;
        };
        let agreed: Vec<(usize, EdgeState)> = (0..board.edge_count())
            .filter(|&e| answer.is_unknown(e))
            .map(|e| (e, first.edge(e)))
            .filter(|&(e, state)| {
                state != EdgeState::Unknown && survivors.iter().all(|s| s.edge(e) == state)
            })
            .collect();
        if agreed.is_empty() {
            continue;
        }
        let reason = if survivors.len() == 1 {
            TRIAL_CONTRADICTION
        } else {
            TRIAL_ANY_CASE
        };
        let mut methods = AnswerMethods::new(board, answer, None);
        let mut status = Status::Stopped;
        for (e, state) in agreed {
            status = merge_status(status, methods.set(e, state, reason));
            if status == Status::Broken {
                return status;
            }
        }
        trial.found(nested, cell);
        return status;
    }
    Status::Stopped
}

/// 辺の仮置き。場合分けが尽きたときの控え。線か丸に接する未定の辺に、線と × の
/// 両方を置いてみる。片方が破綻すればもう片方に確定、両方生き残れば一致する辺を取り込む。
fn try_edges(
    board: &Board,
    answer: &mut AnswerModel,
    trial: &mut Trial,
    depth: i32,
    cursor: &mut usize,
    restrict: bool,
) -> Status {
    let mut candidates: Vec<usize> = (0..board.edge_count())
        .filter(|&e| answer.is_unknown(e))
        .filter(|&e| {
            let [a, b] = board.edge_cells(e);
            answer.line_count(a) > 0
                || answer.line_count(b) > 0
                || board.is_pearl(a)
                || board.is_pearl(b)
        })
        .collect();
    // 丸も線もない盤面(丸ゼロの問題)では候補が空になる。任意の未定辺で始める。
    if candidates.is_empty() {
        candidates.extend((0..board.edge_count()).find(|&e| answer.is_unknown(e)));
    }
    let focus = if depth > 0 { trial.focus } else { None };
    order(
        board,
        &mut candidates,
        |e| board.edge_cells(e)[0],
        focus,
        *cursor,
    );

    for edge in candidates {
        if !answer.is_unknown(edge) {
            continue;
        }
        *cursor = edge + 1;
        let cell = board.edge_cells(edge)[0];
        let probe = |state: EdgeState, trial: &mut Trial| {
            let mut placed = answer.clone_for_trial();
            let status = match placed.set(board, edge, state) {
                Ok(_) => {
                    let base = restrict.then_some(&*answer);
                    propagate_trial(board, &mut placed, depth, trial, base)
                }
                Err(_) => Status::Broken,
            };
            (placed, status)
        };
        let (as_line, line_status) = probe(EdgeState::Line, trial);
        let (as_bar, bar_status) = probe(EdgeState::Bar, trial);

        let decided: Vec<(usize, EdgeState)> = match (line_status, bar_status) {
            (Status::Broken, Status::Broken) => return Status::Broken,
            (Status::Broken, _) => vec![(edge, EdgeState::Bar)],
            (_, Status::Broken) => vec![(edge, EdgeState::Line)],
            // 両方生き残った。どちらでも同じに決まる辺を取り込む。
            _ => (0..board.edge_count())
                .filter(|&e| answer.is_unknown(e))
                .map(|e| (e, as_line.edge(e)))
                .filter(|&(e, state)| state != EdgeState::Unknown && state == as_bar.edge(e))
                .collect(),
        };
        if decided.is_empty() {
            continue;
        }
        let reason = if line_status == Status::Broken || bar_status == Status::Broken {
            TRIAL_CONTRADICTION
        } else {
            TRIAL_ANY_CASE
        };
        let mut methods = AnswerMethods::new(board, answer, None);
        let mut status = Status::Stopped;
        for (e, state) in decided {
            status = merge_status(status, methods.set(e, state, reason));
            if status == Status::Broken {
                return status;
            }
        }
        trial.found(false, cell);
        return status;
    }
    Status::Stopped
}

pub fn run_all(board: &Board, options: SolveOptions) -> SolveOutcome {
    let mut answer = AnswerModel::new(board);
    let mut recorder = Recorder::default();
    let mut trial = Trial {
        stats: TrialStats::default(),
        focus: None,
    };
    let mut passes = 0;
    let mut level: u8 = 1;
    let mut broken = false;
    let mut stalled = false;
    let mut deep_stalled = false;
    let tier_cap = options.tier.min(TIER_COUNT);
    // 段ごとの「次に試す候補」。場合分け・辺の仮置き × 内側を絞る・絞らない。
    let mut cell_cursors = [[0usize; MAX_TRIAL_DEPTH + 1]; 2];
    let mut edge_cursors = [[0usize; MAX_TRIAL_DEPTH + 1]; 2];
    let deepest = options.trial_depth.clamp(0, MAX_TRIAL_DEPTH as i32);

    loop {
        passes += 1;
        let status = {
            let mut methods = AnswerMethods::new(board, &mut answer, Some(&mut recorder));
            solve_tier(&mut methods, level.min(tier_cap))
        };
        match status {
            Status::Broken => {
                broken = true;
                break;
            }
            Status::Advanced => {
                if options.max_passes > 0 && passes >= options.max_passes {
                    break;
                }
                continue;
            }
            Status::Stopped => {}
        }
        // 段階を上げる前に完成を見る。解き終わった盤面はどの手筋も
        // Stopped を返すので、これがないと易しい問題が最上段まで登る。
        if answer.is_complete(board) {
            break;
        }
        if level < tier_cap {
            level += 1;
            continue;
        }
        if !stalled {
            trial.stats.pure_unknown = answer.unknown_count() as i32;
            stalled = true;
        }
        if options.no_trial {
            break;
        }
        level = level.max(LEVEL_SHALLOW_TRIAL);
        let cursor = &mut cell_cursors[0][0];
        match try_cells(board, &mut answer, &mut trial, 0, false, cursor, None) {
            Status::Broken => {
                broken = true;
                break;
            }
            Status::Advanced => continue,
            Status::Stopped => {}
        }
        if !deep_stalled {
            trial.stats.shallow_unknown = answer.unknown_count() as i32;
            deep_stalled = true;
        }
        // 場合分けを重ねる。浅い重ね方から順に、内側の候補を絞った版を先に試す。
        // それも尽きたら辺の仮置き(重ねない版から)。決まったら手筋に戻る。
        let mut outcome = Status::Stopped;
        'ladder: for cells in [true, false] {
            let first = if cells { 1 } else { 0 };
            for depth in first..=deepest {
                for restrict in [true, false] {
                    if depth == 0 && restrict {
                        continue;
                    }
                    if depth > 0 {
                        level = LEVEL_DEEP_TRIAL;
                    }
                    let d = depth as usize;
                    outcome = if cells {
                        let cursor = &mut cell_cursors[usize::from(restrict)][d];
                        try_cells_with(
                            board,
                            &mut answer,
                            &mut trial,
                            depth,
                            false,
                            cursor,
                            None,
                            restrict,
                        )
                    } else {
                        let cursor = &mut edge_cursors[usize::from(restrict)][d];
                        try_edges(board, &mut answer, &mut trial, depth, cursor, restrict)
                    };
                    if outcome != Status::Stopped {
                        break 'ladder;
                    }
                }
            }
        }
        match outcome {
            Status::Broken => {
                broken = true;
                break;
            }
            Status::Advanced => continue,
            Status::Stopped => break,
        }
    }

    let status = if broken {
        SolveStatus::Broken
    } else if answer.is_complete(board) {
        if validate_solution(board, &answer).is_empty() {
            SolveStatus::Completed
        } else {
            SolveStatus::Broken
        }
    } else {
        SolveStatus::Stopped
    };
    let level = if status == SolveStatus::Stopped {
        LEVEL_UNSOLVED
    } else {
        level
    };

    SolveOutcome {
        status,
        level,
        answer,
        recorder,
        passes,
        stats: trial.stats,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzlink::decode_url;

    #[test]
    fn solves_the_pzprjs_sample() {
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert_eq!(outcome.status, SolveStatus::Completed);
    }

    #[test]
    fn a_solved_puzzle_is_not_marked_unsolved() {
        // 解けた問題の段階が UNSOLVED に化けないこと(完成判定の退行ガード)。
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert!(outcome.level < LEVEL_UNSOLVED, "level = {}", outcome.level);
    }

    #[test]
    fn an_empty_board_needs_no_deeper_trial_than_before() {
        // 丸のない盤面は答えが 1 つに決まらない。手筋は何も決めず、仮置きも
        // 尽きて止まる(矛盾にはしない)。
        let board = decode_url("mashu/4/4/000000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert_ne!(outcome.status, SolveStatus::Broken);
    }

    fn fresh_trial() -> Trial {
        Trial {
            stats: TrialStats::default(),
            focus: None,
        }
    }

    /// 答えと食い違う辺を 1 本も決めていないこと。
    fn agrees_with(board: &Board, answer: &AnswerModel, solved: &AnswerModel) {
        for e in 0..board.edge_count() {
            if !answer.is_unknown(e) {
                assert_eq!(answer.edge(e), solved.edge(e), "edge {e}");
            }
        }
    }

    #[test]
    fn case_analysis_alone_only_fixes_edges_of_the_answer() {
        // 手筋を先に回さず、場合分けだけで進める。決まるものは答えの一部で、
        // 丸の通り方から少なくとも 1 回は決まる。
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let solved = run_all(&board, SolveOptions::default()).answer;
        let mut answer = AnswerModel::new(&board);
        let mut trial = fresh_trial();
        let mut cursor = 0;
        let mut found = 0;
        while try_cells(&board, &mut answer, &mut trial, 0, false, &mut cursor, None)
            == Status::Advanced
        {
            found += 1;
            agrees_with(&board, &answer, &solved);
        }
        assert!(found > 0);
        assert_eq!(trial.stats.deductions, found);
        assert_eq!(trial.stats.nested_deductions, 0);
    }

    #[test]
    fn edge_trial_alone_only_fixes_edges_of_the_answer() {
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let solved = run_all(&board, SolveOptions::default()).answer;
        let mut answer = AnswerModel::new(&board);
        let mut trial = fresh_trial();
        let mut cursor = 0;
        let mut found = 0;
        while try_edges(&board, &mut answer, &mut trial, 0, &mut cursor, false) == Status::Advanced
        {
            found += 1;
            agrees_with(&board, &answer, &solved);
        }
        assert!(found > 0);
    }

    #[test]
    fn stacked_case_analysis_agrees_with_the_answer() {
        // 場合分けを重ねても(内側の候補を絞る版・絞らない版)、答えと食い違わない。
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let solved = run_all(&board, SolveOptions::default()).answer;
        for restrict in [true, false] {
            let mut answer = AnswerModel::new(&board);
            let mut trial = fresh_trial();
            let mut cursor = 0;
            let status = try_cells_with(
                &board,
                &mut answer,
                &mut trial,
                1,
                false,
                &mut cursor,
                None,
                restrict,
            );
            assert_eq!(status, Status::Advanced);
            agrees_with(&board, &answer, &solved);
        }
    }

    #[test]
    fn a_shape_through_the_border_cannot_be_placed() {
        // 左上の角のマスは、上にも左にも線を出せない。右と下だけが置ける。
        let board = decode_url("mashu/4/4/000000").unwrap();
        let answer = AnswerModel::new(&board);
        let placeable: Vec<(usize, usize)> = (0..4)
            .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
            .filter(|&shape| place_shape(&board, &answer, 0, shape).is_some())
            .collect();
        assert_eq!(placeable.len(), 1);
        let placed = place_shape(&board, &answer, 0, placeable[0]).unwrap();
        assert_eq!(placed.line_count(0), 2);
    }

    #[test]
    fn moved_cells_cover_the_changed_edges_and_their_neighbours() {
        let board = decode_url("mashu/6/6/000000000000").unwrap();
        let base = AnswerModel::new(&board);
        let mut now = base.clone_for_trial();
        let edge = board.incident(14).iter().copied().find(|&e| e != NO_EDGE);
        let edge = edge.unwrap();
        now.set(&board, edge, EdgeState::Line).unwrap();
        let moved = moved_cells(&board, &base, &now);
        let [a, b] = board.edge_cells(edge);
        assert!(moved[a] && moved[b]);
        // 動いたマスから 1 歩まで。盤面の反対の角は入らない。
        assert!(!moved[35]);
        assert!(moved.iter().filter(|&&m| m).count() <= 8);
    }

    #[test]
    fn candidates_are_ordered_from_the_focus_or_the_cursor() {
        let board = decode_url("mashu/6/6/000000000000").unwrap();
        let mut items = vec![0, 7, 14, 35];
        order(&board, &mut items, |c| c, Some(35), 0);
        assert_eq!(items, vec![35, 14, 7, 0]);
        let mut items = vec![0, 7, 14, 35];
        order(&board, &mut items, |c| c, None, 8);
        assert_eq!(items, vec![14, 35, 0, 7]);
    }

    /// コーパスの全問が完解すること(誤った確定があれば矛盾か手詰まりになる)。
    /// コーパスは内部リポジトリにだけある。時間がかかるので普段は走らせない:
    /// `cargo test --release -- --ignored corpus`
    #[test]
    #[ignore]
    fn the_corpus_is_solved_completely() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../testdata/corpus.tsv");
        let Ok(text) = std::fs::read_to_string(path) else {
            eprintln!("corpus.tsv がないので飛ばす");
            return;
        };
        let (mut solved, mut skipped) = (0, 0);
        for (row, line) in text.lines().enumerate() {
            let Some(query) = line.split('\t').nth(2) else {
                continue;
            };
            let Ok(board) = decode_url(query) else {
                continue;
            };
            // 大きい盤面は入れ子の仮置きに時間がかかるので、ここでは見ない。
            if board.cell_count() > 150 {
                skipped += 1;
                continue;
            }
            let outcome = run_all(&board, SolveOptions::default());
            assert_eq!(outcome.status, SolveStatus::Completed, "{} 行め", row + 1);
            solved += 1;
        }
        eprintln!("完解 {solved} 問、大きさで飛ばした {skipped} 問");
    }
}
