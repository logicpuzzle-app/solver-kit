//! Opt-in human deduction cascade. The legacy solver has its own entry point.
mod arrows;
mod bottleneck;
mod cases;
mod graph;
mod parity;

use super::{
    add_black_cell_with_number::add_black_cell_with_number, add_fixed_line::add_fixed_line,
    add_white_around_black::add_white_around_black,
    add_white_cell_with_zero::add_white_cell_with_zero, cut_parity::cut_parity,
    line_number_theory::line_number_theory, row_col_line_number_theory::row_col_line_number_theory,
};
use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, LINE_BAR, LINE_LINE};
use crate::board::{to_id, to_pos, Board};
use crate::position::{around, Position};
use crate::reasons::CLOSED_LOOP_BLACK;
use crate::solver::{
    SolveOptions, SolveOutcome, SolveStatus, SolveStep, TrialStats, STEP_ARROW_CHOICES,
    STEP_ARROW_COUNT, STEP_ARROW_PAIRS, STEP_ARROW_PAIR_CHOICES, STEP_ARROW_TRIPLES,
    STEP_ARTICULATION, STEP_BASIC, STEP_BOTTLENECK, STEP_CHECKERBOARD, STEP_CUT_PARITY,
    STEP_DEEP_TRIAL, STEP_FORBIDDEN, STEP_FORBIDDEN_TRIPLES, STEP_GLOBAL_LOOP, STEP_LINEAR_PARITY,
    STEP_LINE_COUNT, STEP_PARITY_FORBIDDEN, STEP_PARITY_FORBIDDEN_TRIPLES, STEP_PATH_CHOICES,
    STEP_REGION_PARITY, STEP_ROW_COL, STEP_SHORT_TRIAL, STEP_TRIAL_CASES, STEP_TRIAL_FORBIDDEN,
    STEP_TWO_CHOICES, STEP_WIDE_ARROW_CHOICES, STEP_WIDE_PATH_CHOICES,
};
use crate::status::Status;

fn positions(board: &Board) -> impl Iterator<Item = Position> + '_ {
    (0..board.rows).flat_map(|y| (0..board.cols).map(move |x| Position { x, y }))
}

fn playable(a: &AnswerMethods<'_>, p: Position) -> bool {
    a.board.in_board(p) && a.board.at(p).qnum == -1 && !a.has_black_cell(p)
}

fn white(a: &AnswerMethods<'_>, p: Position) -> bool {
    a.has_white_cell(p) || a.has_line(p) || a.is_line_edge(p)
}

fn undecided(a: &AnswerMethods<'_>, p: Position) -> bool {
    playable(a, p) && !white(a, p)
}

fn consistent(a: &AnswerMethods<'_>) -> bool {
    for p in a.answer.black_positions() {
        if !a.board.in_board(p)
            || a.board.at(p).qnum != -1
            || white(a, p)
            || around(p)
                .iter()
                .any(|(q, _)| a.board.in_board(*q) && a.has_black_cell(*q))
        {
            return false;
        }
    }
    !a.has_small_loop()
}

fn basic(a: &mut AnswerMethods<'_>) -> Status {
    if !consistent(a) {
        return Status::Broken;
    }
    let mut changed = add_white_around_black(a) == Status::Advanced;
    for technique in [
        add_black_cell_with_number,
        add_white_cell_with_zero,
        add_fixed_line,
    ] {
        match technique(a) {
            Status::Broken => return Status::Broken,
            Status::Advanced => changed = true,
            Status::Stopped => {}
        }
    }
    if !consistent(a) {
        return Status::Broken;
    }
    if changed {
        Status::Advanced
    } else {
        Status::Stopped
    }
}

// The branch cascade is the explicit list in E: basic, A1/A2 counting,
// existing counting theorems, C and D. B1 remains a main-board technique.
fn deduce_pure(
    a: &mut AnswerMethods<'_>,
    arrow_pairs: bool,
    branch_g2_used: &mut bool,
    saved: Option<&mut Option<(graph::Graph, parity::Parity)>>,
) -> (Status, u8, u8, u8) {
    for (human, legacy, kind, technique) in [
        (
            1,
            1,
            STEP_BASIC,
            basic as fn(&mut AnswerMethods<'_>) -> Status,
        ),
        (2, 1, STEP_ARROW_COUNT, arrows::count),
        (3, 2, STEP_ROW_COL, row_col_line_number_theory),
        (3, 3, STEP_CUT_PARITY, cut_parity),
    ] {
        let status = technique(a);
        if status != Status::Stopped {
            return (status, human, legacy, kind);
        }
    }
    let graph = graph::Analysis::new(a);
    let status = graph.parity(a);
    if status != Status::Stopped {
        return (status, 3, 3, STEP_REGION_PARITY);
    }
    let status = graph.articulation_white(a);
    if status != Status::Stopped {
        return (status, 3, 3, STEP_ARTICULATION);
    }
    let Some(parity) = parity::Parity::new(a, &graph.graph) else {
        return (Status::Broken, 3, 3, STEP_LINEAR_PARITY);
    };
    let status = parity.deduce(a, &graph.graph);
    if status != Status::Stopped {
        return (status, 3, 3, STEP_LINEAR_PARITY);
    }
    let status = line_number_theory(a);
    if status != Status::Stopped {
        return (status, 4, 4, STEP_LINE_COUNT);
    }
    let status = graph.global_loop(a);
    if status != Status::Stopped {
        return (status, 4, 4, STEP_GLOBAL_LOOP);
    }
    // On large hypothetical boards, quadratic vertex-cut enumeration is
    // deliberately omitted. The main-board cascade always checks it.
    if arrow_pairs || (!*branch_g2_used && a.board.cell.len() <= 150) {
        *branch_g2_used = true;
        let status = bottleneck::deduce(a, &graph.graph);
        if status != Status::Stopped {
            return (status, 4, 4, STEP_BOTTLENECK);
        }
    }
    if arrow_pairs {
        let status = arrows::count_pairs(a);
        if status != Status::Stopped {
            return (status, 5, 4, STEP_ARROW_PAIRS);
        }
    }
    let status = graph.checkerboard(a);
    if status != Status::Stopped {
        return (status, 5, 4, STEP_CHECKERBOARD);
    }
    if let Some(saved) = saved {
        *saved = Some((graph.graph, parity));
    }
    (Status::Stopped, 0, 0, 0)
}

fn deduce(
    a: &mut AnswerMethods<'_>,
    cache: &mut arrows::PairCache,
    stats: &mut TrialStats,
) -> (Status, u8, u8, u8) {
    deduce_to(a, cache, stats, 7)
}

// The cascade up to a stage: 6 stops before the case splits.
fn deduce_to(
    a: &mut AnswerMethods<'_>,
    cache: &mut arrows::PairCache,
    stats: &mut TrialStats,
    stage: u8,
) -> (Status, u8, u8, u8) {
    let mut saved = None;
    let pure = deduce_pure(a, true, &mut false, Some(&mut saved));
    if pure.0 != Status::Stopped {
        return pure;
    }
    let status = arrows::count_triples(a, None);
    if status != Status::Stopped {
        if status == Status::Advanced {
            stats.human_triple_counts += 1;
        }
        return (status, 5, 4, STEP_ARROW_TRIPLES);
    }
    cache.begin_pass();
    cache.track(a);
    let status = arrows::count_forbidden(a, cache);
    if status != Status::Stopped {
        return (status, 6, 4, STEP_FORBIDDEN);
    }
    let status = arrows::count_triples(a, Some(cache));
    if status != Status::Stopped {
        if status == Status::Advanced {
            stats.human_triple_counts += 1;
        }
        return (status, 6, 4, STEP_FORBIDDEN_TRIPLES);
    }
    let status = arrows::count_parity_forbidden(a, cache);
    if status != Status::Stopped {
        return (status, 6, 4, STEP_PARITY_FORBIDDEN);
    }
    let status = arrows::count_triples(a, Some(cache));
    if status != Status::Stopped {
        if status == Status::Advanced {
            stats.human_triple_counts += 1;
        }
        return (status, 6, 4, STEP_PARITY_FORBIDDEN_TRIPLES);
    }
    if stage < 7 {
        return (Status::Stopped, 0, 0, 0);
    }
    let status = cases::two_choices(a);
    if status != Status::Stopped {
        return (status, 7, 4, STEP_TWO_CHOICES);
    }
    let status = cases::arrow_choices(a, cache);
    if status != Status::Stopped {
        return (status, 7, 4, STEP_ARROW_CHOICES);
    }
    let status = cases::arrow_pair_choices(a, cache);
    if status != Status::Stopped {
        if status == Status::Advanced {
            stats.human_pair_cases += 1;
        }
        return (status, 7, 4, STEP_ARROW_PAIR_CHOICES);
    }
    let (graph, parity) = saved.expect("unchanged pure pass retains its parity analysis");
    let status = cases::path_choices(a, &graph, &parity);
    if status != Status::Stopped {
        return (status, 7, 4, STEP_PATH_CHOICES);
    }
    (Status::Stopped, 0, 0, 0)
}

// What is left when every step above has stalled. Trying these only then keeps every
// solve the cascade already finished exactly as it was.
fn last_resort(
    a: &mut AnswerMethods<'_>,
    cache: &mut arrows::PairCache,
    stats: &mut TrialStats,
    budget: u64,
) -> (Status, u8) {
    let graph = graph::Analysis::new(a);
    let Some(parity) = parity::Parity::new(a, &graph.graph) else {
        return (Status::Broken, STEP_WIDE_PATH_CHOICES);
    };
    cases::set_resort_work(stats.human_resort_work, budget);
    // The pass that has just stalled left in `cache` what it found out about this
    // board. Every assumption below starts from a copy of it.
    cases::set_seed(Some(cache.for_assumptions(a)));
    cases::begin_resort(a);
    let mut found = (Status::Stopped, 0);
    // Each round reads its assumptions with one more layer of the cascade. A reading
    // with only the pairs of arrows added finds too little for what it costs, so the
    // first long one goes up to the forbidden shapes at once.
    for (strength, trial) in [(0, 0), (2, STEP_TRIAL_FORBIDDEN), (3, STEP_TRIAL_CASES)] {
        // A weaker reading finds nothing a stronger one misses, so do not repeat the
        // ones that had already failed when the last step was found.
        if strength != 0 && strength < stats.human_resort_strength {
            continue;
        }
        found = cases::with_strength(strength, || {
            for round in 0..3 {
                cases::begin_round(a, round);
                let status = cases::wide_arrow_choices(a, cache);
                if status != Status::Stopped {
                    let kind = if strength == 0 {
                        STEP_WIDE_ARROW_CHOICES
                    } else {
                        trial
                    };
                    return (status, kind);
                }
                let status = cases::wide_path_choices(a, &graph.graph, &parity);
                if status != Status::Stopped {
                    let kind = if strength == 0 {
                        STEP_WIDE_PATH_CHOICES
                    } else {
                        trial
                    };
                    return (status, kind);
                }
                if strength != 0 {
                    let status = cases::strong_trial(a, stats);
                    if status != Status::Stopped {
                        return (status, trial);
                    }
                }
            }
            (Status::Stopped, trial)
        });
        if found.0 != Status::Stopped {
            stats.human_resort_strength = strength;
            break;
        }
    }
    cases::set_seed(None);
    stats.human_resort_work = cases::resort_work();
    found
}

fn finish_loop(a: &mut AnswerMethods<'_>) -> Status {
    if !a.answer.has_loop {
        return Status::Stopped;
    }
    if !consistent(a) {
        return Status::Broken;
    }
    for p in positions(a.board) {
        if undecided(a, p) {
            a.add_black_cell(p, CLOSED_LOOP_BLACK);
        }
    }
    // A closed loop has visited every white cell. Check the remaining blacks and
    // all numbered arrows, including those for which no candidates remain.
    if !consistent(a) || !a.answer.white_cells.is_empty() || !a.answer.edge.is_empty() {
        return Status::Broken;
    }
    for p in positions(a.board) {
        let clue = a.board.at(p);
        if clue.qnum < 0 || clue.qdir <= 0 {
            continue;
        }
        let d = crate::position::DIRS[clue.qdir as usize];
        let mut q = crate::position::add(p, d);
        let mut count = 0;
        while a.board.in_board(q) {
            count += i32::from(a.has_black_cell(q));
            q = crate::position::add(q, d);
        }
        if count != clue.qnum {
            return Status::Broken;
        }
    }
    Status::Advanced
}

pub(crate) fn run(
    board: &Board,
    initial: Option<AnswerModel>,
    options: SolveOptions,
) -> SolveOutcome {
    cases::reset_rounds();
    let mut answer = initial.unwrap_or_default();
    let mut recorder = Recorder::default();
    let mut stats = TrialStats::default();
    let mut pure_stalled = false;
    let mut deep_stalled = false;
    let mut cache = arrows::PairCache::default();
    let mut steps = Vec::new();
    let mut before = Marks::of(&answer, &recorder);
    // The technique of the pass just finished, until its step has been written down.
    let mut pending: Option<(u8, u8)> = None;
    let status = loop {
        if let Some((kind, level)) = pending.take() {
            push_step(&mut steps, &before, &answer, &recorder, kind, level);
            before = Marks::of(&answer, &recorder);
        }
        let mut a = AnswerMethods::new(board, &mut answer, Some(&mut recorder));
        stats.passes += 1;
        if a.answer.has_loop {
            break if finish_loop(&mut a) == Status::Broken {
                SolveStatus::Broken
            } else {
                SolveStatus::Completed
            };
        }
        let remaining = positions(board).filter(|p| undecided(&a, *p)).count() as i32;
        let (mut status, human, legacy, kind) = deduce(&mut a, &mut cache, &mut stats);
        if status == Status::Broken {
            break SolveStatus::Broken;
        }
        if status == Status::Advanced {
            stats.human_level = stats.human_level.max(human);
            stats.level = stats.level.max(legacy);
            stats.record_human_step(kind, remaining);
            pending = Some((kind, human));
        } else if !a.answer.has_loop {
            if !pure_stalled {
                stats.pure_undecided =
                    positions(board).filter(|p| undecided(&a, *p)).count() as i32;
                pure_stalled = true;
            }
            let mut snapshots = Vec::new();
            let retain_snapshots = !options.no_trial
                && (options.human_deep_budget == 0
                    || stats.human_deep_work < options.human_deep_budget);
            status = cases::short_trial(
                &mut a,
                &mut stats,
                retain_snapshots.then_some(&mut snapshots),
            );
            if status == Status::Advanced {
                stats.human_level = stats.human_level.max(8);
                stats.level = stats.level.max(5);
                stats.record_human_step(STEP_SHORT_TRIAL, remaining);
                pending = Some((STEP_SHORT_TRIAL, 8));
            } else {
                if !deep_stalled {
                    stats.human_undecided =
                        positions(board).filter(|p| undecided(&a, *p)).count() as i32;
                    deep_stalled = true;
                }
                if !options.no_trial {
                    status =
                        cases::deep_trial(&mut a, &mut stats, snapshots, options.human_deep_budget);
                    if status == Status::Advanced {
                        stats.human_level = 9;
                        stats.level = 5;
                        stats.record_human_step(STEP_DEEP_TRIAL, remaining);
                        pending = Some((STEP_DEEP_TRIAL, 9));
                    }
                    if status == Status::Stopped {
                        let (resort, kind) = last_resort(
                            &mut a,
                            &mut cache,
                            &mut stats,
                            options.human_resort_budget,
                        );
                        status = resort;
                        if status == Status::Advanced {
                            stats.human_level = 9;
                            stats.level = 5;
                            stats.record_human_step(kind, remaining);
                            pending = Some((kind, 9));
                        }
                    }
                }
            }
            if status == Status::Stopped {
                break SolveStatus::Stopped;
            }
        }
        if options.max_passes > 0 && stats.passes >= options.max_passes {
            break SolveStatus::Stopped;
        }
    };
    if status == SolveStatus::Stopped {
        stats.level = 6;
        stats.human_level = 10;
    } else {
        stats.level = stats.level.max(1);
        stats.human_level = stats.human_level.max(1);
    }
    // The last pass, and the cells shaded once the loop has closed, which no technique claims.
    let (kind, level) = pending.unwrap_or((STEP_BASIC, 1));
    push_step(&mut steps, &before, &answer, &recorder, kind, level);
    SolveOutcome {
        status,
        answer,
        recorder,
        stats,
        steps,
    }
}

/// What is decided at one moment, kept to tell afterwards what a pass added.
struct Marks {
    blacks: crate::ordered::OrderedSet,
    whites: crate::ordered::OrderedSet,
    horizontal: crate::ordered::OrderedMap<i8>,
    vertical: crate::ordered::OrderedMap<i8>,
    recorded: usize,
}

impl Marks {
    fn of(answer: &AnswerModel, recorder: &Recorder) -> Self {
        Marks {
            blacks: answer.black_cells.clone(),
            whites: answer.white_cells.clone(),
            horizontal: answer.horizontal.clone(),
            vertical: answer.vertical.clone(),
            recorded: recorder.entries.len(),
        }
    }
}

/// Writes down what the pass since `before` decided.
///
/// A pass of the basic techniques runs them to a standstill, which can settle half the
/// board; it is split into one step per run of deductions made for the same reason, so that
/// a reader can follow it. A pass of any other technique is one step.
fn push_step(
    steps: &mut Vec<SolveStep>,
    before: &Marks,
    answer: &AnswerModel,
    recorder: &Recorder,
    kind: u8,
    level: u8,
) {
    use std::collections::HashSet;
    let first = steps.len();
    let mut blacks = HashSet::new();
    let mut whites = HashSet::new();
    // Segments already written down in this pass: (horizontal?, state, cell).
    let mut segments = HashSet::new();
    let mut step = SolveStep {
        kind,
        level,
        ..Default::default()
    };
    for entry in &recorder.entries[before.recorded..] {
        if kind == STEP_BASIC && !step.reasons.is_empty() && step.reasons[0] != entry.reason {
            if !step.is_empty() {
                steps.push(step);
            }
            step = SolveStep {
                kind,
                level,
                ..Default::default()
            };
        }
        if !step.reasons.contains(&entry.reason) {
            step.reasons.push(entry.reason);
        }
        match entry.kind {
            "black" => {
                for p in &entry.cells {
                    if !before.blacks.contains(to_id(*p)) && blacks.insert(to_id(*p)) {
                        step.blacks.push(*p);
                    }
                }
            }
            "white" => {
                for p in &entry.cells {
                    if !before.whites.contains(to_id(*p)) && whites.insert(to_id(*p)) {
                        step.whites.push(*p);
                    }
                }
            }
            "line" | "bar" => {
                let state = if entry.kind == "line" {
                    LINE_LINE
                } else {
                    LINE_BAR
                };
                for pair in entry.cells.windows(2) {
                    let (p, q) = (pair[0], pair[1]);
                    let across = p.y == q.y;
                    let first = if (across && p.x < q.x) || (!across && p.y < q.y) {
                        p
                    } else {
                        q
                    };
                    let was = if across {
                        &before.horizontal
                    } else {
                        &before.vertical
                    };
                    if was.get(to_id(first)) == Some(&state)
                        || !segments.insert((across, state, to_id(first)))
                    {
                        continue;
                    }
                    match (across, state == LINE_LINE) {
                        (true, true) => step.horizontal_lines.push(first),
                        (false, true) => step.vertical_lines.push(first),
                        (true, false) => step.horizontal_bars.push(first),
                        (false, false) => step.vertical_bars.push(first),
                    }
                }
            }
            _ => {}
        }
    }
    // Whatever the recorder did not see goes with the last step of the pass: segments ruled
    // out, which it never records, and anything a technique set without going through it.
    let added = |now: &crate::ordered::OrderedMap<i8>,
                 was: &crate::ordered::OrderedMap<i8>,
                 across: bool,
                 state: i8| {
        now.iter()
            .filter(|(id, value)| {
                **value == state
                    && was.get(*id) != Some(&state)
                    && !segments.contains(&(across, state, *id))
            })
            .map(|(id, _)| to_pos(id))
            .collect::<Vec<_>>()
    };
    let horizontal = (&answer.horizontal, &before.horizontal);
    let vertical = (&answer.vertical, &before.vertical);
    step.blacks.extend(
        answer
            .black_cells
            .iter()
            .filter(|id| !before.blacks.contains(*id) && !blacks.contains(id))
            .map(to_pos),
    );
    step.whites.extend(
        answer
            .white_cells
            .iter()
            .filter(|id| !before.whites.contains(*id) && !whites.contains(id))
            .map(to_pos),
    );
    step.horizontal_lines
        .extend(added(horizontal.0, horizontal.1, true, LINE_LINE));
    step.vertical_lines
        .extend(added(vertical.0, vertical.1, false, LINE_LINE));
    step.horizontal_bars
        .extend(added(horizontal.0, horizontal.1, true, LINE_BAR));
    step.vertical_bars
        .extend(added(vertical.0, vertical.1, false, LINE_BAR));
    if !step.is_empty() {
        steps.push(step);
    } else if steps.len() > first {
        // Nothing left over: the reasons of the emptied tail still belong to the pass.
        let last = steps.len() - 1;
        for reason in step.reasons {
            if !steps[last].reasons.contains(&reason) {
                steps[last].reasons.push(reason);
            }
        }
    }
}
