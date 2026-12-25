//! Grid-point penalty for a connected union of numbered rooms.
use std::collections::{BTreeMap, BTreeSet};

use super::{rating::shape_level, AnswerModel, Board, Move, Probe, Seed};
use crate::answer_model::CellState::{self, Black, Unknown, White};

pub(super) const FIRST: usize = super::river::CREEK + 1;
pub(super) const LAST: usize = FIRST + 3;
const MAX_ROOMS: usize = 4;
const MAX_SETS: usize = 30_000;
const MAX_CELLS: usize = 160;
const INF: i32 = 1_000_000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RegionOptions {
    #[default]
    Enabled,
    Off,
}

impl RegionOptions {
    pub fn parse(&mut self, arg: &str) -> Result<bool, String> {
        if let Some(value) = arg.strip_prefix("--region-penalty=") {
            *self = match value {
                "off" => Self::Off,
                "early" => Self::Enabled,
                _ => return Err(format!("unknown region penalty option: {value}")),
            };
            return Ok(true);
        }
        Ok(false)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Ledger {
    p: i32,
    n: i32,
    dead: i32,
    lines: i32,
    floating: i32,
}

impl Ledger {
    fn rest(self) -> i32 {
        self.p - 3 * self.n - self.dead - self.lines - self.floating
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Deduction {
    lines: i32,
    dead: i32,
    floating: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    rooms: Vec<usize>,
    cells: Vec<usize>,
    ledger: Ledger,
    deductions: Vec<Deduction>,
}

/// The region and the kinds of extra penalty that force this move.
pub struct RegionPenaltyInfo {
    pub cells: Vec<[i32; 2]>,
    pub room_count: usize,
    pub p: i32,
    pub n: i32,
    pub rest: i32,
    pub reasons: Vec<&'static str>,
}

impl Proof {
    pub(super) fn info(&self, board: &Board) -> RegionPenaltyInfo {
        let mut reasons = Vec::new();
        for (name, present) in [
            ("lines", self.deductions.iter().any(|d| d.lines > 0)),
            ("dead", self.deductions.iter().any(|d| d.dead > 0)),
            ("floating", self.deductions.iter().any(|d| d.floating > 0)),
        ] {
            if present {
                reasons.push(name);
            }
        }
        RegionPenaltyInfo {
            cells: self.cells.iter().map(|&cell| {
                let (x, y) = board.position(cell);
                [x, y]
            }).collect(),
            room_count: self.rooms.len(),
            p: self.ledger.p,
            n: self.ledger.n,
            rest: self.ledger.rest(),
            reasons,
        }
    }

    pub(super) fn json(&self, board: &Board) -> String {
        let info = self.info(board);
        format!(
            ",\"region_penalty\":{{\"cells\":{:?},\"room_count\":{},\"P\":{},\"N\":{},\"rest\":{},\"reasons\":{:?}}}",
            info.cells, info.room_count, info.p, info.n, info.rest, info.reasons,
        )
    }
}

struct Run {
    cells: Vec<usize>,  // indices within the region
    borders: Vec<bool>, // border preceding each cell; first is false
    cost: i32,
}

fn transitions(last: usize, state: CellState, border: bool, cost: i32) -> [(usize, i32); 2] {
    let white = if last == 0 {
        1
    } else {
        last + usize::from(border)
    };
    [
        (white, if state != Black && white <= 2 { 0 } else { INF }),
        (
            0,
            if state != White && last != 0 {
                cost
            } else {
                INF
            },
        ),
    ]
}

impl Run {
    fn evaluate(&self, states: &[CellState], extra: &mut [[i32; 2]]) -> Result<i32, ()> {
        let mut forward = Vec::with_capacity(self.cells.len() + 1);
        forward.push([INF, 0, INF]);
        for (at, &cell) in self.cells.iter().enumerate() {
            let mut next = [INF; 3];
            for (last, &value) in forward[at].iter().enumerate() {
                if value == INF {
                    continue;
                }
                for (to, cost) in transitions(last, states[cell], self.borders[at], self.cost) {
                    if cost != INF {
                        next[to] = next[to].min(value + cost);
                    }
                }
            }
            forward.push(next);
        }
        let best = *forward.last().unwrap().iter().min().unwrap();
        if best == INF {
            return Err(());
        }
        let mut after = [0; 3];
        for (at, &cell) in self.cells.iter().enumerate().rev() {
            let mut before = [INF; 3];
            let mut with = [INF; 2];
            for (last, value) in before.iter_mut().enumerate() {
                for (colour, (to, cost)) in
                    transitions(last, states[cell], self.borders[at], self.cost)
                        .into_iter()
                        .enumerate()
                {
                    if cost == INF || after[to] == INF {
                        continue;
                    }
                    *value = (*value).min(cost + after[to]);
                    if forward[at][last] != INF {
                        with[colour] = with[colour].min(forward[at][last] + cost + after[to]);
                    }
                }
            }
            for (colour, value) in with.into_iter().enumerate() {
                extra[cell][colour] += if value == INF { INF } else { value - best };
            }
            after = before;
        }
        Ok(best)
    }
}

struct Region {
    rooms: Vec<usize>,
    cells: Vec<usize>,
    points: Vec<Vec<usize>>,
    diagonals: Vec<Vec<usize>>,
    edge: Vec<bool>,
    runs: Vec<Run>,
    n: i32,
    rest0: i32,
    // Only the cells in this range affect its ledger. The answer grows monotonically.
    cached: Option<(usize, Option<Move>)>,
}

impl Region {
    fn new(board: &Board, rooms: &[usize]) -> Option<Self> {
        let mut cells: Vec<_> = rooms
            .iter()
            .flat_map(|&r| board.room(r).cells.iter().copied())
            .collect();
        if cells.len() > MAX_CELLS || rooms.len() == board.rooms.len() {
            return None;
        }
        cells.sort_unstable();
        let n: i32 = rooms.iter().map(|&r| board.room(r).clue.unwrap()).sum();
        let mut points = BTreeMap::<_, Vec<_>>::new();
        let mut edge = Vec::with_capacity(cells.len());
        for (i, &cell) in cells.iter().enumerate() {
            let (x, y) = board.position(cell);
            edge.push(x == 0 || y == 0 || x == board.cols - 1 || y == board.rows - 1);
            for px in [x, x + 1] {
                for py in [y, y + 1] {
                    if px > 0 && px < board.cols && py > 0 && py < board.rows {
                        points.entry((px, py)).or_default().push(i);
                    }
                }
            }
        }
        // The empty-position edge capacity is ceil(run length / 2).
        let mut runs = Vec::new();
        let mut lines = 0;
        for horizontal in [true, false] {
            for &cell in &cells {
                let (x, y) = board.position(cell);
                let (dx, dy) = if horizontal { (1, 0) } else { (0, 1) };
                if board.in_board(x - dx, y - dy)
                    && cells.binary_search(&board.index(x - dx, y - dy)).is_ok()
                {
                    continue;
                }
                // A line lying on two opposite sides needs both contributions.
                let cost = if horizontal {
                    -(i32::from(y == 0) + i32::from(y == board.rows - 1))
                } else {
                    -(i32::from(x == 0) + i32::from(x == board.cols - 1))
                };
                let mut run = Run {
                    cells: Vec::new(),
                    borders: Vec::new(),
                    cost,
                };
                let (mut cx, mut cy) = (x, y);
                while board.in_board(cx, cy) {
                    let Ok(i) = cells.binary_search(&board.index(cx, cy)) else {
                        break;
                    };
                    let border = !run.cells.is_empty()
                        && if horizontal {
                            board.has_vertical_border(cx - 1, cy)
                        } else {
                            board.has_horizontal_border(cx, cy - 1)
                        };
                    run.cells.push(i);
                    run.borders.push(border);
                    cx += dx;
                    cy += dy;
                }
                lines += cost * run.cells.len().div_ceil(2) as i32;
                runs.push(run);
            }
        }
        let rest0 = points.len() as i32 - 3 * n - lines - i32::from(n > 0 && !edge.contains(&true));
        if !(0..=4).contains(&rest0) {
            return None;
        }
        let diagonals = cells
            .iter()
            .map(|&c| {
                board
                    .diagonals(c)
                    .iter()
                    .filter_map(|d| cells.binary_search(d).ok())
                    .collect()
            })
            .collect();
        let mut rooms = rooms.to_vec();
        rooms.sort_unstable();
        Some(Self {
            rooms,
            cells,
            points: points.into_values().collect(),
            diagonals,
            edge,
            runs,
            n,
            rest0,
            cached: None,
        })
    }

    fn evaluate(&self, answer: &AnswerModel, unknown: usize) -> Probe {
        if unknown == 0 {
            return Ok(None);
        }
        let states: Vec<_> = self.cells.iter().map(|&c| answer.state(c)).collect();
        let mut extra = vec![[0; 2]; self.cells.len()];
        let mut lines = 0;
        for run in &self.runs {
            lines += run.evaluate(&states, &mut extra)?;
        }
        let mut dead = 0;
        let mut dead_extra = vec![0; states.len()];
        for adj in &self.points {
            if adj.iter().all(|&i| states[i] == White) {
                dead += 1;
            } else if let Some(&i) = adj.iter().find(|&&i| states[i] != White) {
                if states[i] == Unknown && adj.iter().all(|&j| i == j || states[j] == White) {
                    dead_extra[i] += 1;
                }
            }
        }
        let mut labels = vec![usize::MAX; states.len()];
        let mut components = Vec::new();
        for i in 0..states.len() {
            if states[i] != Black || labels[i] != usize::MAX {
                continue;
            }
            let id = components.len();
            let mut earth = false;
            let mut open = BTreeSet::new();
            let mut stack = vec![i];
            labels[i] = id;
            while let Some(c) = stack.pop() {
                earth |= self.edge[c];
                for &d in &self.diagonals[c] {
                    match states[d] {
                        Black if labels[d] == usize::MAX => {
                            labels[d] = id;
                            stack.push(d);
                        }
                        Unknown => {
                            open.insert(d);
                        }
                        _ => {}
                    }
                }
            }
            components.push((earth, open));
        }
        let sealed = components
            .iter()
            .filter(|(earth, open)| !earth && open.is_empty())
            .count() as i32;
        let base = i32::from(self.n > 0 && !self.edge.contains(&true));
        let counted = sealed >= base;
        let ledger = Ledger {
            p: self.points.len() as i32,
            n: self.n,
            dead,
            lines,
            floating: sealed.max(base),
        };
        let rest = ledger.rest();
        if rest < 0 {
            return Err(());
        }
        if rest > 3 {
            return Ok(None);
        }
        let mut colours = Vec::new();
        let mut deductions = Vec::new();
        for (i, &state) in states.iter().enumerate() {
            if state != Unknown {
                continue;
            }
            let mut merged_earth = self.edge[i];
            let mut merged_open = false;
            let mut white_floating = 0;
            let mut seen = Vec::new();
            for &d in &self.diagonals[i] {
                if states[d] == Unknown {
                    merged_open = true;
                }
                if states[d] != Black || seen.contains(&labels[d]) {
                    continue;
                }
                seen.push(labels[d]);
                let (earth, open) = &components[labels[d]];
                merged_earth |= *earth;
                merged_open |= open.iter().any(|&c| c != i);
                if counted && !earth && open.len() == 1 && open.contains(&i) {
                    white_floating += 1;
                }
            }
            let black_floating = i32::from(counted && !merged_earth && !merged_open);
            let fw = extra[i][0] + dead_extra[i] + white_floating > rest;
            let fb = extra[i][1] + black_floating > rest;
            if fw && fb {
                return Err(());
            }
            if fw || fb {
                let cell = self.cells[i];
                colours.push((cell, if fw { Black } else { White }));
                deductions.push(Deduction {
                    lines: extra[i][usize::from(fb)],
                    dead: if fw { dead_extra[i] } else { 0 },
                    floating: if fw { white_floating } else { black_floating },
                });
            }
        }
        if colours.is_empty() {
            return Ok(None);
        }
        let mut step = Move::new(
            FIRST + rest as usize,
            self.cells.len(),
            Seed::Cell(self.cells[0]),
            colours,
        );
        step.level = Some((shape_level(unknown) + rest as u8).min(9));
        step.region_penalty = Some(Proof {
            rooms: self.rooms.clone(),
            cells: self.cells.clone(),
            ledger,
            deductions,
        });
        Ok(Some(step))
    }
}

pub(super) struct Regions {
    regions: Vec<Region>,
    sets: usize,
    capped: bool,
    oversized: usize,
}

impl Regions {
    pub(super) fn new(board: &Board) -> Self {
        let numbered: BTreeSet<_> = board.clue_rooms().into_iter().map(|(r, _)| r).collect();
        let mut adjacency = vec![BTreeSet::new(); board.rooms.len()];
        for &r in &numbered {
            for &c in &board.room(r).cells {
                for &d in board.neighbours(c) {
                    let q = board.room_ids[d];
                    if q != r && numbered.contains(&q) {
                        adjacency[r].insert(q);
                    }
                }
            }
        }
        let mut result = Self {
            regions: Vec::new(),
            sets: 0,
            capped: false,
            oversized: 0,
        };
        let mut lower = BTreeSet::new();
        for r in numbered {
            lower.insert(r);
            result.extend(
                board,
                &adjacency,
                &mut vec![r],
                &adjacency[r] - &lower,
                lower.clone(),
            );
            if result.capped {
                break;
            }
        }
        result
    }

    fn extend(
        &mut self,
        board: &Board,
        adj: &[BTreeSet<usize>],
        sub: &mut Vec<usize>,
        mut ext: BTreeSet<usize>,
        mut banned: BTreeSet<usize>,
    ) {
        if self.sets == MAX_SETS {
            self.capped = true;
            return;
        }
        self.sets += 1;
        if sub
            .iter()
            .map(|&r| board.room(r).cells.len())
            .sum::<usize>()
            > MAX_CELLS
        {
            self.oversized += 1;
        } else if let Some(region) = Region::new(board, sub) {
            self.regions.push(region);
        }
        if sub.len() == MAX_ROOMS {
            return;
        }
        while let Some(w) = ext.pop_first() {
            let new_ext = ext
                .union(&adj[w])
                .copied()
                .filter(|u| !banned.contains(u) && !sub.contains(u) && *u != w || ext.contains(u))
                .collect();
            let child_banned = banned.union(&ext).copied().chain([w]).collect();
            sub.push(w);
            self.extend(board, adj, sub, new_ext, child_banned);
            sub.pop();
            if self.capped {
                return;
            }
            banned.insert(w);
        }
    }

    pub(super) fn next(&mut self, answer: &AnswerModel) -> Probe {
        let mut best: Option<Move> = None;
        for region in &mut self.regions {
            let unknown = region
                .cells
                .iter()
                .filter(|&&c| answer.is_unknown(c))
                .count();
            if region.cached.as_ref().is_none_or(|(n, _)| *n != unknown) {
                region.cached = Some((unknown, region.evaluate(answer, unknown)?));
            }
            if let Some(step) = region.cached.as_ref().and_then(|(_, m)| m.as_ref()) {
                let order = |m: &Move| {
                    let p = m.region_penalty.as_ref().unwrap();
                    (p.ledger.rest(), p.rooms.len(), p.cells.len())
                };
                if best.as_ref().is_none_or(|m| {
                    order(step)
                        .cmp(&order(m))
                        .then_with(|| {
                            step.region_penalty
                                .as_ref()
                                .unwrap()
                                .cells
                                .cmp(&m.region_penalty.as_ref().unwrap().cells)
                        })
                        .is_lt()
                }) {
                    best = Some(step.clone());
                }
            }
        }
        Ok(best)
    }
}

pub fn candidates_json(board: &Board) -> String {
    let regs = Regions::new(board);
    let mut entries: Vec<_> = regs.regions.iter().map(|r| (&r.rooms, r.rest0)).collect();
    entries.sort_unstable();
    let regions = entries
        .iter()
        .map(|(r, rest)| format!("[{r:?},{rest}]"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"sets\":{},\"capped\":{},\"oversized\":{},\"regions\":[{regions}]}}",
        regs.sets, regs.capped, regs.oversized
    )
}

#[cfg(test)]
mod tests;
