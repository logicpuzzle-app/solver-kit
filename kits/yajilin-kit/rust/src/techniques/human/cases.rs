//! Bounded hypothetical branches. Only the assumption-free cascade can run
//! inside a branch; no engine, nested case split, or recursive lookahead.
use super::{
    arrows::{case_pair_placements, case_placements, open, PairCache},
    deduce_pure, finish_loop,
    graph::{set_edge, Graph},
    parity::Parity,
    positions, undecided, white,
};
use crate::answer_methods::AnswerMethods;
use crate::answer_model::{AnswerModel, LINE_BAR, LINE_LINE};
use crate::board::{to_id, Board};
use crate::ordered::OrderedSet;
use crate::position::{add, around, Position};
use crate::reasons::{
    ARROW_CASE_COMMON, ARROW_CASE_ONE, BOTH_CHOICES, PATH_CASE_COMMON, PATH_CASE_ONE, SHORT_BAR,
    SHORT_BLACK, SHORT_LINE, SHORT_WHITE, TRIAL_ANY_CASE, TRIAL_CONTRADICTION,
    TRIAL_LINE_CONTRADICTION, TWO_CHOICE_CONTRADICTION,
};
use crate::solver::TrialStats;
use crate::status::Status;

#[derive(Clone, Copy, Debug)]
pub(super) enum Decision {
    Cell { p: Position, black: bool },
    Edge { pair: [Position; 2], line: bool },
}

impl Decision {
    fn assume(self, model: &mut AnswerModel) {
        match self {
            Self::Cell { p, black: true } => {
                model.black_cells.insert(to_id(p));
            }
            Self::Cell { p, black: false } => {
                model.white_cells.insert(to_id(p));
            }
            Self::Edge { pair, line: true } => model.add_line(&pair),
            Self::Edge { pair, line: false } => model.set_line_bar(pair[0], pair[1]),
        }
    }
    pub(super) fn opposite(self) -> Self {
        match self {
            Self::Cell { p, black } => Self::Cell { p, black: !black },
            Self::Edge { pair, line } => Self::Edge { pair, line: !line },
        }
    }

    fn short_reason(self) -> &'static str {
        match self {
            Self::Cell { black: true, .. } => SHORT_BLACK,
            Self::Cell { black: false, .. } => SHORT_WHITE,
            Self::Edge { line: true, .. } => SHORT_LINE,
            Self::Edge { line: false, .. } => SHORT_BAR,
        }
    }
}

pub(super) struct Branch {
    model: AnswerModel,
    status: Status,
    passes: i32,
    candidates: [OrderedSet; 2],
    g2_used: bool,
}

pub(super) fn propagate(a: &AnswerMethods<'_>, assumptions: &[Decision], limit: i32) -> Branch {
    let mut model = a.answer.clone_for_trial();
    for decision in assumptions {
        decision.assume(&mut model);
    }
    extend_branch(
        a.board,
        Branch {
            model,
            status: Status::Advanced,
            passes: 0,
            candidates: Default::default(),
            g2_used: false,
        },
        limit,
    )
}

pub(super) fn two_black_contradiction(a: &AnswerMethods<'_>, x: Position, y: Position) -> bool {
    propagate(
        a,
        &[
            Decision::Cell { p: x, black: true },
            Decision::Cell { p: y, black: true },
        ],
        3,
    )
    .status
        == Status::Broken
}

// A continuation starts at precisely the previous pass boundary. Preserve
// the registered two-choice pairs as well as the answer state so that
// resuming an F1 branch gives the same deduction order as a fresh F2 run.
fn extend_branch(board: &Board, branch: Branch, limit: i32) -> Branch {
    let Branch {
        mut model,
        mut status,
        mut passes,
        candidates: [horizontal, vertical],
        mut g2_used,
    } = branch;
    let mut methods = AnswerMethods::new(board, &mut model, None);
    methods.black_candidates_horizontal = horizontal;
    methods.black_candidates_vertical = vertical;
    while passes < limit {
        if methods.answer.has_loop {
            break;
        }
        status = deduce_pure(&mut methods, false, &mut g2_used, None).0;
        passes += 1;
        if status != Status::Advanced {
            break;
        }
    }
    if status != Status::Broken && methods.answer.has_loop {
        status = if finish_loop(&mut methods) == Status::Broken {
            Status::Broken
        } else {
            Status::Stopped
        };
    }
    let candidates = [
        methods.black_candidates_horizontal,
        methods.black_candidates_vertical,
    ];
    Branch {
        model,
        status,
        passes: passes.max(1),
        candidates,
        g2_used,
    }
}

fn model_white(model: &AnswerModel, p: Position) -> bool {
    let id = to_id(p);
    model.white_cells.contains(id) || model.inner_line.contains(id) || model.edge.contains_key(id)
}

fn model_bar(model: &AnswerModel, p: Position, q: Position) -> bool {
    model.get_line_state(p, q) != Some(LINE_LINE)
        && (model.get_line_state(p, q) == Some(LINE_BAR)
            || [p, q].iter().any(|&v| {
                model.black_cells.contains(to_id(v)) || model.inner_line.contains(to_id(v))
            }))
}

// Read all branch states before mutating the original, so every committed
// conclusion was obtained in every surviving alternative of the same state.
pub(super) fn common_decisions(a: &AnswerMethods<'_>, models: &[&AnswerModel]) -> Vec<Decision> {
    let mut result = Vec::new();
    for p in positions(a.board) {
        if undecided(a, p) {
            if models.iter().all(|m| m.black_cells.contains(to_id(p))) {
                result.push(Decision::Cell { p, black: true });
            } else if models.iter().all(|m| model_white(m, p)) {
                result.push(Decision::Cell { p, black: false });
            }
        }
        for d in [Position { x: 1, y: 0 }, Position { x: 0, y: 1 }] {
            let q = add(p, d);
            if !open(a, p, q) || a.is_line_connection(p, q) {
                continue;
            }
            if models.iter().all(|m| m.is_line_connection(p, q)) {
                result.push(Decision::Edge {
                    pair: [p, q],
                    line: true,
                });
            } else if models.iter().all(|m| model_bar(m, p, q)) {
                result.push(Decision::Edge {
                    pair: [p, q],
                    line: false,
                });
            }
        }
    }
    result
}

pub(super) fn commit(
    a: &mut AnswerMethods<'_>,
    decisions: &[Decision],
    reason: &'static str,
) -> usize {
    let mut changed = 0;
    for &decision in decisions {
        match decision {
            Decision::Cell { p, black } if undecided(a, p) => {
                if black {
                    a.add_black_cell(p, reason);
                } else {
                    a.add_white_cell(p, reason);
                }
                changed += 1;
            }
            Decision::Edge { pair: [p, q], line }
                if open(a, p, q) && !a.is_line_connection(p, q) =>
            {
                set_edge(a, [p, q], line, reason);
                changed += 1;
            }
            _ => {}
        }
    }
    changed
}

pub(super) fn two_choices(a: &mut AnswerMethods<'_>) -> Status {
    let mut pairs = Vec::new();
    for (candidates, delta) in [
        (&a.black_candidates_horizontal, Position { x: 1, y: 0 }),
        (&a.black_candidates_vertical, Position { x: 0, y: 1 }),
    ] {
        for id in candidates.iter() {
            let p = Position {
                x: (id & 0xffff) as i32,
                y: (id >> 16) as i32,
            };
            let q = add(p, delta);
            if undecided(a, p) && undecided(a, q) {
                pairs.push((p, q));
            }
        }
    }
    for (p, q) in pairs {
        let first = [
            Decision::Cell { p, black: true },
            Decision::Cell { p: q, black: false },
        ];
        let second = [
            Decision::Cell { p, black: false },
            Decision::Cell { p: q, black: true },
        ];
        let left = propagate(a, &first, 4);
        let right = propagate(a, &second, 4);
        let changed = match (
            left.status == Status::Broken,
            right.status == Status::Broken,
        ) {
            (true, true) => return Status::Broken,
            (true, false) => commit(a, &second, TWO_CHOICE_CONTRADICTION),
            (false, true) => commit(a, &first, TWO_CHOICE_CONTRADICTION),
            (false, false) => {
                let common = common_decisions(a, &[&left.model, &right.model]);
                commit(a, &common, BOTH_CHOICES)
            }
        };
        if changed != 0 {
            return Status::Advanced;
        }
    }
    Status::Stopped
}

fn split_cases(
    a: &mut AnswerMethods<'_>,
    alternatives: impl IntoIterator<Item = Vec<Decision>>,
    reason_one: &'static str,
    reason_common: &'static str,
) -> Status {
    let mut surviving = Vec::new();
    for assumptions in alternatives {
        let branch = propagate(a, &assumptions, 4);
        if branch.status != Status::Broken {
            surviving.push(branch.model);
        }
    }
    if surviving.is_empty() {
        return Status::Broken;
    }
    let reason = if surviving.len() == 1 {
        reason_one
    } else {
        reason_common
    };
    let models: Vec<_> = surviving.iter().collect();
    let common = common_decisions(a, &models);
    if commit(a, &common, reason) != 0 {
        Status::Advanced
    } else {
        Status::Stopped
    }
}

fn black_placement_cases(
    a: &mut AnswerMethods<'_>,
    placements: Vec<(Vec<Position>, Vec<Vec<usize>>)>,
) -> Status {
    for (cells, choices) in placements {
        let alternatives = choices.into_iter().map(|choice| {
            cells
                .iter()
                .enumerate()
                .map(|(i, &p)| Decision::Cell {
                    p,
                    black: choice.contains(&i),
                })
                .collect()
        });
        let status = split_cases(a, alternatives, ARROW_CASE_ONE, ARROW_CASE_COMMON);
        if status != Status::Stopped {
            return status;
        }
    }
    Status::Stopped
}

pub(super) fn arrow_choices(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    black_placement_cases(a, case_placements(a, cache))
}

pub(super) fn arrow_pair_choices(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    black_placement_cases(a, case_pair_placements(a, cache))
}

fn path_choices_at(
    a: &mut AnswerMethods<'_>,
    graph: &Graph,
    parity: &Parity,
    p: Position,
) -> Status {
    if !graph.playable[graph.index(p)] {
        return Status::Stopped;
    }
    let edges = &graph.adj[graph.index(p)];
    let unknown: Vec<_> = edges
        .iter()
        .filter_map(|&(_, e)| (!graph.edges[e].line).then_some(graph.endpoints(e)))
        .collect();
    if unknown.is_empty() {
        return Status::Stopped;
    }
    let fixed = edges.len() - unknown.len();
    let cell_unknown = undecided(a, p);
    let mut alternatives = Vec::new();
    for mask in 0..(1usize << unknown.len()) {
        let degree = fixed + mask.count_ones() as usize;
        if degree != 2 && !(degree == 0 && cell_unknown) {
            continue;
        }
        let mut assumptions = Vec::new();
        if cell_unknown {
            assumptions.push(Decision::Cell {
                p,
                black: degree == 0,
            });
        }
        assumptions.extend(unknown.iter().enumerate().map(|(i, &pair)| Decision::Edge {
            pair,
            line: mask & (1 << i) != 0,
        }));
        if parity.allows(graph, &assumptions) {
            alternatives.push(assumptions);
        }
    }
    if alternatives.is_empty() {
        return Status::Broken;
    }
    if alternatives.len() > 3 {
        return Status::Stopped;
    }
    split_cases(a, alternatives, PATH_CASE_ONE, PATH_CASE_COMMON)
}

pub(super) fn path_choices(a: &mut AnswerMethods<'_>, graph: &Graph, parity: &Parity) -> Status {
    for p in positions(a.board) {
        let status = path_choices_at(a, graph, parity, p);
        if status != Status::Stopped {
            return status;
        }
    }
    Status::Stopped
}

fn candidates(a: &AnswerMethods<'_>) -> Vec<Decision> {
    // Constrained endpoints tend to give shorter contradictions. Ordering
    // changes only which otherwise valid deduction is found first.
    let index = |p: Position| (p.y * a.board.cols + p.x) as usize;
    let scores: Vec<_> = positions(a.board)
        .map(|p| {
            around(p).iter().filter(|(q, _)| open(a, p, *q)).count() + usize::from(!white(a, p))
        })
        .collect();
    let mut result = Vec::new();
    for p in positions(a.board) {
        if undecided(a, p) {
            result.push((
                (scores[index(p)], 1, scores[index(p)]),
                Decision::Cell { p, black: true },
            ));
        }
        for d in [Position { x: 1, y: 0 }, Position { x: 0, y: 1 }] {
            let q = add(p, d);
            if open(a, p, q) && !a.is_line_connection(p, q) {
                let (x, y) = (scores[index(p)], scores[index(q)]);
                result.push((
                    (x.min(y), 0, x.max(y)),
                    Decision::Edge {
                        pair: [p, q],
                        line: true,
                    },
                ));
            }
        }
    }
    result.sort_by_key(|(score, _)| *score);
    result.into_iter().map(|(_, decision)| decision).collect()
}

fn apply_short(
    a: &mut AnswerMethods<'_>,
    stats: &mut TrialStats,
    decision: Decision,
    passes: i32,
) -> bool {
    let count = commit(a, &[decision.opposite()], decision.short_reason()) as i32;
    stats.short_deductions += count;
    stats.trial_deductions += count;
    stats.max_trial_count = stats.max_trial_count.max(passes);
    count != 0
}

// A compact snapshot of colors from the already-run short assumption.
// We only compare these snapshots when F1 has entirely stalled. A branch
// that stopped cannot gain more conclusions from more passes.
struct Summary {
    status: Status,
    passes: i32,
    colors: Vec<u8>,
    continuation: Option<Branch>,
}

impl Summary {
    #[cfg(test)]
    fn new(a: &AnswerMethods<'_>, branch: Branch) -> Self {
        Self::with_continuation(a, branch, false)
    }

    fn with_continuation(a: &AnswerMethods<'_>, branch: Branch, keep: bool) -> Self {
        let mut colors = vec![0; a.board.cell.len()];
        if branch.status != Status::Broken {
            let index = |id: i64| ((id >> 16) * i64::from(a.board.cols) + (id & 0xffff)) as usize;
            for id in branch.model.black_cells.iter() {
                colors[index(id)] = 1;
            }
            for id in branch
                .model
                .white_cells
                .iter()
                .chain(branch.model.inner_line.iter())
                .chain(branch.model.edge.iter().map(|(id, _)| id))
            {
                colors[index(id)] = 2;
            }
        }
        Self {
            status: branch.status,
            passes: branch.passes,
            colors,
            continuation: (keep && branch.status == Status::Advanced).then_some(branch),
        }
    }

    fn resume(self, a: &AnswerMethods<'_>, decision: Decision, limit: i32, keep: bool) -> Self {
        if self.status != Status::Advanced {
            return self;
        }
        let branch = if let Some(branch) = self.continuation {
            extend_branch(a.board, branch, limit)
        } else {
            propagate(a, &[decision], limit)
        };
        Self::with_continuation(a, branch, keep)
    }
}

pub(super) struct ShallowPair {
    decision: Decision,
    left: Summary,
    right: Summary,
}

pub(super) fn short_trial(
    a: &mut AnswerMethods<'_>,
    stats: &mut TrialStats,
    mut snapshots: Option<&mut Vec<ShallowPair>>,
) -> Status {
    let mut forced = Vec::new();
    let mut cached_cells = 0;
    for decision in candidates(a) {
        let left = propagate(a, &[decision], 2);
        if left.status == Status::Broken {
            forced.push((decision, left.passes));
            continue;
        }
        let right = propagate(a, &[decision.opposite()], 2);
        if right.status == Status::Broken {
            forced.push((decision.opposite(), right.passes));
            continue;
        }
        if forced.is_empty() {
            if let Some(snapshots) = snapshots.as_deref_mut() {
                // Bound retention of full states. The compact color results
                // are kept for every branch regardless of this CPU/memory tradeoff.
                let mut keep = |branch: &Branch| {
                    let n = a.board.cell.len();
                    let allowed = branch.status == Status::Advanced && cached_cells + n <= 300_000;
                    if allowed {
                        cached_cells += n;
                    }
                    allowed
                };
                let keep_left = keep(&left);
                let keep_right = keep(&right);
                snapshots.push(ShallowPair {
                    decision,
                    left: Summary::with_continuation(a, left, keep_left),
                    right: Summary::with_continuation(a, right, keep_right),
                });
            }
        }
    }
    // All contradictions were obtained from the same state. Commit them
    // together as one invocation of F1, then restart with the basic rules.
    let mut advanced = false;
    for (decision, passes) in forced {
        advanced |= apply_short(a, stats, decision, passes);
    }
    if advanced {
        Status::Advanced
    } else {
        Status::Stopped
    }
}

struct DeepDeduction {
    passes: i32,
    moves: Vec<(Decision, &'static str)>,
}

fn common_colors(unknown: &[(usize, Position)], left: &Summary, right: &Summary) -> Vec<Decision> {
    unknown
        .iter()
        .filter_map(|&(i, p)| {
            let color = left.colors[i];
            (color != 0 && color == right.colors[i]).then_some(Decision::Cell {
                p,
                black: color == 1,
            })
        })
        .collect()
}

fn contradiction(decision: Decision, passes: i32) -> DeepDeduction {
    let reason = match decision {
        Decision::Cell { .. } => TRIAL_CONTRADICTION,
        Decision::Edge { .. } => TRIAL_LINE_CONTRADICTION,
    };
    DeepDeduction {
        passes,
        moves: vec![(decision.opposite(), reason)],
    }
}

fn common_deduction(
    unknown: &[(usize, Position)],
    left: &Summary,
    right: &Summary,
) -> DeepDeduction {
    DeepDeduction {
        passes: left.passes.max(right.passes),
        moves: common_colors(unknown, left, right)
            .into_iter()
            .map(|d| (d, TRIAL_ANY_CASE))
            .collect(),
    }
}

fn consider(best: &mut Option<DeepDeduction>, candidate: DeepDeduction) {
    if candidate.moves.is_empty() {
        return;
    }
    match best {
        Some(previous) if previous.passes == candidate.passes => {
            previous.moves.extend(candidate.moves);
        }
        Some(previous) if previous.passes < candidate.passes => {}
        _ => *best = Some(candidate),
    }
}

// Count each shallow-pair inspection and each active branch continuation
// as one unit. The budget is independent of clocks and CPU speed.
fn spend_deep_work(stats: &mut TrialStats, budget: u64) -> bool {
    if budget != 0 && stats.human_deep_work >= budget {
        return false;
    }
    stats.human_deep_work = stats.human_deep_work.saturating_add(1);
    true
}

pub(super) fn deep_trial(
    a: &mut AnswerMethods<'_>,
    stats: &mut TrialStats,
    snapshots: Vec<ShallowPair>,
    budget: u64,
) -> Status {
    let unknown: Vec<_> = positions(a.board)
        .enumerate()
        .filter(|(_, p)| undecided(a, *p))
        .collect();
    let mut best = None;
    // F1 has checked every branch for contradictions within two passes.
    // A common color found within those passes is therefore already a
    // minimum-depth F2 result; no deeper propagation can improve on it.
    for pair in &snapshots {
        if !spend_deep_work(stats, budget) {
            return Status::Stopped;
        }
        consider(
            &mut best,
            common_deduction(&unknown, &pair.left, &pair.right),
        );
    }
    if best.is_none() {
        // Deepen the entire set together. A long propagation of the first
        // hypothesis cannot delay finding a contradiction only three or
        // four passes away in another hypothesis. Retain the exact states
        // of still-active branches within the same memory budget.
        let mut pending = snapshots;
        for depth in [3, 4, 5, 6, 8, 12, 16, 24, 32, 48, 64, 100] {
            let mut next = Vec::new();
            let mut cached_cells = 0;
            for pair in pending {
                if pair.left.status == Status::Stopped && pair.right.status == Status::Stopped {
                    continue;
                }
                let limit = best
                    .as_ref()
                    .map_or(depth, |b: &DeepDeduction| b.passes.min(depth));
                let n = a.board.cell.len();
                if pair.left.status == Status::Advanced && !spend_deep_work(stats, budget) {
                    return Status::Stopped;
                }
                let left = pair
                    .left
                    .resume(a, pair.decision, limit, cached_cells + n <= 300_000);
                if left.continuation.is_some() {
                    cached_cells += n;
                }
                if left.status == Status::Broken {
                    consider(&mut best, contradiction(pair.decision, left.passes));
                    continue;
                }
                if pair.right.status == Status::Advanced && !spend_deep_work(stats, budget) {
                    return Status::Stopped;
                }
                let right = pair.right.resume(
                    a,
                    pair.decision.opposite(),
                    limit,
                    cached_cells + n <= 300_000,
                );
                if right.continuation.is_some() {
                    cached_cells += n;
                }
                if right.status == Status::Broken {
                    consider(
                        &mut best,
                        contradiction(pair.decision.opposite(), right.passes),
                    );
                    continue;
                }
                consider(&mut best, common_deduction(&unknown, &left, &right));
                if best.is_none()
                    && (left.status == Status::Advanced || right.status == Status::Advanced)
                {
                    next.push(ShallowPair {
                        decision: pair.decision,
                        left,
                        right,
                    });
                }
            }
            if best.is_some() || next.is_empty() {
                break;
            }
            pending = next;
        }
    }
    let Some(best) = best else {
        return Status::Stopped;
    };
    let mut count = 0;
    for (decision, reason) in best.moves {
        let changed = commit(a, &[decision], reason) as i32;
        if changed != 0 && stats.human_first_deep_reason.is_empty() {
            stats.human_first_deep_reason = reason;
            stats.human_first_deep_passes = best.passes;
        }
        count += changed;
    }
    stats.deep_deductions += count;
    stats.trial_deductions += count;
    stats.max_trial_count = stats.max_trial_count.max(best.passes);
    if count == 0 {
        Status::Stopped
    } else {
        Status::Advanced
    }
}

#[cfg(test)]
#[path = "../../../tests/human/cases.rs"]
mod tests;
