use crate::{
    check_solution,
    geometry::{Table, ALL},
    Clue, Puzzle,
};
use std::{
    collections::{BTreeMap, VecDeque},
    rc::Rc,
};
#[derive(Debug, Clone, serde::Serialize)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<u8>>,
    pub exhausted: bool,
    pub nodes: u64,
}
// The search builds its own relations from the rules. It shares only the
// generic bitset representation of a finite-domain relation.
struct Relation {
    cells: Vec<usize>,
    table: Rc<Table>,
}
fn rectangles_at_vertex(mask: u8) -> bool {
    // Every maximal white arc is a right angle or a straight edge.
    for start in 0..8 {
        if mask & (1 << start) == 0 || mask & (1 << ((start + 7) % 8)) != 0 {
            continue;
        }
        let length = (0..8)
            .take_while(|&k| mask & (1 << ((start + k) % 8)) != 0)
            .count();
        if length != 2 && length != 4 {
            return false;
        }
    }
    true
}
fn relations(p: &Puzzle) -> Vec<Relation> {
    let mut result = Vec::new();
    let mut cache = BTreeMap::new();
    for (i, &clue) in p.clues().iter().enumerate() {
        let Clue::Number(number) = clue else { continue };
        let cells: Vec<_> = p
            .neighbors(i)
            .into_iter()
            .flatten()
            .filter(|&j| p.clues()[j] == Clue::None)
            .collect();
        let table = cache
            .entry((0, cells.len(), number as usize))
            .or_insert_with(|| {
                let tuples = (0..5usize.pow(cells.len() as u32))
                    .filter_map(|code| {
                        let states: Vec<_> = (0..cells.len())
                            .map(|position| code / 5usize.pow(position as u32) % 5)
                            .collect();
                        (states.iter().filter(|&&v| v > 0).count() == number as usize)
                            .then(|| states.into_iter().map(|v| 1 << v).collect())
                    })
                    .collect();
                Rc::new(Table::new(tuples, cells.len()))
            })
            .clone();
        result.push(Relation { cells, table });
    }
    // The clockwise octants in each quadrant are derived from which
    // half of a square is white, indexed by the corner at the vertex.
    const OCTANTS: [[u8; 5]; 4] = [
        [3, 0, 2, 3, 1],
        [3, 1, 0, 2, 3],
        [3, 3, 1, 0, 2],
        [3, 2, 3, 1, 0],
    ];
    for y in 0..=p.h() {
        for x in 0..=p.w() {
            let around = [
                (y > 0 && x < p.w()).then(|| (y - 1) * p.w() + x),
                (y < p.h() && x < p.w()).then(|| y * p.w() + x),
                (y < p.h() && x > 0).then(|| y * p.w() + x - 1),
                (y > 0 && x > 0).then(|| (y - 1) * p.w() + x - 1),
            ];
            let slots: Vec<_> = around
                .into_iter()
                .enumerate()
                .filter_map(|(q, i)| i.filter(|&i| p.clues()[i] == Clue::None).map(|i| (q, i)))
                .collect();
            if slots.is_empty() {
                continue;
            }
            let pattern = slots.iter().fold(0, |m, &(q, _)| m | 1 << q);
            let table = cache
                .entry((1, pattern, 0))
                .or_insert_with(|| {
                    let tuples = (0..5usize.pow(slots.len() as u32))
                        .filter_map(|mut code| {
                            let mut mask = 0;
                            let mut tuple = Vec::new();
                            for &(q, _) in &slots {
                                let value = code % 5;
                                code /= 5;
                                mask |= OCTANTS[(q + 3) % 4][value] << (q * 2);
                                tuple.push(1 << value);
                            }
                            rectangles_at_vertex(mask).then_some(tuple)
                        })
                        .collect();
                    Rc::new(Table::new(tuples, slots.len()))
                })
                .clone();
            result.push(Relation {
                cells: slots.into_iter().map(|(_, i)| i).collect(),
                table,
            });
        }
    }
    result
}

struct Search<'a> {
    puzzle: &'a Puzzle,
    rules: Vec<Relation>,
    incident: Vec<Vec<usize>>,
    max: usize,
    limit: u64,
    out: Count,
}
pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let rs = relations(p);
    let mut incident = vec![vec![]; p.len()];
    for (k, r) in rs.iter().enumerate() {
        for &i in &r.cells {
            incident[i].push(k)
        }
    }
    let pending = (0..rs.len()).collect();
    let mut search = Search {
        puzzle: p,
        rules: rs,
        incident,
        max,
        limit: node_limit,
        out: Count {
            solutions: 0,
            first: None,
            exhausted: false,
            nodes: 0,
        },
    };
    search.dfs(
        p.clues()
            .iter()
            .map(|&c| if c == Clue::None { ALL } else { 1 })
            .collect(),
        pending,
    );
    search.out
}
impl Search<'_> {
    fn dfs(&mut self, mut a: Vec<u8>, mut pending: VecDeque<usize>) {
        if self.out.solutions >= self.max || self.out.exhausted {
            return;
        }
        if self.out.nodes >= self.limit {
            self.out.exhausted = true;
            return;
        }
        self.out.nodes += 1;
        let mut queued = vec![false; self.rules.len()];
        for &k in &pending {
            queued[k] = true
        }
        while let Some(k) = pending.pop_front() {
            queued[k] = false;
            let r = &self.rules[k];
            let Some(support) = r.table.support(&r.cells, &a) else {
                return;
            };
            for (&i, &s) in r.cells.iter().zip(&support) {
                if a[i] == s {
                    continue;
                }
                a[i] = s;
                for &j in &self.incident[i] {
                    if j != k && !queued[j] {
                        queued[j] = true;
                        pending.push_back(j)
                    }
                }
            }
        }
        if let Some((i, &mask)) = a
            .iter()
            .enumerate()
            .filter(|(_, m)| m.count_ones() > 1)
            .min_by_key(|(i, m)| (m.count_ones(), std::cmp::Reverse(self.incident[*i].len())))
        {
            for v in 0..5 {
                if mask & (1 << v) != 0 {
                    let mut next = a.clone();
                    next[i] = 1 << v;
                    self.dfs(next, self.incident[i].iter().copied().collect());
                    if self.out.solutions >= self.max || self.out.exhausted {
                        return;
                    }
                }
            }
        } else {
            let answer: Vec<_> = a.iter().map(|m| m.trailing_zeros() as u8).collect();
            if check_solution(self.puzzle, &answer).is_ok() {
                self.out.solutions += 1;
                if self.out.first.is_none() {
                    self.out.first = Some(answer)
                }
            }
        }
    }
}
