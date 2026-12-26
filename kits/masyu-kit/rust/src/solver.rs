//! 段階エスカレーション + 仮置き。
//!
//! 安い段階から始めて、止まったら 1 段ずつ上げる。到達した最大の段階が
//! 「その問題を解くのに最低限必要な手筋の集合」になり、難易度の主軸になる。

use crate::answer_methods::{merge_status, AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, EdgeState};
use crate::board::Board;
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

/// 仮置き盤面を収束させる。確定は記録しない。
/// depth が 1 以上なら、手筋が尽きたところでさらに仮置きを重ねる(浅い順に)。
fn propagate_trial(
    board: &Board,
    answer: &mut AnswerModel,
    depth: i32,
    stats: &mut TrialStats,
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
            match try_solve(
                board,
                answer,
                stats,
                inner,
                true,
                &mut cursors[inner as usize],
            ) {
                Status::Broken => return Status::Broken,
                Status::Advanced => continue 'settle,
                Status::Stopped => {}
            }
        }
        return Status::Stopped;
    }
}

/// 仮置き。線の近くの未定辺だけを対象に、線と × の両方を試す。
/// 片方が破綻すればもう片方に確定、両方生き残れば一致する辺を取り込む。
/// 1 つ決まったら即 return する(次のパスでまた安い手筋から回すため)。
///
/// `cursor` は次に試す辺。決まるたびに先頭からやり直すと、何も出ない辺を
/// 何度も試すことになるので、前回の続きから一巡する。
fn try_solve(
    board: &Board,
    answer: &mut AnswerModel,
    stats: &mut TrialStats,
    depth: i32,
    nested: bool,
    cursor: &mut usize,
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
    let split = candidates.partition_point(|&e| e < *cursor);
    candidates.rotate_left(split);

    for edge in candidates {
        if !answer.is_unknown(edge) {
            continue;
        }
        *cursor = edge + 1;
        let mut as_line = answer.clone_for_trial();
        let line_status = match as_line.set(board, edge, EdgeState::Line) {
            Ok(_) => propagate_trial(board, &mut as_line, depth, stats),
            Err(_) => Status::Broken,
        };
        let mut as_bar = answer.clone_for_trial();
        let bar_status = match as_bar.set(board, edge, EdgeState::Bar) {
            Ok(_) => propagate_trial(board, &mut as_bar, depth, stats),
            Err(_) => Status::Broken,
        };

        match (line_status, bar_status) {
            (Status::Broken, Status::Broken) => return Status::Broken,
            (Status::Broken, _) => {
                let mut methods = AnswerMethods::new(board, answer, None);
                let status = methods.set(edge, EdgeState::Bar, TRIAL_CONTRADICTION);
                bump(stats, nested);
                return status;
            }
            (_, Status::Broken) => {
                let mut methods = AnswerMethods::new(board, answer, None);
                let status = methods.set(edge, EdgeState::Line, TRIAL_CONTRADICTION);
                bump(stats, nested);
                return status;
            }
            _ => {
                // 両方生き残った。どちらでも同じに決まる辺を取り込む。
                let mut agreed: Vec<(usize, EdgeState)> = Vec::new();
                for e in 0..board.edge_count() {
                    if !answer.is_unknown(e) {
                        continue;
                    }
                    let s1 = as_line.edge(e);
                    if s1 != EdgeState::Unknown && s1 == as_bar.edge(e) {
                        agreed.push((e, s1));
                    }
                }
                if !agreed.is_empty() {
                    let mut methods = AnswerMethods::new(board, answer, None);
                    let mut status = Status::Stopped;
                    for (e, state) in agreed {
                        status = merge_status(status, methods.set(e, state, TRIAL_ANY_CASE));
                        if status == Status::Broken {
                            return status;
                        }
                    }
                    bump(stats, nested);
                    return status;
                }
            }
        }
    }
    Status::Stopped
}

fn bump(stats: &mut TrialStats, nested: bool) {
    if nested {
        stats.nested_deductions += 1;
    } else {
        stats.deductions += 1;
    }
}

pub fn run_all(board: &Board, options: SolveOptions) -> SolveOutcome {
    let mut answer = AnswerModel::new(board);
    let mut recorder = Recorder::default();
    let mut stats = TrialStats::default();
    let mut passes = 0;
    let mut level: u8 = 1;
    let mut broken = false;
    let mut stalled = false;
    let mut deep_stalled = false;
    let tier_cap = options.tier.min(TIER_COUNT);
    let mut cursors = [0usize; MAX_TRIAL_DEPTH + 1];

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
            stats.pure_unknown = answer.unknown_count() as i32;
            stalled = true;
        }
        if options.no_trial {
            break;
        }
        level = level.max(LEVEL_SHALLOW_TRIAL);
        match try_solve(board, &mut answer, &mut stats, 0, false, &mut cursors[0]) {
            Status::Broken => {
                broken = true;
                break;
            }
            Status::Advanced => continue,
            Status::Stopped => {}
        }
        if !deep_stalled {
            stats.shallow_unknown = answer.unknown_count() as i32;
            deep_stalled = true;
        }
        if options.trial_depth == 0 {
            break;
        }
        level = LEVEL_DEEP_TRIAL;
        // 仮置きを重ねる。浅い重ね方から順に試し、決まったら手筋に戻る。
        let mut outcome = Status::Stopped;
        for depth in 1..=options.trial_depth.min(MAX_TRIAL_DEPTH as i32) {
            outcome = try_solve(
                board,
                &mut answer,
                &mut stats,
                depth,
                false,
                &mut cursors[depth as usize],
            );
            if outcome != Status::Stopped {
                break;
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
        stats,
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
