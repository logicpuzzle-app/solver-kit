//! Simultaneous parity of loop edges and black cells over GF(2).
use super::{
    cases::{self, Decision},
    graph::Graph,
    positions, undecided, white,
};
use crate::{
    answer_methods::AnswerMethods,
    position::{add, Position, DIRS},
    reasons::SIMULTANEOUS_PARITY,
    status::Status,
};

pub(super) fn black_pairs(a: &AnswerMethods<'_>) -> Vec<[Position; 2]> {
    let mut pairs = Vec::new();
    for (set, delta) in [
        (&a.black_candidates_horizontal, Position { x: 1, y: 0 }),
        (&a.black_candidates_vertical, Position { x: 0, y: 1 }),
    ] {
        for id in set.iter() {
            let p = Position {
                x: (id & 0xffff) as i32,
                y: (id >> 16) as i32,
            };
            let q = add(p, delta);
            if undecided(a, p) && undecided(a, q) {
                pairs.push([p, q]);
            }
        }
    }
    pairs
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    bits: Vec<u64>,
    rhs: bool,
}
impl Row {
    fn new(n: usize, rhs: bool) -> Self {
        Self {
            bits: vec![0; n.div_ceil(64)],
            rhs,
        }
    }
    fn toggle(&mut self, i: usize) {
        self.bits[i / 64] ^= 1 << (i % 64);
    }
    fn has(&self, i: usize) -> bool {
        self.bits[i / 64] & (1 << (i % 64)) != 0
    }
    fn first(&self) -> Option<usize> {
        self.bits
            .iter()
            .enumerate()
            .find(|(_, w)| **w != 0)
            .map(|(i, w)| i * 64 + w.trailing_zeros() as usize)
    }
    fn xor(&mut self, other: &Self) {
        for (a, b) in self.bits.iter_mut().zip(&other.bits) {
            *a ^= b;
        }
        self.rhs ^= other.rhs;
    }
}

// Each variable is expressed as an affine function of free variables. Equal
// coefficient vectors give exactly the implied two-variable relations.
fn eliminate(n: usize, equations: &[(Vec<usize>, bool)]) -> Option<Vec<Row>> {
    let mut basis: Vec<Option<Row>> = vec![None; n];
    for (indices, rhs) in equations {
        let mut row = Row::new(n, *rhs);
        for &i in indices {
            row.toggle(i);
        }
        loop {
            let Some(i) = row.first() else {
                if row.rhs {
                    return None;
                }
                break;
            };
            if let Some(other) = &basis[i] {
                row.xor(other);
            } else {
                basis[i] = Some(row);
                break;
            }
        }
    }
    let mut expressions: Vec<Row> = (0..n).map(|_| Row::new(n, false)).collect();
    for i in (0..n).rev() {
        if let Some(mut row) = basis[i].take() {
            row.toggle(i);
            // Substitute only pivot variables, retaining the free coefficients.
            for word in i / 64..row.bits.len() {
                let mut remaining = row.bits[word];
                while remaining != 0 {
                    let j = word * 64 + remaining.trailing_zeros() as usize;
                    remaining &= remaining - 1;
                    if !expressions[j].has(j) {
                        row.toggle(j);
                        row.xor(&expressions[j]);
                    }
                }
            }
            expressions[i] = row;
        } else {
            expressions[i].toggle(i);
        }
    }
    Some(expressions)
}

// Partition the equation hypergraph before elimination. Isolated variables
// need no matrix, and disconnected regions never acquire dense cross terms.
fn root(parent: &mut [usize], i: usize) -> usize {
    if parent[i] != i {
        parent[i] = root(parent, parent[i]);
    }
    parent[i]
}
struct Affine {
    component: usize,
    row: Row,
}
struct Solution {
    values: Vec<Affine>,
}
impl Solution {
    fn new(n: usize, equations: Vec<(Vec<usize>, bool)>) -> Option<Self> {
        let mut parent: Vec<_> = (0..n).collect();
        for (vars, rhs) in &equations {
            if let Some((&first, rest)) = vars.split_first() {
                let r = root(&mut parent, first);
                for &v in rest {
                    let s = root(&mut parent, v);
                    parent[s] = r;
                }
            } else if *rhs {
                return None;
            }
        }
        let mut groups = vec![Vec::new(); n];
        let mut local = vec![0; n];
        for (i, index) in local.iter_mut().enumerate() {
            let r = root(&mut parent, i);
            *index = groups[r].len();
            groups[r].push(i);
        }
        let mut rows = vec![Vec::new(); n];
        for (vars, rhs) in equations {
            if let Some(&i) = vars.first() {
                rows[parent[i]].push((vars.iter().map(|&v| local[v]).collect(), rhs));
            }
        }
        let mut values: Vec<Option<Affine>> = (0..n).map(|_| None).collect();
        for (component, vars) in groups.into_iter().enumerate() {
            if vars.is_empty() {
                continue;
            }
            let expressions = eliminate(vars.len(), &rows[component])?;
            for (v, row) in vars.into_iter().zip(expressions) {
                values[v] = Some(Affine { component, row });
            }
        }
        Some(Self {
            values: values.into_iter().map(Option::unwrap).collect(),
        })
    }
    fn fixed(&self, i: usize) -> Option<bool> {
        let r = &self.values[i].row;
        r.first().is_none().then_some(r.rhs)
    }
    fn relation(&self, i: usize, j: usize) -> Option<bool> {
        let (a, b) = (&self.values[i], &self.values[j]);
        if a.component == b.component && a.row.bits == b.row.bits {
            Some(a.row.rhs ^ b.row.rhs)
        } else {
            Some(self.fixed(i)? ^ self.fixed(j)?)
        }
    }
}

pub(super) struct Parity {
    decisions: Vec<Decision>,
    solution: Solution,
    cells: Vec<Option<usize>>,
    edges: Vec<Option<usize>>,
}
impl Parity {
    pub(super) fn new(a: &AnswerMethods<'_>, g: &Graph) -> Option<Self> {
        let mut decisions = Vec::new();
        let mut cells = vec![None; g.playable.len()];
        let mut edges = vec![None; g.edges.len()];
        for (i, e) in g.edges.iter().enumerate() {
            if !e.line {
                edges[i] = Some(decisions.len());
                decisions.push(Decision::Edge {
                    pair: g.endpoints(i),
                    line: true,
                });
            }
        }
        for p in positions(a.board) {
            if undecided(a, p) {
                cells[g.index(p)] = Some(decisions.len());
                decisions.push(Decision::Cell { p, black: true });
            }
        }
        let mut equations = Vec::new();
        for (i, &active) in g.playable.iter().enumerate() {
            if !active {
                continue;
            }
            let vars: Vec<_> = g.adj[i].iter().filter_map(|&(_, e)| edges[e]).collect();
            let lines = g.adj[i].iter().filter(|&&(_, e)| g.edges[e].line).count();
            if let Some(b) = cells[i] {
                if vars.len() == 2 && lines == 0 {
                    for &v in &vars {
                        equations.push((vec![v, b], true));
                    }
                }
            }
            equations.push((vars, lines % 2 != 0));
        }
        for p in positions(a.board) {
            let clue = a.board.at(p);
            if clue.qnum < 0 || clue.qdir <= 0 {
                continue;
            }
            let delta = DIRS[clue.qdir as usize];
            let mut q = add(p, delta);
            let mut rhs = clue.qnum % 2 != 0;
            let mut vars = Vec::new();
            while a.board.in_board(q) {
                if a.has_black_cell(q) {
                    rhs = !rhs;
                }
                if let Some(v) = cells[g.index(q)] {
                    vars.push(v);
                }
                q = add(q, delta);
            }
            equations.push((vars, rhs));
        }
        for [p, q] in black_pairs(a) {
            let (i, j) = (g.index(p), g.index(q));
            equations.push((vec![cells[i]?, cells[j]?], true));
            if let Some(&(_, e)) = g.adj[i].iter().find(|&&(v, _)| v == j) {
                equations.push((edges[e].into_iter().collect(), g.edges[e].line));
            }
        }
        for relation in &a.answer.human_parity_relations {
            let mut rhs = true;
            let mut vars = Vec::new();
            for &[p, q] in relation {
                if a.is_line_connection(p, q) {
                    rhs = !rhs;
                } else if let Some(&(_, e)) =
                    g.adj[g.index(p)].iter().find(|&&(v, _)| v == g.index(q))
                {
                    if let Some(v) = edges[e] {
                        vars.push(v);
                    }
                }
            }
            equations.push((vars, rhs));
        }
        let solution = Solution::new(decisions.len(), equations)?;
        Some(Self {
            decisions,
            solution,
            cells,
            edges,
        })
    }

    // E3 uses the exact affine signatures from this unchanged main-board
    // pass; it need not solve the same linear system for each local pattern.
    pub(super) fn allows(&self, g: &Graph, assumptions: &[Decision]) -> bool {
        let mut assigned = Vec::new();
        for &decision in assumptions {
            let (variable, value) = match decision {
                Decision::Cell { p, black } => (self.cells[g.index(p)], black),
                Decision::Edge { pair: [p, q], line } => {
                    let e = g.adj[g.index(p)]
                        .iter()
                        .find(|&&(v, _)| v == g.index(q))
                        .map(|&(_, e)| e);
                    (e.and_then(|e| self.edges[e]), line)
                }
            };
            if let Some(i) = variable {
                if self.solution.fixed(i).is_some_and(|v| v != value)
                    || assigned
                        .iter()
                        .any(|&(j, v)| self.solution.relation(i, j).is_some_and(|r| r != value ^ v))
                {
                    return false;
                }
                assigned.push((i, value));
            }
        }
        true
    }

    pub(super) fn deduce(&self, a: &mut AnswerMethods<'_>, g: &Graph) -> Status {
        let mut forced: Vec<_> = (0..self.decisions.len())
            .map(|i| self.solution.fixed(i))
            .collect();
        let mut conflict = false;
        let mut pair = |x: usize, y: usize, value: bool| {
            if self.solution.relation(x, y) == Some(false) {
                for i in [x, y] {
                    if forced[i].is_some_and(|v| v != value) {
                        conflict = true;
                    }
                    forced[i] = Some(value);
                }
            }
        };
        for (i, e) in g.edges.iter().enumerate() {
            if let Some(v) = self.edges[i] {
                for &end in &e.ends {
                    if let Some(b) = self.cells[end] {
                        pair(v, b, false);
                    }
                }
            }
        }
        for p in positions(a.board) {
            let i = g.index(p);
            if let Some(b) = self.cells[i] {
                for delta in [Position { x: 1, y: 0 }, Position { x: 0, y: 1 }] {
                    let q = add(p, delta);
                    if a.board.in_board(q) {
                        if let Some(c) = self.cells[g.index(q)] {
                            pair(b, c, false);
                        }
                    }
                }
            } else if g.playable[i]
                && white(a, p)
                && g.adj[i].len() == 3
                && g.adj[i].iter().all(|&(_, e)| self.edges[e].is_some())
            {
                let v: Vec<_> = g.adj[i]
                    .iter()
                    .filter_map(|&(_, e)| self.edges[e])
                    .collect();
                pair(v[0], v[1], true);
                pair(v[0], v[2], true);
                pair(v[1], v[2], true);
            }
        }
        for [p, q] in black_pairs(a) {
            for &(_, e) in &g.adj[g.index(p)] {
                for &(_, f) in &g.adj[g.index(q)] {
                    if e != f {
                        if let (Some(x), Some(y)) = (self.edges[e], self.edges[f]) {
                            pair(x, y, false);
                        }
                    }
                }
            }
        }
        if conflict {
            return Status::Broken;
        }
        let decisions: Vec<_> = forced
            .into_iter()
            .zip(&self.decisions)
            .filter_map(|(v, &decision)| v.map(|v| if v { decision } else { decision.opposite() }))
            .collect();
        if cases::commit(a, &decisions, SIMULTANEOUS_PARITY) != 0 {
            Status::Advanced
        } else {
            Status::Stopped
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/human/parity.rs"]
mod tests;
