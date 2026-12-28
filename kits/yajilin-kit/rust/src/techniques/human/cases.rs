//! Bounded hypothetical branches. Only the assumption-free cascade can run
//! inside a branch; no engine, nested case split, or recursive lookahead.
use super::{
    arrows::{case_pair_placements, case_placements, open, PairCache},
    deduce_pure, deduce_to, finish_loop,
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

thread_local! {
    // How much of the cascade an assumption is read with: 0 the plain rules, 1 with pairs
    // of arrows and bottlenecks every pass, 2 up to forbidden shapes, 3 with case splits.
    static STRENGTH: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    // Whether the last resorts are running: their work is counted and bounded.
    static RESORTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // Assumptions inside an assumption are always read with the plain rules.
    static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

thread_local! {
    // Work the last resorts have done and may do: one unit for each assumption read
    // with more than the plain rules. Zero for the limit means no limit.
    static RESORT: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

// What the work of the last resorts is counted in, for a board of a hundred cells or
// more: one pass of the strong cascade in an assumption, one pass of the plain one (in
// the wide case splits, and in a case split or a trial of two shaded cells inside an
// assumption), and one trial of two shaded cells with the basic rules. On a 10x10 board
// a unit is some tens of microseconds.
pub(super) const PASS_COST: u64 = 10;
const PLAIN_PASS_COST: u64 = 4;
pub(super) const BASIC_TRIAL_COST: u64 = 2;

thread_local! {
    static SEED: std::cell::RefCell<Option<PairCache>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn set_seed(seed: Option<PairCache>) {
    SEED.set(seed);
}

pub(super) fn set_resort_work(used: u64, limit: u64) {
    RESORT.set((used, limit));
}

pub(super) fn resort_work() -> u64 {
    RESORT.get().0
}

/// Count work done inside an assumption of the last resorts: `cost` on a board of a
/// hundred cells or more, less on a smaller one. A pass is slower on a large board, and
/// so is everything else the solver does there: the limit is a number of passes, so that
/// the last resorts keep their share of a solve whatever its size.
pub(super) fn spend_resort_work(a: &AnswerMethods<'_>, cost: u64) {
    let (used, limit) = RESORT.get();
    let cells = (a.board.cell.len() as u64).min(100);
    RESORT.set((used + (cost * cells / 100).max(1), limit));
}

fn resort_exhausted() -> bool {
    let (used, limit) = RESORT.get();
    RESORTING.get() && limit != 0 && used >= limit
}

/// Run a round of the last resorts, its assumptions read with `strength`.
pub(super) fn with_strength<T>(strength: u8, f: impl FnOnce() -> T) -> T {
    let before = STRENGTH.replace(strength);
    RESORTING.set(true);
    let result = f();
    RESORTING.set(false);
    STRENGTH.set(before);
    result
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
    let depth = DEPTH.get();
    let strength = if depth == 0 { STRENGTH.get() } else { 0 };

    DEPTH.set(depth + 1);
    let mut cache = if strength >= 2 {
        SEED.with_borrow(|seed| seed.clone()).unwrap_or_default()
    } else {
        PairCache::default()
    };
    let mut scratch = TrialStats::default();
    while passes < limit {
        if methods.answer.has_loop {
            break;
        }
        // In the last resorts every pass counts, also those of an assumption made
        // inside another.
        if RESORTING.get() {
            let cost = if strength != 0 {
                PASS_COST
            } else {
                PLAIN_PASS_COST
            };
            spend_resort_work(&methods, cost);
        }
        status = match strength {
            0 => deduce_pure(&mut methods, false, &mut g2_used, None).0,
            2 => deduce_to(&mut methods, &mut cache, &mut scratch, 6).0,
            _ => deduce_to(&mut methods, &mut cache, &mut scratch, 7).0,
        };
        passes += 1;
        if status != Status::Advanced {
            break;
        }
    }
    DEPTH.set(depth);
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
    passes: i32,
) -> Status {
    let mut surviving = Vec::new();
    for assumptions in alternatives {
        if resort_exhausted() {
            return Status::Stopped;
        }
        let branch = propagate(a, &assumptions, passes);
        if branch.status != Status::Broken {
            surviving.push(branch.model);
            // Once the alternatives so far share nothing, the rest cannot add to it.
            if surviving.len() >= 2 {
                let models: Vec<_> = surviving.iter().collect();
                if common_decisions(a, &models).is_empty() {
                    return Status::Stopped;
                }
            }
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
    passes: i32,
    rounds: bool,
) -> Status {
    for (cells, choices) in placements {
        let key = (
            cells.first().map_or(-1, |&p| to_id(p)),
            cells.last().map_or(-1, |&p| to_id(p)),
            cells.len(),
        );
        if rounds && !waiting(ITEM_ARROW, key) {
            continue;
        }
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
        let status = split_cases(a, alternatives, ARROW_CASE_ONE, ARROW_CASE_COMMON, passes);
        if status != Status::Stopped {
            return status;
        }
        if rounds {
            gave_nothing(ITEM_ARROW, key, &cells);
        }
    }
    Status::Stopped
}

// The everyday case split: few enough alternatives to hold in the head, read a few
// steps ahead.
const CASES: usize = 6;
const PATH_CASES: usize = 3;
const CASE_PASSES: i32 = 4;
// The last resort: every placement of one arrow, or every way through one cell, each
// read well ahead.
const WIDE_CASES: usize = 24;
const WIDE_PATH_CASES: usize = 7;
const WIDE_CASE_PASSES: i32 = 16;

pub(super) fn arrow_choices(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    black_placement_cases(a, case_placements(a, cache, CASES), CASE_PASSES, false)
}

pub(super) fn wide_arrow_choices(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    black_placement_cases(
        a,
        case_placements(a, cache, WIDE_CASES),
        WIDE_CASE_PASSES,
        true,
    )
}

pub(super) fn arrow_pair_choices(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    black_placement_cases(a, case_pair_placements(a, cache), CASE_PASSES, false)
}

fn path_choices_at(
    a: &mut AnswerMethods<'_>,
    graph: &Graph,
    parity: &Parity,
    p: Position,
    most: usize,
    passes: i32,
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
    if alternatives.len() > most {
        return Status::Stopped;
    }
    split_cases(a, alternatives, PATH_CASE_ONE, PATH_CASE_COMMON, passes)
}

fn path_choices_with(
    a: &mut AnswerMethods<'_>,
    graph: &Graph,
    parity: &Parity,
    most: usize,
    passes: i32,
    rounds: bool,
) -> Status {
    for p in positions(a.board) {
        let key = (to_id(p), -1, 0);
        if rounds && !waiting(ITEM_PATH, key) {
            continue;
        }
        let status = path_choices_at(a, graph, parity, p, most, passes);
        if status != Status::Stopped {
            return status;
        }
        if rounds {
            gave_nothing(ITEM_PATH, key, &[p]);
        }
    }
    Status::Stopped
}

pub(super) fn path_choices(a: &mut AnswerMethods<'_>, graph: &Graph, parity: &Parity) -> Status {
    path_choices_with(a, graph, parity, PATH_CASES, CASE_PASSES, false)
}

pub(super) fn wide_path_choices(
    a: &mut AnswerMethods<'_>,
    graph: &Graph,
    parity: &Parity,
) -> Status {
    path_choices_with(a, graph, parity, WIDE_PATH_CASES, WIDE_CASE_PASSES, true)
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

// The deep assumption again, read with the strength `with_strength` has set. Shorter
// readings are tried on every candidate before longer ones.
// The last resorts above the plain one are long, and each deduction they find sends the
// solver back to them. Starting over from the head of every list each time would read
// the same assumptions again and again. So they are read in three rounds: first what
// lies near the cells that have changed since it was last read, then what has not had
// its turn yet, and only then the rest. The solver is stuck only when every item has
// given nothing on the board as it stands.
type Item = (u8, u8, i64, i64, usize);
const ITEM_ARROW: u8 = 0;
const ITEM_PATH: u8 = 1;
const ITEM_SHORT: u8 = 2;
const ITEM_LONG: u8 = 3;

// How near a change has to be for an item to be read again at once.
const NEAR: i32 = 3;

#[derive(Default)]
struct Rounds {
    // Read, with nothing found, since its turn last came round: when, and where it lies.
    tried: crate::ordered::IdMap<Item, (u32, [i32; 4])>,
    // Of those, the ones near a later change.
    near: crate::ordered::IdSet<Item>,
    // The assumptions whose short reading ran its full length.
    reached: crate::ordered::IdSet<Item>,
    // The board as the last call saw it, and the call at which each cell last changed.
    seen: Vec<u8>,
    changed: Vec<u32>,
    call: u32,
    round: usize,
}

thread_local! {
    static ROUNDS: std::cell::RefCell<Rounds> = std::cell::RefCell::new(Rounds::default());
}

pub(super) fn reset_rounds() {
    ROUNDS.with_borrow_mut(|rounds| *rounds = Rounds::default());
}

/// Note what has changed on the board since the last call of the last resorts.
pub(super) fn begin_resort(a: &AnswerMethods<'_>) {
    let now = super::arrows::appearance(a);
    ROUNDS.with_borrow_mut(|rounds| {
        rounds.call += 1;
        if rounds.seen.len() != now.len() {
            rounds.changed = vec![0; now.len()];
        } else {
            for (i, (old, new)) in rounds.seen.iter().zip(&now).enumerate() {
                if old != new {
                    rounds.changed[i] = rounds.call;
                }
            }
        }
        rounds.seen = now;
    });
}

/// Round 0 reads the items near a change, round 1 those whose turn has not come yet,
/// round 2 the rest, so that everything has then been read on this board.
pub(super) fn begin_round(a: &AnswerMethods<'_>, round: usize) {
    let strength = STRENGTH.get();
    let (cols, rows) = (a.board.cols, a.board.rows);
    let near = NEAR;
    ROUNDS.with_borrow_mut(|rounds| {
        rounds.round = round;
        let Rounds {
            tried,
            near: hot,
            changed,
            call,
            ..
        } = rounds;
        match round {
            0 => {
                hot.clear();
                for (item, &(stamp, [x0, y0, x1, y1])) in tried.iter() {
                    if item.0 != strength {
                        continue;
                    }
                    let touched = ((y0 - near).max(0)..=(y1 + near).min(rows - 1)).any(|y| {
                        ((x0 - near).max(0)..=(x1 + near).min(cols - 1))
                            .any(|x| changed[(y * cols + x) as usize] > stamp)
                    });
                    if touched {
                        hot.insert(*item);
                    }
                }
            }
            1 => {}
            _ => tried.retain(|item, (stamp, _)| item.0 != strength || *stamp == *call),
        }
    });
}

// The strength whose items go round: none outside the last resorts, none inside an
// assumption.
fn round_strength() -> Option<u8> {
    (RESORTING.get() && DEPTH.get() == 0).then(|| STRENGTH.get())
}

fn waiting(kind: u8, key: (i64, i64, usize)) -> bool {
    let Some(strength) = round_strength() else {
        return true;
    };
    let item = (strength, kind, key.0, key.1, key.2);
    ROUNDS.with_borrow(|rounds| match (rounds.round, rounds.tried.get(&item)) {
        // Read in this call already.
        (_, Some(&(stamp, _))) if stamp == rounds.call => false,
        (0, Some(_)) => rounds.near.contains(&item),
        (0, None) => false,
        (_, tried) => tried.is_none(),
    })
}

fn gave_nothing(kind: u8, key: (i64, i64, usize), cells: &[Position]) {
    if let Some(strength) = round_strength() {
        let item = (strength, kind, key.0, key.1, key.2);
        let area = [
            cells.iter().map(|p| p.x).min().unwrap_or(0),
            cells.iter().map(|p| p.y).min().unwrap_or(0),
            cells.iter().map(|p| p.x).max().unwrap_or(0),
            cells.iter().map(|p| p.y).max().unwrap_or(0),
        ];
        ROUNDS.with_borrow_mut(|rounds| {
            let call = rounds.call;
            rounds.tried.insert(item, (call, area));
        });
    }
}

impl Decision {
    fn key(self) -> (i64, i64, usize) {
        match self {
            Self::Cell { p, .. } => (to_id(p), -1, 0),
            Self::Edge { pair, .. } => (to_id(pair[0]), to_id(pair[1]), 0),
        }
    }
}

pub(super) fn strong_trial(a: &mut AnswerMethods<'_>, stats: &mut TrialStats) -> Status {
    let list = candidates(a);
    let strength = STRENGTH.get();
    for (kind, depth) in [(ITEM_SHORT, 8), (ITEM_LONG, 100)] {
        for &decision in &list {
            let key = decision.key();
            let short = (strength, ITEM_SHORT, key.0, key.1, key.2);
            // Only an assumption that ran the full short length can give more.
            if kind == ITEM_LONG && !ROUNDS.with_borrow(|rounds| rounds.reached.contains(&short)) {
                continue;
            }
            if !waiting(kind, key) {
                continue;
            }
            let mut branches = Vec::new();
            for side in [decision, decision.opposite()] {
                if resort_exhausted() {
                    return Status::Stopped;
                }
                branches.push(propagate(a, &[side], depth));
            }
            let moves: Vec<(Decision, &'static str)> =
                match (branches[0].status, branches[1].status) {
                    (Status::Broken, Status::Broken) => return Status::Broken,
                    (Status::Broken, _) => contradiction(decision, depth).moves,
                    (_, Status::Broken) => contradiction(decision.opposite(), depth).moves,
                    _ => common_decisions(a, &[&branches[0].model, &branches[1].model])
                        .into_iter()
                        .map(|d| (d, TRIAL_ANY_CASE))
                        .collect(),
                };
            let mut count = 0;
            for (decision, reason) in moves {
                count += commit(a, &[decision], reason) as i32;
            }
            if count != 0 {
                stats.deep_deductions += count;
                stats.trial_deductions += count;
                stats.max_trial_count = stats.max_trial_count.max(depth);
                return Status::Advanced;
            }
            let cells = match decision {
                Decision::Cell { p, .. } => vec![p],
                Decision::Edge { pair, .. } => pair.to_vec(),
            };
            gave_nothing(kind, key, &cells);
            if kind == ITEM_SHORT {
                let full = branches.iter().any(|b| b.status == Status::Advanced);
                ROUNDS.with_borrow_mut(|rounds| {
                    if full {
                        rounds.reached.insert(short);
                    } else {
                        rounds.reached.remove(&short);
                    }
                });
            }
        }
    }
    Status::Stopped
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
