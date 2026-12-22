//! 手筋ソルバーのドライバ。
//!
//! 安い段階から始め、止まったときだけ次の段階へ進む。手筋の段階は 1〜9(`LADDER`)、
//! その上に浅い仮置き・場合分けつきの仮置き・入れ子の仮置きの 3 段がある。
//! 難易度の主軸は「どの段階まで要ったか」。

use crate::answer_methods::{merge_status, AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::reasons::{TRIAL_ANY_CASE, TRIAL_CONTRADICTION};
use crate::solution::validate_solution;
use crate::status::Status;
use crate::techniques::bands::{narrow_bands, wide_bands};
use crate::techniques::black_adjacent::black_adjacent;
use crate::techniques::cases::{
    room_cases, room_cases_cached, room_sweep, room_sweep_cached, window_cases,
    window_cases_cached, CaseCache, BASIC,
};
use crate::techniques::clue::clue;
use crate::techniques::cut_white::cut_white;
use crate::techniques::packing::board_packing;
use crate::techniques::room_patterns::{
    large_rooms_in_trial, outside_cached, room_outside, room_patterns, room_rows,
};
use crate::techniques::three_in_line::three_in_line;

type Technique = fn(&mut AnswerMethods<'_>) -> Status;

/// 部屋ごと・窓ごとに調べる手筋の段階の数(`LADDER`)。
pub const LADDER_TIERS: u8 = 9;
/// 盤面全体の格子点の勘定。
pub const TIER_PACKING: u8 = LADDER_TIERS + 1;
/// 幅 6 の帯の部分列挙。
pub const TIER_BAND: u8 = LADDER_TIERS + 2;
/// 盤面全体・幅の広い帯の部分列挙と、帯どうしの候補の受け渡し。
pub const TIER_BOARD: u8 = LADDER_TIERS + 3;
pub const TIER_COUNT: u8 = TIER_BOARD;
pub const LEVEL_SHALLOW_TRIAL: u8 = TIER_COUNT + 1;
/// 仮置きの中で、部屋・窓の場合分けまで回す。
pub const LEVEL_CASE_TRIAL: u8 = TIER_COUNT + 2;
pub const LEVEL_DEEP_TRIAL: u8 = TIER_COUNT + 3;
/// 入れ子を 2 段以上にした仮置き。`--depth 2` 以上のときだけ回す。
pub const LEVEL_DEEPER_TRIAL: u8 = TIER_COUNT + 4;
pub const LEVEL_UNSOLVED: u8 = TIER_COUNT + 5;

/// 仮置きの中で回す手筋。大域手筋(cut_white)を外すと仮置きが破綻を検出できず
/// 効かなくなる(ましゅで実測)。部屋の置き方は小部屋・小予算のぶんだけを回す。
const FAST_TECHNIQUES: [Technique; 5] = BASIC;

/// 段階ごとに 1 つずつ手筋が増える。段階 n は先頭から `n + 1` 個を回す。
///
/// 並びは難しさの順。大部屋の行ごとの列挙(`room_rows`)は計算が安いので先に回したく
/// なるが、場合分けより前に置いても解ける問題も時間も変わらず、難易度の当てはまりは
/// 後ろに置くほうがよかった(これがないと解けない問題は 22 問で、申告の平均は ★4.3)。
const LADDER_NAMES: [&str; 10] = [
    "clue",
    "black_adjacent",
    "room_patterns",
    "three_in_line",
    "cut_white",
    "room_outside",
    "room_cases",
    "window_cases",
    "room_rows",
    "room_sweep",
];

type LadderStep = fn(&mut AnswerMethods<'_>, &mut CaseCache) -> Status;

const LADDER: [LadderStep; 10] = [
    |a, _| clue(a),
    |a, _| black_adjacent(a),
    |a, _| room_patterns(a),
    |a, _| three_in_line(a),
    |a, _| cut_white(a),
    |a, cache| outside_cached(a, &mut cache.outside),
    room_cases_cached,
    window_cases_cached,
    |a, _| room_rows(a),
    room_sweep_cached,
];

fn techniques_for_tier(tier: u8) -> &'static [LadderStep] {
    let tier = tier.clamp(1, LADDER_TIERS) as usize;
    &LADDER[..tier + 1]
}

pub fn technique_list() -> Vec<(&'static str, Technique)> {
    vec![
        ("clue", clue as Technique),
        ("black_adjacent", black_adjacent),
        ("room_patterns", room_patterns),
        ("three_in_line", three_in_line),
        ("cut_white", cut_white),
        ("room_outside", room_outside),
        ("room_cases", room_cases),
        ("window_cases", window_cases),
        ("room_rows", room_rows),
        ("room_sweep", room_sweep),
        ("board_packing", board_packing),
        ("narrow_bands", narrow_bands),
        ("wide_bands", wide_bands),
    ]
}

/// H8 から既存の手筋を 1 種類ずつ呼ぶ。通常の段階ドライバは従来の順序を使う。
pub(crate) fn borrow_step(
    answer: &mut AnswerMethods<'_>,
    stage: usize,
    cache: &mut CaseCache,
) -> Status {
    match stage {
        0..=9 => LADDER[stage](answer, cache),
        10 => board_packing(answer),
        11 => narrow_bands(answer),
        12 => wide_bands(answer),
        _ => unreachable!(),
    }
}

pub(crate) fn borrow_trial(
    board: &Board,
    answer: &mut AnswerModel,
    level: u8,
) -> (Status, usize) {
    let mut resume = 0;
    let mode = TrialMode {
        depth: i32::from(level == LEVEL_DEEP_TRIAL),
        outer: true,
        cases: level == LEVEL_CASE_TRIAL,
    };
    let status = try_solve(board, answer, &mut TrialStats::default(), mode, &mut resume);
    (status, resume.saturating_sub(1))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveStatus {
    Completed,
    Stopped,
    Broken,
}

#[derive(Clone, Debug)]
pub struct SolveOptions {
    /// 0 なら無制限。
    pub max_passes: i32,
    pub no_trial: bool,
    /// 使う手筋の段階の上限。
    pub tier: u8,
    /// 仮置きの入れ子の深さ。
    pub trial_depth: i32,
}

impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            max_passes: 0,
            no_trial: false,
            tier: TIER_COUNT,
            trial_depth: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TrialStats {
    pub deductions: i32,
    pub nested_deductions: i32,
    pub pure_unknown: i32,
    pub shallow_unknown: i32,
    /// 段階 n の手筋が止まった時点の未確定マス数(添字は n − 1)。そこまで行かずに
    /// 解けた段階は 0。
    pub stall: [i32; TIER_COUNT as usize],
}

pub struct SolveOutcome {
    pub status: SolveStatus,
    pub level: u8,
    pub answer: AnswerModel,
    pub recorder: Recorder,
    pub passes: i32,
    pub stats: TrialStats,
}

fn run(answer: &mut AnswerMethods<'_>, techniques: &[Technique]) -> Status {
    let mut result = Status::Stopped;
    for &technique in techniques {
        match technique(answer) {
            Status::Broken => return Status::Broken,
            Status::Advanced => result = Status::Advanced,
            Status::Stopped => {}
        }
    }
    result
}

/// 手筋ごとに、最後に進まなかったときの未確定マス数を覚える。
///
/// マスは未確定から確定へしか変わらないので、未確定の数が同じなら盤面も同じで、
/// もう一度呼んでも進まない。段階を上げるたびに下の段階の手筋を呼び直すので、
/// これがないと重い手筋(置き方の総当たりなど)を同じ盤面で何度も回すことになる。
#[derive(Clone, Copy, Debug)]
pub struct Stalled([usize; STAGE_COUNT]);

const STAGE_PACKING: usize = LADDER.len();
const STAGE_NARROW: usize = STAGE_PACKING + 1;
const STAGE_WIDE: usize = STAGE_PACKING + 2;
const STAGE_COUNT: usize = STAGE_PACKING + 3;
/// はしごのうち軽いほう(窓の場合分けまで)。帯の段階では、残りの重い手筋
/// (行ごとの列挙と置き方の総当たり)を幅 6 の帯の後に回す。
const LIGHT: usize = 8;

impl Default for Stalled {
    fn default() -> Self {
        Self([usize::MAX; STAGE_COUNT])
    }
}

impl Stalled {
    /// 同じ盤面で止まったことがある手筋は呼ばない。
    fn call(
        &mut self,
        stage: usize,
        answer: &mut AnswerMethods<'_>,
        technique: impl FnOnce(&mut AnswerMethods<'_>) -> Status,
    ) -> Status {
        let before = answer.answer.unknown_count();
        if self.0[stage] == before {
            return Status::Stopped;
        }
        let status = technique(answer);
        if answer.answer.unknown_count() == before && status != Status::Broken {
            self.0[stage] = before;
        }
        status
    }

    /// はしごの `from..to` 番目を順に回す。
    fn ladder(
        &mut self,
        answer: &mut AnswerMethods<'_>,
        from: usize,
        to: usize,
        cache: &mut CaseCache,
    ) -> Status {
        let mut result = Status::Stopped;
        for at in from..to {
            let status = self.call(at, answer, |answer| {
                crate::profile::time(LADDER_NAMES[at], || LADDER[at](answer, cache))
            });
            match status {
                Status::Broken => return Status::Broken,
                Status::Advanced => result = Status::Advanced,
                Status::Stopped => {}
            }
        }
        result
    }
}

/// 段階 `tier` までの手筋を 1 回ずつ回す。
///
/// 段階 9 までは、はしごの先頭から順に回す。段階 10 以上は盤面全体を調べる手筋が
/// 加わる。ここでは軽い順に回す(軽いはしご → 勘定 → 幅 6 の帯 → 重いはしご →
/// 広い帯・全盤)。どの順で回しても行き着く盤面は同じで、段階の意味は変わらない。
pub fn solve_tier(answer: &mut AnswerMethods<'_>, tier: u8, stalled: &mut Stalled) -> Status {
    solve_cached(answer, tier, stalled, &mut CaseCache::default())
}

fn solve_cached(
    answer: &mut AnswerMethods<'_>,
    tier: u8,
    stalled: &mut Stalled,
    cache: &mut CaseCache,
) -> Status {
    let top = techniques_for_tier(tier).len();
    if tier <= LADDER_TIERS {
        return stalled.ladder(answer, 0, top, cache);
    }
    let status = stalled.ladder(answer, 0, LIGHT, cache);
    if status != Status::Stopped || answer.answer.is_complete() {
        return status;
    }
    // 勘定で確定した色をそのまま帯に渡す。大部屋の探索を挟むと重い。
    let mut status = stalled.call(STAGE_PACKING, answer, |answer| {
        crate::profile::time("board_packing", || board_packing(answer))
    });
    if status == Status::Broken || answer.answer.is_complete() {
        return status;
    }
    if tier >= TIER_BAND {
        status = merge_status(status, stalled.call(STAGE_NARROW, answer, narrow_bands));
    }
    if status != Status::Stopped {
        return status;
    }
    let status = stalled.ladder(answer, LIGHT, top, cache);
    if status != Status::Stopped || tier < TIER_BOARD || answer.answer.is_complete() {
        return status;
    }
    stalled.call(STAGE_WIDE, answer, wide_bands)
}

/// 仮置き内の全確定盤面も独立検証する。最小手筋には連結・3 部屋禁の検出がないため、
/// これをしないとルール違反の枝を「生存」と誤認する。
fn completed_status(board: &Board, answer: &AnswerModel) -> Option<Status> {
    answer.is_complete().then(|| {
        if validate_solution(board, answer).is_empty() {
            Status::Stopped
        } else {
            Status::Broken
        }
    })
}

/// 仮置きの進め方。
#[derive(Clone, Copy)]
struct TrialMode {
    /// 仮置きの中でさらに仮置きする深さ。
    depth: i32,
    /// いちばん外側の仮置きか(入れ子の内側ではないか)。
    outer: bool,
    /// 基本手筋が止まったら、部屋・窓の場合分けも回す。
    cases: bool,
}

fn propagate_trial(
    board: &Board,
    answer: &mut AnswerModel,
    mode: TrialMode,
    stats: &mut TrialStats,
) -> Status {
    let TrialMode {
        depth,
        outer,
        cases,
    } = mode;
    let mut resume = 0;
    loop {
        if let Some(status) = completed_status(board, answer) {
            return status;
        }
        let before = answer.unknown_count();
        let status = {
            let mut methods = AnswerMethods::new(board, answer, None);
            run(&mut methods, &FAST_TECHNIQUES)
        };
        if status == Status::Broken {
            return Status::Broken;
        }
        if status == Status::Stopped || answer.unknown_count() == before {
            let deep = crate::tuning::trial_deep();
            if (deep == 1 || (deep == 2 && outer)) && answer.unknown_count() > 0 {
                let mut methods = AnswerMethods::new(board, answer, None);
                match large_rooms_in_trial(&mut methods) {
                    Status::Broken => return Status::Broken,
                    Status::Advanced => continue,
                    Status::Stopped => {}
                }
            }
            if cases && answer.unknown_count() > 0 {
                let mut methods = AnswerMethods::new(board, answer, None);
                let mut status = room_cases(&mut methods);
                if status == Status::Stopped {
                    status = window_cases(&mut methods);
                }
                if status == Status::Stopped && crate::tuning::case_trial_sweep() > 0 {
                    status = room_sweep(&mut methods);
                }
                match status {
                    Status::Broken => return Status::Broken,
                    Status::Advanced => continue,
                    Status::Stopped => {}
                }
            }
            if depth > 0 && answer.unknown_count() > 0 {
                let mut nested = TrialStats::default();
                let inner_mode = TrialMode {
                    depth: depth - 1,
                    outer: false,
                    cases: false,
                };
                let inner = try_solve(board, answer, &mut nested, inner_mode, &mut resume);
                stats.nested_deductions += nested.deductions + nested.nested_deductions;
                match inner {
                    Status::Broken => return Status::Broken,
                    Status::Advanced => continue,
                    Status::Stopped => {}
                }
            }
            return completed_status(board, answer).unwrap_or(Status::Stopped);
        }
    }
}

/// 未確定マスを黒・白の両方で試す。片方の破綻と、両方に共通する確定を取り込む。
///
/// `resume` は前回確定を出したマスの次。毎回先頭から試し直すと、確定の出ないマスを
/// 確定 1 つごとに全部やり直すことになる。続きから一巡して何も出なければ手詰まり。
fn try_solve(
    board: &Board,
    answer: &mut AnswerModel,
    stats: &mut TrialStats,
    mode: TrialMode,
    resume: &mut usize,
) -> Status {
    let outer = mode.outer;
    let count = board.cell_count();
    let start = *resume % count;
    for offset in 0..count {
        let index = (start + offset) % count;
        if !answer.is_unknown(index) {
            continue;
        }
        let mut outcomes = Vec::new();
        for state in [CellState::Black, CellState::White] {
            let mut trial = answer.clone_for_trial();
            if trial.set(index, state).is_err() {
                continue;
            }
            let status = propagate_trial(board, &mut trial, mode, stats);
            outcomes.push((state, status, trial));
        }
        if outcomes.len() < 2 {
            continue;
        }
        let broken: Vec<bool> = outcomes
            .iter()
            .map(|(_, status, _)| *status == Status::Broken)
            .collect();
        if broken.iter().all(|&is_broken| is_broken) {
            return Status::Broken;
        }
        if let Some(at) = broken.iter().position(|&is_broken| is_broken) {
            let other = outcomes[1 - at].0;
            if outer && crate::trial_probe::enabled() {
                crate::trial_probe::contradiction(board, answer, index, outcomes[at].0);
            }
            stats.deductions += 1;
            *resume = index + 1;
            let mut methods = AnswerMethods::new(board, answer, None);
            return methods.set(index, other, TRIAL_CONTRADICTION);
        }
        let agreed: Vec<(usize, CellState)> = (0..count)
            .filter_map(|cell| {
                if !answer.is_unknown(cell) {
                    return None;
                }
                let a = outcomes[0].2.state(cell);
                let b = outcomes[1].2.state(cell);
                (a == b && a != CellState::Unknown).then_some((cell, a))
            })
            .collect();
        if !agreed.is_empty() {
            if outer && crate::trial_probe::enabled() {
                crate::trial_probe::agreement(board, answer, index, agreed.len());
            }
            stats.deductions += 1;
            *resume = index + 1;
            let mut methods = AnswerMethods::new(board, answer, None);
            let mut result = Status::Stopped;
            for (cell, state) in agreed {
                result = merge_status(result, methods.set(cell, state, TRIAL_ANY_CASE));
            }
            return result;
        }
    }
    Status::Stopped
}

/// 解の個数の判定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solutions {
    None,
    One,
    Many,
    /// 探索が上限に達して決められなかった。
    Unknown,
}

impl Solutions {
    pub fn label(self) -> &'static str {
        match self {
            Solutions::None => "0",
            Solutions::One => "1",
            Solutions::Many => "2+",
            Solutions::Unknown => "?",
        }
    }

    /// 一意でないと分かったとき以外は真。難易度を出すかどうかに使う。
    pub fn may_be_unique(self) -> bool {
        matches!(self, Solutions::One | Solutions::Unknown)
    }
}

/// 解いて、解の個数も決める。画面と CLI の既定の解き方。
///
/// 手筋(仮置きなし)で止まったら、先に途中盤面から解を数える。仮置きを回すのは一意と
/// 分かったときだけ。複数解の盤面で仮置きを回すと分単位で戻らず、しかも何も決まらない
/// (コーパスを崩した 13,659 盤面で 59 枚が 120 秒を超えた)。数え切れなかったときも
/// 仮置きは回さず、[`Solutions::Unknown`] で返す。
///
/// `max_nodes` は 100 マスまでの盤面での探索の上限。探索の 1 手の手間はマス数に比例するので、
/// 広い盤面では上限をマス数に反比例させる(30×30 で 2M 手を回すと 20 秒を超える)。
pub fn judge(board: &Board, options: SolveOptions, max_nodes: u64) -> (SolveOutcome, Solutions) {
    let (outcome, solutions, _) = judge_with_logic(board, options, max_nodes);
    (outcome, solutions)
}

/// The third result retains the trial-free trace when the returned answer used trials.
pub(crate) fn judge_with_logic(
    board: &Board,
    options: SolveOptions,
    max_nodes: u64,
) -> (SolveOutcome, Solutions, Option<SolveOutcome>) {
    let outcome = run_all(
        board,
        SolveOptions {
            no_trial: true,
            ..options
        },
    );
    // 手筋はすべて健全な演繹なので、完解できたなら解は一意、破綻したなら解はない。
    match outcome.status {
        SolveStatus::Completed => return (outcome, Solutions::One, None),
        SolveStatus::Broken => return (outcome, Solutions::None, None),
        SolveStatus::Stopped => {}
    }
    let cells = board.cell_count().max(100) as u64;
    let nodes = (max_nodes.saturating_mul(100) / cells).max(1);
    let found = crate::search::count_solutions_from(board, outcome.answer.clone(), 2, nodes);
    let solutions = match (found.solutions.len(), found.aborted) {
        (0, false) => Solutions::None,
        (1, false) => Solutions::One,
        (n, _) if n >= 2 => Solutions::Many,
        _ => Solutions::Unknown,
    };
    if solutions == Solutions::One && !options.no_trial {
        // 一意なのに手筋で解けない。仮置きでどこまで要るかを測る。
        return (run_all(board, options), solutions, Some(outcome));
    }
    (outcome, solutions, None)
}

pub fn run_all(board: &Board, options: SolveOptions) -> SolveOutcome {
    let mut answer = AnswerModel::new(board);
    let mut recorder = Recorder::default();
    let mut passes = 0;
    let mut broken = false;
    let mut stats = TrialStats::default();
    let mut stalled = false;
    let mut deep_stalled = false;
    let mut level = 1u8;
    let mut shallow_resume = 0;
    let mut case_resume = 0;
    let mut deep_resume = vec![0usize; options.trial_depth.max(0) as usize];
    let mut stale = Stalled::default();
    // 部屋番号や窓の番号はこの盤面内だけで有効。
    let mut cache = CaseCache::default();

    loop {
        passes += 1;
        let status = {
            let mut methods = AnswerMethods::new(board, &mut answer, Some(&mut recorder));
            solve_cached(
                &mut methods,
                level.min(options.tier),
                &mut stale,
                &mut cache,
            )
        };
        if status == Status::Broken {
            broken = true;
            break;
        }
        if status == Status::Advanced {
            if options.max_passes > 0 && passes >= options.max_passes {
                break;
            }
            continue;
        }
        if answer.is_complete() {
            break;
        }
        if !stalled {
            stats.stall[level as usize - 1] = answer.unknown_count() as i32;
        }
        if level < options.tier.min(TIER_COUNT) {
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
        let plain = TrialMode {
            depth: 0,
            outer: true,
            cases: false,
        };
        let shallow = try_solve(board, &mut answer, &mut stats, plain, &mut shallow_resume);
        if shallow == Status::Broken {
            broken = true;
            break;
        }
        if shallow == Status::Advanced {
            continue;
        }
        if !deep_stalled {
            stats.shallow_unknown = answer.unknown_count() as i32;
            deep_stalled = true;
        }
        if options.trial_depth == 0 {
            break;
        }
        if crate::tuning::case_trial() > 0 {
            level = level.max(LEVEL_CASE_TRIAL);
            let with_cases = TrialMode {
                cases: true,
                ..plain
            };
            let cased = try_solve(board, &mut answer, &mut stats, with_cases, &mut case_resume);
            if cased == Status::Broken {
                broken = true;
                break;
            }
            if cased == Status::Advanced {
                continue;
            }
        }
        if crate::tuning::nested_trial() == 0 {
            break;
        }
        // 入れ子は 1 段ずつ深くする。浅いほうで進んだら、また安い段階からやり直す。
        let mut deep = Status::Stopped;
        for depth in 1..=options.trial_depth {
            level = level.max(if depth == 1 {
                LEVEL_DEEP_TRIAL
            } else {
                LEVEL_DEEPER_TRIAL
            });
            let nested = TrialMode { depth, ..plain };
            let resume = &mut deep_resume[depth as usize - 1];
            deep = try_solve(board, &mut answer, &mut stats, nested, resume);
            if deep != Status::Stopped {
                break;
            }
        }
        if deep == Status::Broken {
            broken = true;
            break;
        }
        if deep == Status::Stopped {
            break;
        }
    }

    let status = if broken {
        SolveStatus::Broken
    } else if answer.is_complete() {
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

    #[test]
    fn a_zero_room_is_solved_at_tier_one() {
        let board = Board::new(2, 1, vec![false], vec![], vec![Some(0)]).unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert_eq!(outcome.status, SolveStatus::Completed);
        assert_eq!(outcome.level, 1);
    }

    #[test]
    fn judge_counts_the_answers_of_a_stalled_board() {
        // 数字のない 3×3 の 1 部屋。手筋では何も決まらず、解はいくつもある。
        let board = Board::new(3, 3, vec![false; 6], vec![false; 6], vec![None]).unwrap();
        let (outcome, solutions) = judge(&board, SolveOptions::default(), 100_000);
        assert_eq!(outcome.status, SolveStatus::Stopped);
        assert_eq!(solutions, Solutions::Many);
        assert!(!solutions.may_be_unique());
        // 探索が上限に達したら、複数解とも一意とも言わない。
        let (_, solutions) = judge(&board, SolveOptions::default(), 1);
        assert_eq!(solutions, Solutions::Unknown);
        assert!(solutions.may_be_unique());
    }

    #[test]
    fn judge_takes_a_finished_board_as_unique() {
        let board = Board::new(2, 1, vec![false], vec![], vec![Some(0)]).unwrap();
        let (outcome, solutions) = judge(&board, SolveOptions::default(), 1);
        assert_eq!(outcome.status, SolveStatus::Completed);
        assert_eq!(solutions, Solutions::One);
    }

    fn solve_without_trial(url: &str) -> SolveOutcome {
        let board = crate::puzzlink::decode_url(url).unwrap();
        run_all(
            &board,
            SolveOptions {
                no_trial: true,
                ..SolveOptions::default()
            },
        )
    }

    /// 較正コーパス(`testdata/corpus.tsv`)の問題を ID で引く。
    fn corpus(id: &str) -> String {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../testdata/corpus.tsv");
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .find_map(|line| {
                let mut fields = line.split('\t');
                (fields.next() == Some(id)).then(|| fields.nth(1).unwrap().to_string())
            })
            .unwrap()
    }

    fn level_without_trial(id: &str) -> u8 {
        let outcome = solve_without_trial(&corpus(id));
        assert_eq!(outcome.status, SolveStatus::Completed, "#{id}");
        outcome.level
    }

    /// #111964: 上と左右が盤面の端の 10 in 5×6 は、部屋単体では置き方が数百通りある。
    /// 下の 1 列(1 マス部屋 3 つと 1 in 1×2)との噛み合わせで 1 通りに絞れる。
    #[test]
    fn a_packed_room_is_settled_against_its_neighbours() {
        assert_eq!(level_without_trial("111964"), 9);
    }

    /// #110143: 7 in 3×6 の置き方 12 通りのそれぞれで、隣の 8 の大部屋が詰むかを見る。
    #[test]
    fn a_sweep_looks_into_the_neighbouring_large_room() {
        assert_eq!(level_without_trial("110143"), 9);
    }

    /// #155979: 幅 1 の輪になった 25 の部屋。縦に細い部分でも詰め込みの上界が効き、
    /// 部屋のすぐ外が白になって詰む窓まで見ないと、置き方が絞れない。
    #[test]
    fn a_ring_shaped_room_is_listed() {
        assert_eq!(level_without_trial("155979"), 5);
    }

    /// #120663: 盤面全体が 1 部屋(中に仕切りがある)の 9。黒のない窓から先に
    /// 分けないと、81 マスの探索が終わらない。
    #[test]
    fn a_room_covering_the_board_is_searched_window_first() {
        assert_eq!(level_without_trial("120663"), 5);
    }

    /// #120072: コの字の 16。置き方は 1 通りで、格子点を 1 つも無駄にできない。
    /// 外周沿いの黒を 1 つおきに数える勘定があるので、置き方の探索で決まる
    /// (この勘定が甘かった頃は、マスごとに証人を探して予算が尽きていた)。
    #[test]
    fn a_room_with_one_placement_is_settled_by_counting_lattice_points() {
        assert_eq!(level_without_trial("120072"), 5);
    }

    /// #112300: 9×18 の盤面ほぼ全体が 1 部屋で、数字は詰め込みの上限の 54。
    /// 置き方を探すと終わらないが、外周沿いの黒を 1 つおきに数えれば格子点の余りは 1 しかなく、
    /// 行ごとの列挙で決まる。
    #[test]
    fn a_board_sized_room_at_its_packing_limit_is_settled_row_by_row() {
        assert_eq!(level_without_trial("112300"), 8);
    }

    /// 部屋の外への結論(腹の白など)で解ける問題は、その段階で止まる。
    #[test]
    fn a_puzzle_solved_by_outside_cells_stops_at_that_tier() {
        let outcome = solve_without_trial("heyawake/6/6/aa66aapv0fu0g2i3k");
        assert_eq!(outcome.status, SolveStatus::Completed);
        assert_eq!(outcome.level, 5);
    }
}
