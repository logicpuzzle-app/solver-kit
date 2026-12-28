use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, LINE_NONE};
use crate::board::{to_id, to_pos, Board};
use crate::position::Position;
use crate::reasons::{TRIAL_ANY_CASE, TRIAL_CONTRADICTION, TRIAL_LINE_CONTRADICTION};
use crate::status::Status;
use crate::techniques::add_black_cell_with_number::add_black_cell_with_number;
use crate::techniques::add_fixed_line::add_fixed_line;
use crate::techniques::add_white_around_black::add_white_around_black;
use crate::techniques::add_white_cell_with_zero::add_white_cell_with_zero;
use crate::techniques::cut_parity::cut_parity;
use crate::techniques::line_number_theory::line_number_theory;
use crate::techniques::row_col_line_number_theory::row_col_line_number_theory;

#[derive(Clone, Debug, Default)]
pub struct TrialStats {
    pub trial_deductions: i32,
    pub max_trial_count: i32,
    pub passes: i32,
    /// Cells still undecided the first time the techniques ran out, before any trial.
    ///
    /// Ported from nurikabe-kit, where this turned out to be the single most useful
    /// difficulty feature: technique fire counts track board size rather than difficulty,
    /// but "how far pure deduction got you" separates the ratings cleanly.
    pub pure_undecided: i32,
    /// The deepest stage of reasoning the puzzle actually needed (see `LEVEL_*`).
    ///
    /// `solve` is already a cascade: each stage only runs when every cheaper stage has
    /// stalled, so the deepest stage that ever fired is exactly "the minimum set of
    /// techniques that solves this puzzle". Humans rate puzzles the same way — by how far
    /// down the list of techniques they had to go, not by how many deductions they made.
    pub level: u8,
    /// Deepest human stage (1–10), zero in legacy mode.
    pub human_level: u8,
    /// Undecided black/white cells when stages 1–8 first stall.
    pub human_undecided: i32,
    /// Deductions recorded by F1 and F2, respectively.
    pub short_deductions: i32,
    pub deep_deductions: i32,
    /// Successful E2b invocations (same recorder reasons as E2).
    pub human_pair_cases: u32,
    /// Successful B2 invocations (same recorder reason as B1).
    pub human_triple_counts: u32,
    /// Deterministic F2 work units, accumulated across the solve.
    pub human_deep_work: u64,
    /// Work units of the last resorts, counted like `human_deep_work` and held to the
    /// same budget.
    pub human_resort_work: u64,
    /// The strength of reading the last resorts last got somewhere with. A weaker
    /// reading finds nothing a stronger one misses, so the next round starts here.
    pub human_resort_strength: u8,
    /// Recorder reason and propagation depth of the first committed F2 move.
    pub human_first_deep_reason: &'static str,
    pub human_first_deep_passes: i32,
    /// Passes of the human cascade that advanced, by the technique that advanced them
    /// (indexed by `STEP_*`). One pass is one step: the cheapest technique that still had
    /// something to say, applied once.
    pub human_steps: [u32; STEP_KINDS],
    /// Undecided cells just before the first step of each kind. Meaningful only where
    /// `human_steps` is non-zero.
    pub human_first_remaining: [i32; STEP_KINDS],
}

/// Kinds of step in the human cascade, cheapest first. Index into `TrialStats::human_steps`.
pub const STEP_BASIC: u8 = 1;
pub const STEP_ARROW_COUNT: u8 = 2;
pub const STEP_ROW_COL: u8 = 3;
pub const STEP_CUT_PARITY: u8 = 4;
pub const STEP_REGION_PARITY: u8 = 5;
pub const STEP_ARTICULATION: u8 = 6;
pub const STEP_LINEAR_PARITY: u8 = 7;
pub const STEP_LINE_COUNT: u8 = 8;
pub const STEP_GLOBAL_LOOP: u8 = 9;
pub const STEP_BOTTLENECK: u8 = 10;
pub const STEP_ARROW_PAIRS: u8 = 11;
pub const STEP_CHECKERBOARD: u8 = 12;
pub const STEP_ARROW_TRIPLES: u8 = 13;
pub const STEP_FORBIDDEN: u8 = 14;
pub const STEP_FORBIDDEN_TRIPLES: u8 = 15;
pub const STEP_PARITY_FORBIDDEN: u8 = 16;
pub const STEP_PARITY_FORBIDDEN_TRIPLES: u8 = 17;
pub const STEP_TWO_CHOICES: u8 = 18;
pub const STEP_ARROW_CHOICES: u8 = 19;
pub const STEP_ARROW_PAIR_CHOICES: u8 = 20;
pub const STEP_PATH_CHOICES: u8 = 21;
pub const STEP_SHORT_TRIAL: u8 = 22;
pub const STEP_DEEP_TRIAL: u8 = 23;
/// The last resorts, tried only where every step above has nothing more to say, so that
/// no solve the cascade already finished changes.
pub const STEP_WIDE_ARROW_CHOICES: u8 = 24;
pub const STEP_WIDE_PATH_CHOICES: u8 = 25;
/// A wide case split or an assumption, read with more than the plain rules: up to the
/// forbidden shapes, then with case splits inside it. `STEP_TRIAL_PAIRS`, a reading with
/// only the pairs of arrows and the bottlenecks added, is no longer tried: it found too
/// little for what it cost. Its number is kept so that the others stay where they are.
pub const STEP_TRIAL_PAIRS: u8 = 26;
pub const STEP_TRIAL_FORBIDDEN: u8 = 27;
pub const STEP_TRIAL_CASES: u8 = 28;
pub const STEP_KINDS: usize = 29;

/// The `human_deep_budget` to rate a puzzle with: the smallest that loses no 10x10 solve in
/// the calibration corpus. Larger boards can still run out, and then count as unfinished;
/// without a limit a few of them take minutes for an answer nobody would call a technique.
pub const HUMAN_DEEP_BUDGET: u64 = 8506;

/// The `human_resort_budget` to rate a puzzle with. The last resorts are what is tried
/// once everything else has stalled; without a limit they finish nearly every puzzle
/// the cascade cannot, some after many minutes. The work is counted in passes of the
/// cascade inside their assumptions, weighted by what a pass costs: a few seconds on a
/// 10x10 board, more on a larger one as with everything else the solver does.
pub const HUMAN_RESORT_BUDGET: u64 = 100_000;

impl TrialStats {
    /// Count one advancing pass of the human cascade.
    pub(crate) fn record_human_step(&mut self, kind: u8, remaining: i32) {
        let kind = usize::from(kind);
        if self.human_steps[kind] == 0 {
            self.human_first_remaining[kind] = remaining;
        }
        self.human_steps[kind] += 1;
    }
}

/// Stages of reasoning, cheapest first. The number is the difficulty model's main axis.
pub const LEVEL_BASIC: u8 = 1;
pub const LEVEL_ROW_COL: u8 = 2;
pub const LEVEL_CUT_PARITY: u8 = 3;
pub const LEVEL_LINE_THEORY: u8 = 4;
pub const LEVEL_TRIAL: u8 = 5;
pub const LEVEL_UNSOLVED: u8 = 6;

pub fn solve(answer: &mut AnswerMethods<'_>) -> Status {
    solve_at(answer, &mut 0)
}

/// `solve`, recording the deepest stage that fired into `level`.
pub fn solve_at(answer: &mut AnswerMethods<'_>, level: &mut u8) -> Status {
    let mut reached = |stage: u8, status: Status| {
        if status == Status::Advanced {
            *level = (*level).max(stage);
        }
        status
    };
    add_white_around_black(answer);
    let status1 = reached(LEVEL_BASIC, add_black_cell_with_number(answer));
    if status1 == Status::Broken {
        return Status::Broken;
    }
    let status2 = reached(LEVEL_BASIC, add_white_cell_with_zero(answer));
    let status4 = reached(LEVEL_BASIC, add_fixed_line(answer));
    if status4 == Status::Broken {
        return Status::Broken;
    }
    if answer.has_small_loop() {
        return Status::Broken;
    }
    if status1 == Status::Stopped && status2 == Status::Stopped && status4 == Status::Stopped {
        let status5 = reached(LEVEL_ROW_COL, row_col_line_number_theory(answer));
        if status5 == Status::Stopped {
            let status6 = reached(LEVEL_CUT_PARITY, cut_parity(answer));
            if status6 == Status::Stopped {
                return reached(LEVEL_LINE_THEORY, line_number_theory(answer));
            }
            return status6;
        }
        return status5;
    }
    Status::Advanced
}

#[derive(Clone)]
enum Broken {
    Cell {
        count: i32,
        target: Position,
        black: bool,
        any_case: bool,
    },
    Edge {
        count: i32,
        line: [Position; 2],
        line_value: bool,
    },
}

fn propagate_trial(
    board: &Board,
    model: &mut AnswerModel,
    min_count: i32,
    ge: bool,
) -> (
    Status,
    i32,
    crate::ordered::OrderedSet,
    crate::ordered::OrderedSet,
) {
    let mut methods = AnswerMethods::new(board, model, None);
    let mut status = Status::Advanced;
    let mut count = 0;
    while status == Status::Advanced {
        status = solve(&mut methods);
        count += 1;
        if (ge && count >= min_count) || (!ge && count > min_count) {
            status = Status::Stopped;
        }
    }
    (status, count, methods.new_blacks, methods.new_whites)
}

fn try_solve(answer: &mut AnswerMethods<'_>, stats: &mut TrialStats) -> Status {
    let board = answer.board;
    let mut broken_list = Vec::new();
    let mut min_count_flag = false;
    let mut min_count = 100;

    if !min_count_flag {
        for i in 0..board.cell.len() {
            let target = Position {
                x: i as i32 % board.cols,
                y: i as i32 / board.cols,
            };
            if board.cell[i].qnum != -1
                || answer.answer.black_cells.contains(to_id(target))
                || answer.answer.white_cells.contains(to_id(target))
                || answer.answer.inner_line.contains(to_id(target))
                || answer.answer.edge.contains_key(to_id(target))
            {
                continue;
            }
            let mut black_model = answer.answer.clone_for_trial();
            black_model.black_cells.insert(to_id(target));
            let (black_status, black_count, black_new, black_whites) =
                propagate_trial(board, &mut black_model, min_count, false);
            if black_status == Status::Broken {
                broken_list.push(Broken::Cell {
                    count: black_count,
                    target,
                    black: false,
                    any_case: false,
                });
                if black_count == 1 {
                    min_count_flag = true;
                    break;
                }
                min_count = min_count.min(black_count);
            }

            let mut white_model = answer.answer.clone_for_trial();
            white_model.white_cells.insert(to_id(target));
            let (white_status, white_count, white_new_black, white_new) =
                propagate_trial(board, &mut white_model, min_count, false);
            if white_status == Status::Broken {
                broken_list.push(Broken::Cell {
                    count: white_count,
                    target,
                    black: true,
                    any_case: false,
                });
                if white_count == 1 {
                    min_count_flag = true;
                    break;
                }
                min_count = min_count.min(white_count);
            }
            if let Some(id) = black_new.iter().find(|id| white_new_black.contains(*id)) {
                let count = black_count.max(white_count);
                min_count = min_count.min(count);
                broken_list.push(Broken::Cell {
                    count,
                    target: to_pos(id),
                    black: true,
                    any_case: true,
                });
            }
            if let Some(id) = black_whites.iter().find(|id| white_new.contains(*id)) {
                let count = black_count.max(white_count);
                min_count = min_count.min(count);
                broken_list.push(Broken::Cell {
                    count,
                    target: to_pos(id),
                    black: false,
                    any_case: true,
                });
            };
        }
    }

    for y in 0..board.rows {
        for x in 0..board.cols - 1 {
            let target = Position { x, y };
            let other = Position { x: x + 1, y };
            if answer
                .answer
                .horizontal
                .get(to_id(target))
                .copied()
                .unwrap_or(LINE_NONE)
                != LINE_NONE
                || answer.forbidden(target)
                || answer.forbidden(other)
            {
                continue;
            }
            let mut line_model = answer.answer.clone_for_trial();
            line_model.add_line(&[target, other]);
            let (line_status, line_count, line_blacks, line_whites) =
                propagate_trial(board, &mut line_model, min_count, false);
            if line_status == Status::Broken {
                broken_list.push(Broken::Edge {
                    count: line_count,
                    line: [target, other],
                    line_value: false,
                });
                if line_count == 1 {
                    min_count_flag = true;
                    min_count = line_count;
                    break;
                }
                min_count = min_count.min(line_count);
            }
            let mut bar_model = answer.answer.clone_for_trial();
            bar_model.set_line_bar(target, other);
            let (bar_status, bar_count, bar_blacks, bar_whites) =
                propagate_trial(board, &mut bar_model, min_count, false);
            if bar_status == Status::Broken {
                broken_list.push(Broken::Edge {
                    count: bar_count,
                    line: [target, other],
                    line_value: true,
                });
                if bar_count == 1 {
                    min_count_flag = true;
                    break;
                }
                min_count = min_count.min(bar_count);
            }
            if let Some(id) = line_blacks.iter().find(|id| bar_blacks.contains(*id)) {
                let count = line_count.max(bar_count);
                min_count = min_count.min(count);
                broken_list.push(Broken::Cell {
                    count,
                    target: to_pos(id),
                    black: true,
                    any_case: true,
                });
            }
            if let Some(id) = line_whites.iter().find(|id| bar_whites.contains(*id)) {
                let count = line_count.max(bar_count);
                min_count = min_count.min(count);
                broken_list.push(Broken::Cell {
                    count,
                    target: to_pos(id),
                    black: false,
                    any_case: true,
                });
            };
        }
    }

    for y in 0..board.rows - 1 {
        for x in 0..board.cols {
            let target = Position { x, y };
            let other = Position { x, y: y + 1 };
            if answer
                .answer
                .vertical
                .get(to_id(target))
                .copied()
                .unwrap_or(LINE_NONE)
                != LINE_NONE
                || answer.forbidden(target)
                || answer.forbidden(other)
            {
                continue;
            }
            let mut line_model = answer.answer.clone_for_trial();
            line_model.add_line(&[target, other]);
            let (line_status, line_count, _, _) =
                propagate_trial(board, &mut line_model, min_count, true);
            if line_status == Status::Broken {
                broken_list.push(Broken::Edge {
                    count: line_count,
                    line: [target, other],
                    line_value: false,
                });
                if line_count == 1 {
                    min_count_flag = true;
                    break;
                }
                min_count = min_count.min(line_count);
            }
            let mut bar_model = answer.answer.clone_for_trial();
            bar_model.set_line_bar(target, other);
            let (bar_status, bar_count, _, _) =
                propagate_trial(board, &mut bar_model, min_count, true);
            if bar_status == Status::Broken {
                broken_list.push(Broken::Edge {
                    count: bar_count,
                    line: [target, other],
                    line_value: true,
                });
                if bar_count == 1 {
                    min_count_flag = true;
                    break;
                }
                min_count = min_count.min(bar_count);
            }
        }
    }
    let _ = min_count_flag;
    if broken_list.is_empty() {
        return Status::Stopped;
    }
    for broken in broken_list {
        let count = match broken {
            Broken::Cell { count, .. } | Broken::Edge { count, .. } => count,
        };
        stats.trial_deductions += 1;
        stats.max_trial_count = stats.max_trial_count.max(count);
        match broken {
            Broken::Cell {
                target,
                black,
                any_case,
                ..
            } => {
                let reason = if any_case {
                    TRIAL_ANY_CASE
                } else {
                    TRIAL_CONTRADICTION
                };
                if black {
                    answer.add_black_cell(target, reason);
                } else {
                    answer.add_white_cell(target, reason);
                }
            }
            Broken::Edge {
                line, line_value, ..
            } => {
                if line_value {
                    answer.answer.add_line(&line);
                    if let Some(recorder) = &mut answer.recorder {
                        recorder.add("line", line.to_vec(), TRIAL_LINE_CONTRADICTION);
                    }
                } else {
                    answer.answer.set_line_bar(line[0], line[1]);
                    if let Some(recorder) = &mut answer.recorder {
                        recorder.add("bar", line.to_vec(), TRIAL_LINE_CONTRADICTION);
                    }
                }
            }
        }
    }
    Status::Advanced
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveStatus {
    Completed,
    Stopped,
    Broken,
}

pub struct SolveOutcome {
    pub status: SolveStatus,
    pub answer: AnswerModel,
    pub recorder: Recorder,
    pub stats: TrialStats,
    /// The solve as a sequence of steps, one per advancing pass. Filled only by the human
    /// cascade (`SolveOptions::human`); the default solver leaves it empty.
    pub steps: Vec<SolveStep>,
}

/// One step of the human cascade: what a single pass of one technique decided.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SolveStep {
    /// Which technique made the step (`STEP_*`).
    pub kind: u8,
    /// The level of that technique in the cascade (1-9).
    pub level: u8,
    /// Cells newly shaded.
    pub blacks: Vec<Position>,
    /// Cells newly known to be on the loop, before any line through them is known.
    pub whites: Vec<Position>,
    /// Line segments newly drawn, each named by its left cell (horizontal) or upper cell
    /// (vertical).
    pub horizontal_lines: Vec<Position>,
    pub vertical_lines: Vec<Position>,
    /// Segments newly known to carry no line, named the same way.
    pub horizontal_bars: Vec<Position>,
    pub vertical_bars: Vec<Position>,
    /// The reasons the recorder gave for the deductions of this step, without repeats.
    pub reasons: Vec<&'static str>,
}

impl SolveStep {
    pub fn is_empty(&self) -> bool {
        self.blacks.is_empty()
            && self.whites.is_empty()
            && self.horizontal_lines.is_empty()
            && self.vertical_lines.is_empty()
            && self.horizontal_bars.is_empty()
            && self.vertical_bars.is_empty()
    }
}

#[derive(Default)]
pub struct SolveOptions {
    pub human: bool,
    pub no_trial: bool,
    pub max_passes: i32,
    /// Maximum F2 work units; zero leaves deep lookahead unlimited.
    pub human_deep_budget: u64,
    /// Maximum work units of the last resorts; zero leaves them unlimited.
    pub human_resort_budget: u64,
}

pub fn run_all(board: &Board, initial: Option<AnswerModel>, options: SolveOptions) -> SolveOutcome {
    if options.human {
        return crate::techniques::human::run(board, initial, options);
    }
    let mut answer = initial.unwrap_or_default();
    let mut recorder = Recorder::default();
    let mut stats = TrialStats::default();
    let mut status = Status::Advanced;
    let mut stalled = false;
    let clue_cells = board.cell.iter().filter(|cell| cell.qnum >= 0).count() as i32;
    while status == Status::Advanced {
        let mut methods = AnswerMethods::new(board, &mut answer, Some(&mut recorder));
        stats.passes += 1;
        let mut level = stats.level;
        status = solve_at(&mut methods, &mut level);
        stats.level = level;
        if status == Status::Stopped && !methods.answer.is_single_line() && !stalled {
            let decided =
                (methods.answer.black_cells.len() + methods.answer.white_cells.len()) as i32;
            stats.pure_undecided = (board.cols * board.rows - clue_cells) - decided;
            stalled = true;
        }
        if !options.no_trial && status == Status::Stopped && !methods.answer.is_single_line() {
            status = try_solve(&mut methods, &mut stats);
            if status == Status::Advanced {
                stats.level = stats.level.max(LEVEL_TRIAL);
            }
        }
        if options.max_passes > 0 && stats.passes >= options.max_passes {
            break;
        }
    }
    let final_status = match status {
        Status::Broken => SolveStatus::Broken,
        Status::Stopped if answer.is_single_line() => SolveStatus::Completed,
        _ => SolveStatus::Stopped,
    };
    if final_status == SolveStatus::Stopped {
        stats.level = LEVEL_UNSOLVED;
    } else if stats.level == 0 {
        stats.level = LEVEL_BASIC;
    }
    SolveOutcome {
        status: final_status,
        answer,
        recorder,
        stats,
        steps: Vec::new(),
    }
}
