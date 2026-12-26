//! Independent exact search with row, column and room placement constraints.
use crate::Puzzle;
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<usize>>,
    /// The node limit was reached before the requested number was established.
    pub exhausted: bool,
}

const OPEN: i8 = -1;
const CROSS: i8 = 0;
const STAR: i8 = 1;
const PATTERN_LIMIT: usize = 8192;

struct Unit {
    cells: Vec<usize>,
    patterns: Option<Vec<u128>>,
    k: usize,
    adjacent_masks: Vec<(usize, u128)>,
}

fn placements(
    available: u128,
    need: usize,
    chosen: u128,
    conflicts: &[u128],
    out: &mut Vec<u128>,
) -> bool {
    if need == 0 {
        out.push(chosen);
        return out.len() <= PATTERN_LIMIT;
    }
    let mut available = available;
    while available.count_ones() as usize >= need {
        let i = available.trailing_zeros() as usize;
        let bit = 1u128 << i;
        available ^= bit;
        if !placements(
            available & !conflicts[i],
            need - 1,
            chosen | bit,
            conflicts,
            out,
        ) {
            return false;
        }
    }
    true
}

impl Unit {
    fn new(cells: Vec<usize>, w: usize, h: usize, k: usize) -> Self {
        let patterns = if cells.len() <= 128 {
            let conflicts: Vec<_> = cells
                .iter()
                .map(|&a| {
                    cells
                        .iter()
                        .enumerate()
                        .filter(|&(_, &b)| adjacent(a, b, w))
                        .fold(0, |mask, (i, _)| mask | (1u128 << i))
                })
                .collect();
            let mut patterns = Vec::new();
            let mask = u128::MAX >> (128 - cells.len()).min(127);
            placements(mask, k, 0, &conflicts, &mut patterns).then_some(patterns)
        } else {
            None
        };
        let adjacent_masks = if patterns.is_some() {
            (0..w * h)
                .filter(|i| !cells.contains(i))
                .filter_map(|i| {
                    let mask = cells
                        .iter()
                        .enumerate()
                        .filter(|&(_, &j)| adjacent(i, j, w))
                        .fold(0, |mask, (at, _)| mask | (1u128 << at));
                    (mask != 0).then_some((i, mask))
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            cells,
            patterns,
            k,
            adjacent_masks,
        }
    }
}

fn adjacent(a: usize, b: usize, w: usize) -> bool {
    a != b && (a / w).abs_diff(b / w) <= 1 && (a % w).abs_diff(b % w) <= 1
}

struct Search {
    units: Vec<Unit>,
    dense_pairs: Vec<Vec<[[usize; 2]; 2]>>,
    near: Vec<Vec<usize>>,
    max: usize,
    remaining: u64,
    result: Count,
}

impl Search {
    fn mark(&self, board: &mut [i8], i: usize, value: i8) -> bool {
        if board[i] != OPEN {
            return board[i] == value;
        }
        board[i] = value;
        if value == STAR {
            for &j in &self.near[i] {
                if board[j] == STAR {
                    return false;
                }
                board[j] = CROSS;
            }
        }
        true
    }

    // At maximum density, every disjoint 2x2 block has one star.
    // In a pair of rows, its horizontal offset cannot decrease from
    // block to block (that would put stars next to each other). Each
    // column has the same quota, so there can be no increases either.
    // The vertical offsets in a pair of columns are constant as well.
    fn dense_offsets(&self, board: &mut [i8]) -> Option<bool> {
        let mut changed = false;
        for pair in &self.dense_pairs {
            let allowed = [0, 1].map(|offset| {
                pair.iter()
                    .all(|block| block[offset].iter().any(|&i| board[i] != CROSS))
            });
            if !allowed[0] && !allowed[1] {
                return None;
            }
            for (offset, is_allowed) in allowed.into_iter().enumerate() {
                if is_allowed {
                    continue;
                }
                for block in pair {
                    for &i in &block[offset] {
                        if board[i] == OPEN {
                            board[i] = CROSS;
                            changed = true;
                        }
                    }
                }
            }
        }
        Some(changed)
    }

    // Intersect all currently possible placements in each unit. For large
    // units with too many patterns, enforce the exact quota directly.
    fn propagate(&self, board: &mut [i8]) -> Option<Option<(usize, Vec<u128>)>> {
        loop {
            let mut changed = self.dense_offsets(board)?;
            let mut branch: Option<(usize, Vec<u128>)> = None;
            for (u, unit) in self.units.iter().enumerate() {
                let stars = unit.cells.iter().filter(|&&i| board[i] == STAR).count();
                let open = unit.cells.iter().filter(|&&i| board[i] == OPEN).count();
                if stars > unit.k || stars + open < unit.k {
                    return None;
                }
                if open == 0 {
                    continue;
                }
                if stars == unit.k || stars + open == unit.k {
                    let v = if stars == unit.k { CROSS } else { STAR };
                    for &i in &unit.cells {
                        if board[i] == OPEN {
                            if !self.mark(board, i, v) {
                                return None;
                            }
                            changed = true;
                        }
                    }
                    // A forced star may have crossed another cell in this unit.
                    if v == STAR
                        && unit.cells.iter().filter(|&&i| board[i] == STAR).count() != unit.k
                    {
                        return None;
                    }
                    continue;
                }
                let Some(patterns) = &unit.patterns else {
                    continue;
                };
                let mut yes = 0u128;
                let mut no = 0u128;
                for (j, &i) in unit.cells.iter().enumerate() {
                    match board[i] {
                        STAR => yes |= 1 << j,
                        CROSS => no |= 1 << j,
                        _ => {}
                    }
                }
                let mut all = u128::MAX;
                let mut any = 0;
                let mut choices = Vec::new();
                for &pattern in patterns {
                    if pattern & yes == yes && pattern & no == 0 {
                        all &= pattern;
                        any |= pattern;
                        choices.push(pattern);
                    }
                }
                if choices.is_empty() {
                    return None;
                }
                for (j, &i) in unit.cells.iter().enumerate() {
                    if board[i] != OPEN {
                        continue;
                    }
                    let bit = 1u128 << j;
                    let value = if all & bit != 0 {
                        STAR
                    } else if any & bit == 0 {
                        CROSS
                    } else {
                        continue;
                    };
                    if !self.mark(board, i, value) {
                        return None;
                    }
                    changed = true;
                }
                // If every remaining placement touches an outside cell,
                // that cell cannot hold a star.
                for &(i, mask) in &unit.adjacent_masks {
                    if board[i] == OPEN && choices.iter().all(|p| p & mask != 0) {
                        board[i] = CROSS;
                        changed = true;
                    }
                }
                if choices.len() > 1
                    && branch
                        .as_ref()
                        .is_none_or(|(_, old)| choices.len() < old.len())
                {
                    branch = Some((u, choices));
                }
            }
            if !changed {
                return Some(branch);
            }
        }
    }

    fn visit(&mut self, mut board: Vec<i8>) {
        if self.result.solutions >= self.max {
            return;
        }
        if self.remaining == 0 {
            self.result.exhausted = true;
            return;
        }
        self.remaining -= 1;
        let Some(branch) = self.propagate(&mut board) else {
            return;
        };
        if !board.contains(&OPEN) {
            self.result.solutions += 1;
            if self.result.first.is_none() {
                self.result.first = Some(
                    board
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &v)| (v == STAR).then_some(i))
                        .collect(),
                );
            }
            return;
        }
        if let Some((u, choices)) = branch {
            for pattern in choices {
                let mut next = board.clone();
                let valid = self.units[u].cells.iter().enumerate().all(|(j, &i)| {
                    self.mark(
                        &mut next,
                        i,
                        if pattern & (1 << j) == 0 { CROSS } else { STAR },
                    )
                });
                if valid {
                    self.visit(next);
                }
                if self.result.exhausted || self.result.solutions >= self.max {
                    break;
                }
            }
        } else {
            let i = board.iter().position(|&v| v == OPEN).unwrap();
            for v in [STAR, CROSS] {
                let mut next = board.clone();
                if self.mark(&mut next, i, v) {
                    self.visit(next);
                }
                if self.result.exhausted || self.result.solutions >= self.max {
                    break;
                }
            }
        }
    }
}

pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let (h, w, k) = (p.h(), p.w(), p.k());
    if max == 0 || h == 0 || w == 0 || h != w || k == 0 || k > w.div_ceil(2) {
        return Count::default();
    }
    let rooms = p.rooms();
    let nrooms = rooms.iter().max().map_or(0, |r| r + 1);
    if nrooms != h {
        return Count::default();
    }
    let mut areas = vec![Vec::new(); nrooms];
    for (i, &r) in rooms.iter().enumerate() {
        areas[r].push(i);
    }
    let mut units: Vec<_> = (0..h)
        .map(|y| (y * w..(y + 1) * w).collect())
        .chain((0..w).map(|x| (0..h).map(|y| y * w + x).collect()))
        .chain(areas)
        .map(|cells| Unit::new(cells, w, h, k))
        .collect();
    // At maximum density each disjoint 2x2 square contains exactly one star.
    let mut dense_pairs = Vec::new();
    if h % 4 == 0 && k == h / 4 {
        for y in (0..h).step_by(2) {
            dense_pairs.push(
                (0..w)
                    .step_by(2)
                    .map(|x| {
                        let i = y * w + x;
                        [[i, i + w], [i + 1, i + w + 1]]
                    })
                    .collect(),
            );
        }
        for x in (0..w).step_by(2) {
            dense_pairs.push(
                (0..h)
                    .step_by(2)
                    .map(|y| {
                        let i = y * w + x;
                        [[i, i + 1], [i + w, i + w + 1]]
                    })
                    .collect(),
            );
        }
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let i = y * w + x;
                units.push(Unit::new(vec![i, i + 1, i + w, i + w + 1], w, h, 1));
            }
        }
    }
    let near = (0..h * w)
        .map(|i| {
            let (y, x) = (i / w, i % w);
            (y.saturating_sub(1)..=(y + 1).min(h - 1))
                .flat_map(move |yy| {
                    (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |xx| yy * w + xx)
                })
                .filter(|&j| i != j)
                .collect()
        })
        .collect();
    let mut search = Search {
        units,
        dense_pairs,
        near,
        max,
        remaining: node_limit,
        result: Count::default(),
    };
    search.visit(vec![OPEN; h * w]);
    search.result
}
