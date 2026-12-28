//! Black placements along arrows, with mutually exclusive pairs.
use super::{basic, finish_loop, playable, positions, undecided, white};
use crate::answer_methods::AnswerMethods;
use crate::answer_model::LINE_BAR;
use crate::board::to_id;
use crate::ordered::{IdMap, IdSet};
use crate::position::{add, around, Position, DIRS};
use crate::reasons::{
    ARROW_COUNT, EDGE_TECHNIQUE, FORBIDDEN_PATTERN, NN_TECHNIQUE, PARITY_LIMIT, SPLIT_FILL,
    WALL_TECHNIQUE,
};
use crate::status::Status;
use std::{cell::RefCell, rc::Rc};

const LIMIT: usize = 20_000;

fn distance(a: Position, b: Position) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

pub(super) fn open(a: &AnswerMethods<'_>, p: Position, q: Position) -> bool {
    playable(a, p)
        && playable(a, q)
        && (a.is_line_connection(p, q)
            || (!a.has_line(p) && !a.has_line(q) && a.get_line_state(p, q) != Some(LINE_BAR)))
}

// The cheap exclusions depend only on local open edges. Snapshot them
// densely once for an unchanged state, including saturated white cells.
pub(super) struct Exclusions {
    cols: i32,
    rows: i32,
    pub(super) active: Vec<bool>,
    mask: Vec<u8>,
    line: Vec<u8>,
}

pub(super) fn direction_bit(p: Position, q: Position) -> u8 {
    match (q.x - p.x, q.y - p.y) {
        (0, -1) => 1,
        (0, 1) => 2,
        (-1, 0) => 4,
        (1, 0) => 8,
        _ => 0,
    }
}

impl Exclusions {
    pub(super) fn new(a: &AnswerMethods<'_>) -> Self {
        let n = a.board.cell.len();
        let pos = |id: i64| Position {
            x: (id & 0xffff) as i32,
            y: (id >> 16) as i32,
        };
        let index = |p: Position| (p.y * a.board.cols + p.x) as usize;
        let mut active: Vec<_> = a.board.cell.iter().map(|c| c.qnum == -1).collect();
        for id in a.answer.black_cells.iter() {
            let p = pos(id);
            if a.board.in_board(p) {
                active[index(p)] = false;
            }
        }
        let mut inner = vec![false; n];
        for id in a.answer.inner_line.iter() {
            let p = pos(id);
            if a.board.in_board(p) {
                inner[index(p)] = true;
            }
        }
        let mut result = Self {
            cols: a.board.cols,
            rows: a.board.rows,
            active,
            mask: vec![0; n],
            line: vec![0; n],
        };
        // Unwritten edges are open unless an endpoint is blocked or
        // saturated. Read the explicit edge maps only once.
        for p in positions(a.board) {
            let i = index(p);
            if !result.active[i] || inner[i] {
                continue;
            }
            for d in [Position { x: 1, y: 0 }, Position { x: 0, y: 1 }] {
                let q = add(p, d);
                if result.playable(q) && !inner[index(q)] {
                    result.mask[i] |= direction_bit(p, q);
                    result.mask[index(q)] |= direction_bit(q, p);
                }
            }
        }
        for (map, d) in [
            (&a.answer.horizontal, Position { x: 1, y: 0 }),
            (&a.answer.vertical, Position { x: 0, y: 1 }),
        ] {
            for (id, state) in map.iter() {
                let p = pos(id);
                let q = add(p, d);
                if !result.playable(p) || !result.playable(q) {
                    continue;
                }
                let (i, j) = (index(p), index(q));
                let (left, right) = (direction_bit(p, q), direction_bit(q, p));
                if *state == crate::answer_model::LINE_LINE {
                    result.mask[i] |= left;
                    result.mask[j] |= right;
                    result.line[i] |= left;
                    result.line[j] |= right;
                } else if *state == LINE_BAR {
                    result.mask[i] &= !left;
                    result.mask[j] &= !right;
                }
            }
        }
        result
    }

    pub(super) fn line_between(&self, p: Position, q: Position) -> bool {
        self.line[self.index(p)] & direction_bit(p, q) != 0
    }

    fn in_board(&self, p: Position) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.cols && p.y < self.rows
    }

    fn index(&self, p: Position) -> usize {
        (p.y * self.cols + p.x) as usize
    }

    fn playable(&self, p: Position) -> bool {
        self.in_board(p) && self.active[self.index(p)]
    }

    pub(super) fn exits(&self, p: Position) -> u8 {
        if self.playable(p) {
            self.mask[self.index(p)]
        } else {
            0
        }
    }

    fn exclusion(&self, x: Position, y: Position) -> Option<(u8, &'static str)> {
        if distance(x, y) == 1 {
            return Some((0, ARROW_COUNT));
        }
        if distance(x, y) != 2 {
            return None;
        }
        for (m, _) in around(x) {
            if distance(m, y) != 1 || !self.playable(m) {
                continue;
            }
            // Both blacks make M white but leave at most one exit.
            let remaining = self.exits(m) & !(direction_bit(m, x) | direction_bit(m, y));
            if remaining.count_ones() <= 1 {
                let reason = if around(m).iter().any(|(p, _)| !self.in_board(*p)) {
                    EDGE_TECHNIQUE
                } else {
                    FORBIDDEN_PATTERN
                };
                return Some((1, reason));
            }
        }
        if x.x == y.x || x.y == y.y {
            let m = Position {
                x: (x.x + y.x) / 2,
                y: (x.y + y.y) / 2,
            };
            if self.playable(m) {
                let side = Position {
                    x: i32::from(x.x == y.x),
                    y: i32::from(x.x != y.x),
                };
                for sign in [-1, 1] {
                    let d = Position {
                        x: side.x * sign,
                        y: side.y * sign,
                    };
                    let (xp, mp, yp) = (add(x, d), add(m, d), add(y, d));
                    let two_exits = |p, excluded| {
                        let exits = self.exits(p) & !direction_bit(p, excluded);
                        exits.count_ones() == 2 && exits & direction_bit(p, mp) != 0
                    };
                    // Both side cells must send lines to mp, leaving M
                    // without two exits after x, y and mp are excluded.
                    if two_exits(xp, x)
                        && two_exits(yp, y)
                        && (self.exits(m)
                            & !(direction_bit(m, x) | direction_bit(m, y) | direction_bit(m, mp)))
                        .count_ones()
                            <= 1
                    {
                        return Some((2, WALL_TECHNIQUE));
                    }
                }
            }
        }
        None
    }
}

#[derive(Debug)]
struct Arrow {
    origin: Position,
    direction: Position,
    cells: Vec<Position>,
    remaining: usize,
}

fn arrows(a: &AnswerMethods<'_>) -> Vec<Arrow> {
    let mut result = Vec::new();
    for p in positions(a.board) {
        let clue = a.board.at(p);
        if clue.qnum < 1 || clue.qdir <= 0 {
            continue;
        }
        let delta = DIRS[clue.qdir as usize];
        let mut q = add(p, delta);
        let mut remaining = clue.qnum;
        let mut cells = Vec::new();
        while a.board.in_board(q) {
            if a.has_black_cell(q) {
                remaining -= 1;
            } else if undecided(a, q) {
                cells.push(q);
            }
            q = add(q, delta);
        }
        if remaining > 0 {
            result.push(Arrow {
                origin: p,
                direction: delta,
                cells,
                remaining: remaining as usize,
            });
        }
    }
    result
}

type Placement = Vec<usize>;

// Construct only adjacency-compatible placements. The remaining candidates are
// kept in ray order, so conflicts with the last chosen cell suffice for A0.
fn enumerate(arrow: &Arrow) -> Option<Vec<Placement>> {
    let n = arrow.cells.len();
    let next: Vec<_> = (0..n)
        .map(|i| {
            i + 1 + usize::from(i + 1 < n && distance(arrow.cells[i], arrow.cells[i + 1]) == 1)
        })
        .collect();
    enumerate_next(&next, arrow.remaining)
}

fn enumerate_next(next: &[usize], r: usize) -> Option<Vec<Placement>> {
    let n = next.len();
    if r > n {
        return Some(Vec::new());
    }
    // Count adjacency-compatible suffixes first, with saturation at the
    // enumeration limit. This avoids exploring enormous branches that
    // cannot contain sufficiently many blacks or must be skipped.
    let mut ways = vec![vec![0usize; r + 1]; n + 1];
    ways[n][0] = 1;
    for i in (0..n).rev() {
        ways[i][0] = 1;
        for k in 1..=r {
            ways[i][k] = (ways[i + 1][k] + ways[next[i]][k - 1]).min(LIMIT + 1);
        }
    }
    if ways[0][r] > LIMIT {
        return None;
    }
    fn visit(
        next: &[usize],
        ways: &[Vec<usize>],
        remaining: usize,
        start: usize,
        chosen: &mut Placement,
        result: &mut Vec<Placement>,
    ) {
        if remaining == 0 {
            result.push(chosen.clone());
            return;
        }
        for i in start..next.len() {
            if ways[next[i]][remaining - 1] == 0 {
                break;
            }
            chosen.push(i);
            visit(next, ways, remaining - 1, next[i], chosen, result);
            chosen.pop();
        }
    }
    let mut result = Vec::with_capacity(ways[0][r]);
    visit(next, &ways, r, 0, &mut Vec::new(), &mut result);
    Some(result)
}

fn conclude(
    a: &mut AnswerMethods<'_>,
    cells: &[Position],
    placements: &[Placement],
    reason: &'static str,
) -> Status {
    let mut frequency = vec![0; cells.len()];
    for placement in placements {
        for &i in placement {
            frequency[i] += 1;
        }
    }
    conclude_counts(a, cells, &frequency, placements.len(), reason)
}

fn conclude_counts(
    a: &mut AnswerMethods<'_>,
    cells: &[Position],
    frequency: &[usize],
    total: usize,
    reason: &'static str,
) -> Status {
    if total == 0 {
        return Status::Broken;
    }
    let mut changed = false;
    for (&p, &count) in cells.iter().zip(frequency) {
        if count == total && !a.has_black_cell(p) {
            if white(a, p) {
                return Status::Broken;
            }
            changed |= a.add_black_cell(p, reason);
        } else if count == 0 && !white(a, p) {
            if a.has_black_cell(p) {
                return Status::Broken;
            }
            changed |= a.add_white_cell(p, reason);
        }
    }
    if changed {
        Status::Advanced
    } else {
        Status::Stopped
    }
}

pub(super) fn count(a: &mut AnswerMethods<'_>) -> Status {
    let cheap = Exclusions::new(a);
    for y in a.answer.black_positions() {
        for dy in -2..=2 {
            for dx in -2..=2 {
                let x = Position {
                    x: y.x + dx,
                    y: y.y + dy,
                };
                if undecided(a, x) {
                    if let Some((1 | 2, reason)) = cheap.exclusion(x, y) {
                        a.add_white_cell(x, reason);
                        return Status::Advanced;
                    }
                }
            }
        }
    }
    for arrow in arrows(a) {
        // If every cell already appears in both colors after all cheap
        // exclusions, the larger sets at every earlier A-count stage
        // cannot force a color either. The memoized final set saves
        // enumerating and classifying the same unproductive arrow.
        let Some(final_choices) = cheap_placements(&cheap, &arrow) else {
            continue;
        };
        if final_choices.all_flexible {
            continue;
        }
        let Some(mut placements) = enumerate(&arrow) else {
            continue;
        };
        let status = conclude(a, &arrow.cells, &placements, ARROW_COUNT);
        if status != Status::Stopped {
            return status;
        }
        let n = arrow.cells.len();
        let mut incompatible = vec![vec![None; n]; n];
        for (i, row) in incompatible.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate().skip(i + 1) {
                if let Some((1 | 2, why)) = cheap.exclusion(arrow.cells[i], arrow.cells[j]) {
                    *entry = Some(why);
                }
            }
        }
        for reason in [EDGE_TECHNIQUE, FORBIDDEN_PATTERN, WALL_TECHNIQUE] {
            let before = placements.len();
            placements.retain(|placement| {
                !placement.iter().enumerate().any(|(i, &x)| {
                    placement[i + 1..]
                        .iter()
                        .any(|&y| incompatible[x][y] == Some(reason))
                })
            });
            if placements.len() != before {
                let status = conclude(a, &arrow.cells, &placements, reason);
                if status != Status::Stopped {
                    return status;
                }
            }
        }
    }
    Status::Stopped
}

// Negative A3 results belong only to an unchanged state. Proven exclusions
// remain true as deductions strengthen the state. No trial can invoke
// another A3 trial: the oracle uses only the basic pass.
#[derive(Default, Clone)]
pub(super) struct PairCache {
    pairs: IdMap<(i64, i64), (BasicTrial, u32)>,
    parity_pairs: IdMap<(i64, i64), (bool, u32)>,
    parity_enabled: bool,
    // Set in the assumptions of the last resorts, which are many and long: there a
    // trial that found nothing is kept for as long as nothing has changed around its
    // two cells, instead of being run again on every pass of every assumption.
    nearby: Option<Nearby>,
}

// How far around a pair a change is taken to matter. A trial that found nothing may
// find something once the board has changed farther away than this; keeping the old
// answer then only misses a deduction, it never makes a wrong one.
const NEARBY: i32 = 3;

#[derive(Clone)]
struct Nearby {
    // What each cell looked like at the last pass: its colour and its two own edges.
    seen: Vec<u8>,
    // The latest pass at which anything within NEARBY of the cell changed.
    changed: Vec<u32>,
    pass: u32,
}

pub(super) fn appearance(a: &AnswerMethods<'_>) -> Vec<u8> {
    let state = |p: Position, d: Position| -> u8 {
        let q = Position {
            x: p.x + d.x,
            y: p.y + d.y,
        };
        if !a.board.in_board(q) {
            return 0;
        }
        match a.get_line_state(p, q) {
            None => 0,
            Some(state) if state == crate::answer_model::LINE_LINE => 1,
            Some(_) => 2,
        }
    };
    let mut seen = Vec::with_capacity(a.board.cell.len());
    for y in 0..a.board.rows {
        for x in 0..a.board.cols {
            let p = Position { x, y };
            let colour = if a.has_black_cell(p) {
                1
            } else if super::white(a, p) {
                2
            } else {
                0
            };
            seen.push(
                colour
                    + 3 * state(p, Position { x: 1, y: 0 })
                    + 9 * state(p, Position { x: 0, y: 1 }),
            );
        }
    }
    seen
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BasicTrial {
    Proven,
    Stalled,
    Limit,
}

fn basic_black_trial(a: &AnswerMethods<'_>, x: Position, y: Position) -> BasicTrial {
    let mut trial = a.answer.clone_for_trial();
    let mut methods = AnswerMethods::new(a.board, &mut trial, None);
    methods.answer.black_cells.insert(to_id(x));
    methods.answer.black_cells.insert(to_id(y));
    for _ in 0..3 {
        if methods.answer.has_loop {
            return if finish_loop(&mut methods) == Status::Broken {
                BasicTrial::Proven
            } else {
                BasicTrial::Limit
            };
        }
        match basic(&mut methods) {
            Status::Broken => return BasicTrial::Proven,
            Status::Stopped => return BasicTrial::Stalled,
            Status::Advanced => {}
        }
    }
    if methods.answer.has_loop {
        BasicTrial::Stalled
    } else {
        BasicTrial::Limit
    }
}

impl PairCache {
    pub(super) fn begin_pass(&mut self) {
        self.parity_enabled = false;
        if self.nearby.is_some() {
            return;
        }
        self.pairs
            .retain(|_, (result, _)| *result == BasicTrial::Proven);
        self.parity_pairs.retain(|_, (result, _)| *result);
    }

    /// A copy to start an assumption from: everything known about the board as it
    /// stands, kept where the assumption changes nothing nearby.
    pub(super) fn for_assumptions(&self, a: &AnswerMethods<'_>) -> Self {
        let mut copy = self.clone();
        copy.nearby = Some(Nearby {
            seen: appearance(a),
            changed: vec![0; a.board.cell.len()],
            pass: 0,
        });
        copy
    }

    /// Note what has changed since the last pass. Only for copies made by
    /// `for_assumptions`; elsewhere `begin_pass` has already dropped what could change.
    pub(super) fn track(&mut self, a: &AnswerMethods<'_>) {
        let Some(nearby) = &mut self.nearby else {
            return;
        };
        let now = appearance(a);
        nearby.pass += 1;
        let near = NEARBY;
        let (cols, rows) = (a.board.cols, a.board.rows);
        for (i, (old, new)) in nearby.seen.iter().zip(&now).enumerate() {
            if old == new {
                continue;
            }
            let (x, y) = (i as i32 % cols, i as i32 / cols);
            for v in (y - near).max(0)..=(y + near).min(rows - 1) {
                for u in (x - near).max(0)..=(x + near).min(cols - 1) {
                    nearby.changed[(v * cols + u) as usize] = nearby.pass;
                }
            }
        }
        nearby.seen = now;
    }

    // Whether a result found at `pass` still stands for the pair.
    fn stands(&self, a: &AnswerMethods<'_>, x: Position, y: Position, pass: u32) -> bool {
        let Some(nearby) = &self.nearby else {
            return true;
        };
        let index = |p: Position| (p.y * a.board.cols + p.x) as usize;
        nearby.changed[index(x)] <= pass && nearby.changed[index(y)] <= pass
    }

    fn pass(&self) -> u32 {
        self.nearby.as_ref().map_or(0, |nearby| nearby.pass)
    }
    fn forbidden_pair(&mut self, a: &AnswerMethods<'_>, x: Position, y: Position) -> bool {
        if (x.x - y.x).abs().max((x.y - y.y).abs()) > 3 || x == y {
            return false;
        }
        let (i, j) = (to_id(x), to_id(y));
        let key = (i.min(j), i.max(j));
        let basic = match self.pairs.get(&key) {
            Some(&(result, pass)) if result == BasicTrial::Proven || self.stands(a, x, y, pass) => {
                result
            }
            _ => {
                if self.nearby.is_some() {
                    super::cases::spend_resort_work(a, super::cases::BASIC_TRIAL_COST);
                }
                let result = basic_black_trial(a, x, y);
                self.pairs.insert(key, (result, self.pass()));
                result
            }
        };
        if basic == BasicTrial::Proven {
            return true;
        }
        if !self.parity_enabled {
            return false;
        }
        if let Some(&(known, pass)) = self.parity_pairs.get(&key) {
            if known || self.stands(a, x, y, pass) {
                return known;
            }
        }
        // If all three basic passes advanced, the pure cascade follows
        // exactly the same three passes and cannot reach a stronger rule.
        if basic == BasicTrial::Limit {
            return false;
        }
        let result = super::cases::two_black_contradiction(a, x, y);
        self.parity_pairs.insert(key, (result, self.pass()));
        result
    }
}

// Enumeration depends only on the remaining number and the indices of
// the first compatible successors. Reuse exact placement vectors even
// across hypothetical states with the same one-dimensional constraints.
#[derive(Clone)]
struct ChoiceSet {
    id: u64,
    values: Vec<Placement>,
    all_flexible: bool,
}
impl std::ops::Deref for ChoiceSet {
    type Target = [Placement];
    fn deref(&self) -> &Self::Target {
        &self.values
    }
}
type Choices = Rc<ChoiceSet>;
#[derive(Default)]
struct PlacementMemo {
    choices: IdMap<(usize, Vec<usize>), Option<Choices>>,
    weight: usize,
    serial: u64,
}
thread_local! {
    static PLACEMENT_MEMO:RefCell<PlacementMemo>=RefCell::new(PlacementMemo::default());
}

fn cheap_placements(cheap: &Exclusions, arrow: &Arrow) -> Option<Choices> {
    // Along one ray cheap conflicts form an initial prefix of the
    // following cells: distances 1 and possibly 2. After the first
    // compatible successor, every farther cell is also compatible.
    let next: Vec<_> = (0..arrow.cells.len())
        .map(|i| {
            let mut j = i + 1;
            while j < arrow.cells.len() && cheap.exclusion(arrow.cells[i], arrow.cells[j]).is_some()
            {
                j += 1;
            }
            j
        })
        .collect();
    let key = (arrow.remaining, next);
    PLACEMENT_MEMO.with(|cell| {
        let mut memo = cell.borrow_mut();
        if let Some(result) = memo.choices.get(&key) {
            return result.clone();
        }
        memo.serial += 1;
        let result = enumerate_next(&key.1, key.0).map(|values| {
            let mut frequency = vec![0; key.1.len()];
            for v in &values {
                for &i in v {
                    frequency[i] += 1;
                }
            }
            let all_flexible =
                !values.is_empty() && frequency.iter().all(|&n| n > 0 && n < values.len());
            Rc::new(ChoiceSet {
                id: memo.serial,
                values,
                all_flexible,
            })
        });
        let weight = result.as_ref().map_or(1, |v| v.len().max(1));
        // Bound retained allocations; this cache contains only exact
        // combinatorial results and never puzzle or assumption state.
        if memo.weight + weight > 40_000 || memo.choices.len() >= 1024 {
            memo.choices.clear();
            memo.weight = 0;
        }
        memo.weight += weight;
        memo.choices.insert(key, result.clone());
        result
    })
}

fn placements(
    a: &AnswerMethods<'_>,
    arrow: &Arrow,
    cheap: &Exclusions,
    cache: Option<&mut PairCache>,
) -> Option<Choices> {
    let mut result = cheap_placements(cheap, arrow)?;
    if let Some(cache) = cache {
        // An intervening selected black implies a separation of at least
        // four cells, beyond A3's radius; only successive blacks matter.
        Rc::make_mut(&mut result).values.retain(|placement| {
            !placement
                .windows(2)
                .any(|pair| cache.forbidden_pair(a, arrow.cells[pair[0]], arrow.cells[pair[1]]))
        });
    }
    Some(result)
}

fn count_with_forbidden(
    a: &mut AnswerMethods<'_>,
    cache: &mut PairCache,
    reason: &'static str,
) -> Status {
    let cheap = Exclusions::new(a);
    // With one black already fixed the hypothesis is simply X=black, so the
    // same X need only be propagated once regardless of the nearby black Y.
    let mut tested = IdSet::default();
    let mut forced = Vec::new();
    for y in a.answer.black_positions() {
        for dy in -3..=3 {
            for dx in -3..=3 {
                let x = Position {
                    x: y.x + dx,
                    y: y.y + dy,
                };
                if undecided(a, x)
                    && cheap.exclusion(x, y).is_none()
                    && tested.insert(to_id(x))
                    && cache.forbidden_pair(a, x, y)
                {
                    forced.push(x);
                }
            }
        }
    }
    if !forced.is_empty() {
        for p in forced {
            a.add_white_cell(p, reason);
        }
        return Status::Advanced;
    }
    for arrow in arrows(a) {
        if let Some(placements) = placements(a, &arrow, &cheap, Some(cache)) {
            let status = conclude(a, &arrow.cells, &placements, reason);
            if status != Status::Stopped {
                return status;
            }
        }
    }
    pair_count(a, Some(cache))
}

pub(super) fn count_forbidden(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    cache.parity_enabled = false;
    count_with_forbidden(a, cache, FORBIDDEN_PATTERN)
}

pub(super) fn count_parity_forbidden(a: &mut AnswerMethods<'_>, cache: &mut PairCache) -> Status {
    cache.parity_enabled = true;
    count_with_forbidden(a, cache, PARITY_LIMIT)
}

pub(super) fn count_pairs(a: &mut AnswerMethods<'_>) -> Status {
    pair_count(a, None)
}

// B1 requires at least one cross-arrow A0--A2 conflict. Index arrows by
// candidate cells to find precisely these pairs. Stage 6 adds A3 conflicts
// to those same eligible pairs and their individual placements.
struct Interactions {
    pairs: Vec<(usize, usize)>,
    conflicts: Vec<(i64, i64)>,
}

fn interacting_pairs(a: &AnswerMethods<'_>, arrows: &[Arrow], cheap: &Exclusions) -> Interactions {
    let index = |p: Position| (p.y * a.board.cols + p.x) as usize;
    let mut membership = vec![Vec::new(); a.board.cell.len()];
    for (i, arrow) in arrows.iter().enumerate() {
        for &p in &arrow.cells {
            membership[index(p)].push(i);
        }
    }
    let mut pairs = IdSet::default();
    let mut conflicts = Vec::new();
    // Shared cells must agree even if the two rays have no distinct
    // cross-conflicting candidates.
    for members in &membership {
        for (at, &i) in members.iter().enumerate() {
            for &j in &members[at + 1..] {
                pairs.insert((i.min(j), i.max(j)));
            }
        }
    }
    let radius = 2;
    for p in positions(a.board) {
        let members = &membership[index(p)];
        if members.is_empty() {
            continue;
        }
        for dy in 0..=radius {
            for dx in -radius..=radius {
                if dy == 0 && dx <= 0 {
                    continue;
                }
                let q = Position {
                    x: p.x + dx,
                    y: p.y + dy,
                };
                if !a.board.in_board(q)
                    || membership[index(q)].is_empty()
                    || cheap.exclusion(p, q).is_none()
                {
                    continue;
                }
                conflicts.push((to_id(p), to_id(q)));
                for &i in members {
                    for &j in &membership[index(q)] {
                        if i != j {
                            pairs.insert((i.min(j), i.max(j)));
                        }
                    }
                }
            }
        }
    }
    let mut result: Vec<_> = pairs.into_iter().collect();
    result.sort_unstable();
    Interactions {
        pairs: result,
        conflicts,
    }
}

type JointCounts = (usize, Vec<usize>);

#[derive(Hash, Eq, PartialEq)]
struct JointKey {
    left: u64,
    right: u64,
    overlaps: Vec<(usize, usize)>,
    incompatible: Vec<bool>,
}
thread_local! {
    static JOINT_MEMO:RefCell<IdMap<JointKey,Option<JointCounts>>>=RefCell::new(IdMap::default());
}

fn combine(
    left: &[Placement],
    right: &[Placement],
    overlaps: &[(usize, usize)],
    right_map: &[usize],
    left_len: usize,
    union_len: usize,
    mut conflict: impl FnMut(&Placement, &Placement) -> bool,
) -> Option<JointCounts> {
    let mut total = 0;
    let mut frequency = vec![0; union_len];
    for x in left {
        for y in right {
            if overlaps.iter().any(|(i, j)| x.contains(i) != y.contains(j)) || conflict(x, y) {
                continue;
            }
            total += 1;
            for &i in x {
                frequency[i] += 1;
            }
            for &j in y {
                if right_map[j] >= left_len {
                    frequency[right_map[j]] += 1;
                }
            }
            // Additional combinations cannot force a color once every
            // variable has been observed in both colors.
            if frequency.iter().all(|&n| n > 0 && n < total) {
                return None;
            }
        }
    }
    Some((total, frequency))
}

// If the candidate lists, remaining counts and every cheap conflict
// agree, the entire B1 enumeration is identical. Remember only stopped
// states, so no conclusions or board-specific reasons are replayed.
#[derive(Hash, Eq, PartialEq)]
struct BStateKey {
    arrows: Vec<(usize, Vec<i64>)>,
    conflicts: Vec<(i64, i64)>,
}
thread_local! {
    static B_STOPPED:RefCell<IdSet<BStateKey>>=RefCell::new(IdSet::default());
}

fn pair_count(a: &mut AnswerMethods<'_>, mut cache: Option<&mut PairCache>) -> Status {
    let cheap = Exclusions::new(a);
    let arrows = arrows(a);
    let Interactions { pairs, conflicts } = interacting_pairs(a, &arrows, &cheap);
    if pairs.is_empty() {
        return Status::Stopped;
    }
    let key = cache.is_none().then(|| {
        let mut relevant = vec![false; arrows.len()];
        for &(i, j) in &pairs {
            relevant[i] = true;
            relevant[j] = true;
        }
        let arrows: Vec<_> = arrows
            .iter()
            .zip(relevant)
            .filter(|(_, r)| *r)
            .map(|(arrow, _)| {
                (
                    arrow.remaining,
                    arrow.cells.iter().copied().map(to_id).collect::<Vec<_>>(),
                )
            })
            .collect();
        let cells: IdSet<_> = arrows
            .iter()
            .flat_map(|(_, cells)| cells.iter().copied())
            .collect();
        let conflicts = conflicts
            .into_iter()
            .filter(|(p, q)| cells.contains(p) && cells.contains(q))
            .collect();
        BStateKey { arrows, conflicts }
    });
    if key
        .as_ref()
        .is_some_and(|key| B_STOPPED.with(|cell| cell.borrow().contains(key)))
    {
        return Status::Stopped;
    }
    let mut choices = vec![None; arrows.len()];
    for (i, j) in pairs {
        for k in [i, j] {
            if choices[k].is_none() {
                choices[k] = Some(placements(a, &arrows[k], &cheap, cache.as_deref_mut()));
            }
        }
        let (Some(Some(left_choices)), Some(Some(right_choices))) = (&choices[i], &choices[j])
        else {
            continue;
        };
        if left_choices.len().saturating_mul(right_choices.len()) > LIMIT {
            continue;
        }
        let (left, right) = (&arrows[i], &arrows[j]);
        let width = right.cells.len();
        let incompatible: Vec<_> = left
            .cells
            .iter()
            .flat_map(|p| {
                let cheap = &cheap;
                right
                    .cells
                    .iter()
                    .map(move |q| p != q && cheap.exclusion(*p, *q).is_some())
            })
            .collect();
        // A shared cell is one variable: the two placements must agree
        // on its color, and the union counts it only once.
        let mut union = left.cells.clone();
        let mut overlaps = Vec::new();
        let mut right_map = Vec::new();
        for (j, p) in right.cells.iter().enumerate() {
            if let Some(i) = left.cells.iter().position(|q| p == q) {
                overlaps.push((i, j));
                right_map.push(i);
            } else {
                right_map.push(union.len());
                union.push(*p);
            }
        }
        let counts = if let Some(cache) = cache.as_deref_mut() {
            combine(
                left_choices,
                right_choices,
                &overlaps,
                &right_map,
                left.cells.len(),
                union.len(),
                |x, y| {
                    x.iter()
                        .any(|&i| y.iter().any(|&j| incompatible[i * width + j]))
                        || x.iter().any(|&i| {
                            y.iter()
                                .any(|&j| cache.forbidden_pair(a, left.cells[i], right.cells[j]))
                        })
                },
            )
        } else {
            // IDs refer to immutable placement patterns, not board states.
            // Cross conflicts and overlap indices specify the remaining
            // conditions exactly, so this memo is also valid in branches.
            let key = JointKey {
                left: left_choices.id,
                right: right_choices.id,
                overlaps: overlaps.clone(),
                incompatible,
            };
            JOINT_MEMO.with(|cell| {
                let mut memo = cell.borrow_mut();
                if let Some(result) = memo.get(&key) {
                    return result.clone();
                }
                let result = combine(
                    left_choices,
                    right_choices,
                    &key.overlaps,
                    &right_map,
                    left.cells.len(),
                    union.len(),
                    |x, y| {
                        x.iter()
                            .any(|&i| y.iter().any(|&j| key.incompatible[i * width + j]))
                    },
                );
                if memo.len() >= 4096 {
                    memo.clear();
                }
                if key.incompatible.len() <= 4096 {
                    memo.insert(key, result.clone());
                }
                result
            })
        };
        let Some((total, frequency)) = counts else {
            continue;
        };
        let parallel_neighbors = left.direction == right.direction
            && left.remaining == right.remaining
            && if left.direction.x == 0 {
                (left.origin.x - right.origin.x).abs() == 1
            } else {
                (left.origin.y - right.origin.y).abs() == 1
            };
        let reason = if cache.as_ref().is_some_and(|c| c.parity_enabled) {
            PARITY_LIMIT
        } else if parallel_neighbors {
            NN_TECHNIQUE
        } else {
            SPLIT_FILL
        };
        let status = conclude_counts(a, &union, &frequency, total, reason);
        if status != Status::Stopped {
            return status;
        }
    }
    if let Some(key) = key {
        B_STOPPED.with(|cell| {
            let mut memo = cell.borrow_mut();
            if memo.len() >= 256 {
                memo.clear();
            }
            memo.insert(key);
        });
    }
    Status::Stopped
}

pub(super) fn case_placements(
    a: &AnswerMethods<'_>,
    cache: &mut PairCache,
    most: usize,
) -> Vec<(Vec<Position>, Vec<Placement>)> {
    let cheap = Exclusions::new(a);
    arrows(a)
        .into_iter()
        .filter_map(|arrow| {
            let choices = placements(a, &arrow, &cheap, Some(cache))?;
            (2..=most)
                .contains(&choices.len())
                .then_some((arrow.cells, choices.values.clone()))
        })
        .collect()
}

// Enumerate the actual joint placements, unlike B1's count-only fast path.
// The same bounded join handles two arrows for cases and three for B2.
fn joint_placements(
    a: &AnswerMethods<'_>,
    group: &[(&Arrow, &[Placement])],
    cheap: &Exclusions,
    mut cache: Option<&mut PairCache>,
    survivor_limit: usize,
    stop_if_flexible: bool,
) -> Option<(Vec<Position>, Vec<Placement>)> {
    let product = group
        .iter()
        .fold(1usize, |n, (_, choices)| n.saturating_mul(choices.len()));
    if product > LIMIT {
        return None;
    }
    let mut union = Vec::new();
    let mut joint: Vec<Placement> = vec![Vec::new()];
    if product == 0 {
        joint.clear();
    }
    for (at, (arrow, choices)) in group.iter().enumerate() {
        let previous_len = union.len();
        let mut mapping = Vec::new();
        let mut overlaps = Vec::new();
        for (j, &p) in arrow.cells.iter().enumerate() {
            if let Some(i) = union.iter().position(|&q| p == q) {
                mapping.push(i);
                overlaps.push((i, j));
            } else {
                mapping.push(union.len());
                union.push(p);
            }
        }
        let mut next = Vec::new();
        let last = at + 1 == group.len();
        let mut frequency = vec![0; union.len()];
        for x in &joint {
            'placement: for y in *choices {
                if overlaps.iter().any(|(i, j)| x.contains(i) != y.contains(j)) {
                    continue;
                }
                for &i in x {
                    for &j in y {
                        let (p, q) = (union[i], arrow.cells[j]);
                        if p != q
                            && (cheap.exclusion(p, q).is_some()
                                || cache
                                    .as_deref_mut()
                                    .is_some_and(|c| c.forbidden_pair(a, p, q)))
                        {
                            continue 'placement;
                        }
                    }
                }
                let mut merged = x.clone();
                merged.extend(y.iter().map(|&j| mapping[j]).filter(|&i| i >= previous_len));
                if last && stop_if_flexible {
                    for &i in &merged {
                        frequency[i] += 1;
                    }
                    if frequency.iter().all(|&n| n > 0 && n < next.len() + 1) {
                        return None;
                    }
                }
                next.push(merged);
                if last && next.len() > survivor_limit {
                    return None;
                }
            }
        }
        joint = next;
    }
    Some((union, joint))
}

pub(super) fn case_pair_placements(
    a: &AnswerMethods<'_>,
    cache: &mut PairCache,
) -> Vec<(Vec<Position>, Vec<Placement>)> {
    let cheap = Exclusions::new(a);
    let arrows = arrows(a);
    let interactions = interacting_pairs(a, &arrows, &cheap);
    let mut choices = vec![None; arrows.len()];
    let mut result = Vec::new();
    for (i, j) in interactions.pairs {
        for k in [i, j] {
            if choices[k].is_none() {
                choices[k] = Some(placements(a, &arrows[k], &cheap, Some(cache)));
            }
        }
        let (Some(Some(left)), Some(Some(right))) = (&choices[i], &choices[j]) else {
            continue;
        };
        if let Some((cells, joint)) = joint_placements(
            a,
            &[(&arrows[i], left), (&arrows[j], right)],
            &cheap,
            Some(cache),
            6,
            false,
        ) {
            if (2..=6).contains(&joint.len()) {
                result.push((cells, joint));
            }
        }
    }
    result
}

pub(super) fn count_triples(
    a: &mut AnswerMethods<'_>,
    mut cache: Option<&mut PairCache>,
) -> Status {
    let cheap = Exclusions::new(a);
    let arrows = arrows(a);
    let interactions = interacting_pairs(a, &arrows, &cheap);
    let mut neighbors = vec![Vec::new(); arrows.len()];
    for (i, j) in interactions.pairs {
        neighbors[i].push(j);
        neighbors[j].push(i);
    }
    let mut triples = IdSet::default();
    for (b, adj) in neighbors.iter().enumerate() {
        for (i, &a) in adj.iter().enumerate() {
            for &c in &adj[i + 1..] {
                let mut triple = [a, b, c];
                triple.sort_unstable();
                triples.insert(triple);
            }
        }
    }
    let mut triples: Vec<_> = triples.into_iter().collect();
    triples.sort_unstable();
    let mut choices = vec![None; arrows.len()];
    for [i, j, k] in triples {
        for m in [i, j, k] {
            if choices[m].is_none() {
                choices[m] = Some(placements(a, &arrows[m], &cheap, cache.as_deref_mut()));
            }
        }
        let (Some(Some(x)), Some(Some(y)), Some(Some(z))) = (&choices[i], &choices[j], &choices[k])
        else {
            continue;
        };
        if let Some((cells, joint)) = joint_placements(
            a,
            &[(&arrows[i], x), (&arrows[j], y), (&arrows[k], z)],
            &cheap,
            cache.as_deref_mut(),
            LIMIT,
            true,
        ) {
            let status = conclude(a, &cells, &joint, SPLIT_FILL);
            if status != Status::Stopped {
                return status;
            }
        }
    }
    Status::Stopped
}

#[cfg(test)]
#[path = "../../../tests/human/arrows.rs"]
mod tests;
