//! Independent finite-domain search. Each local rule is compiled into a
//! relation; bitsets of surviving tuples are propagated through shared cells.
use crate::{check_solution, Clue, Puzzle};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<bool>>,
    pub exhausted: bool,
}

const W: u8 = 1;
const B: u8 = 2;
const ANY: u8 = W | B;

struct Relation {
    // For each position, the sets of tuples supporting white and black.
    supports: Vec<(usize, [u32; 2])>,
    all: u32,
}

impl Relation {
    fn new(cells: &[usize], tuples: &[Vec<u8>]) -> Self {
        assert!(tuples.len() <= 32);
        let supports = cells
            .iter()
            .enumerate()
            .map(|(pos, &cell)| {
                let mut masks = [0; 2];
                for (t, tuple) in tuples.iter().enumerate() {
                    for (k, color) in [W, B].into_iter().enumerate() {
                        if tuple[pos] & color != 0 {
                            masks[k] |= 1 << t;
                        }
                    }
                }
                (cell, masks)
            })
            .collect();
        Self {
            supports,
            all: u32::MAX.checked_shr(32 - tuples.len() as u32).unwrap_or(0),
        }
    }
}

struct Model<'a> {
    p: &'a Puzzle,
    relations: Vec<Relation>,
    incidence: Vec<Vec<(usize, [u32; 2])>>,
    adjacent: Vec<Vec<usize>>,
}

impl<'a> Model<'a> {
    fn new(p: &'a Puzzle) -> Self {
        let mut model = Self {
            p,
            relations: Vec::new(),
            incidence: vec![Vec::new(); p.len()],
            adjacent: vec![Vec::new(); p.len()],
        };
        let (w, h) = (p.w(), p.h());
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let adjacent = &mut model.adjacent[i];
                if x > 0 {
                    adjacent.push(i - 1);
                }
                if x + 1 < w {
                    adjacent.push(i + 1);
                }
                if y > 0 {
                    adjacent.push(i - w);
                }
                if y + 1 < h {
                    adjacent.push(i + w);
                }
            }
        }
        let has_circle = p.clues().iter().any(|&c| c != Clue::None);
        for i in 0..p.len() {
            let mut cells = vec![i];
            cells.extend(&model.adjacent[i]);
            let mut tuples = Vec::new();
            for mask in 0..1usize << cells.len() {
                let black = mask & 1 != 0;
                let degree = cells.len() - 1 - (mask >> 1).count_ones() as usize;
                let valid = match p.clues()[i] {
                    Clue::None => black || (degree != 1 && (!has_circle || degree >= 2)),
                    _ => !black && degree == 1,
                };
                if valid {
                    tuples.push(
                        (0..cells.len())
                            .map(|k| if mask & (1 << k) == 0 { W } else { B })
                            .collect(),
                    );
                }
            }
            model.add(Relation::new(&cells, &tuples));
            if let Clue::Number(n) = p.clues()[i] {
                model.add(Self::sight_relation(p, i, n));
            }
            if i % w + 1 < w && i / w + 1 < h {
                let cells = [i, i + 1, i + w, i + w + 1];
                let tuples: Vec<_> = (1..15)
                    .map(|m| {
                        (0..4)
                            .map(|k| if m & (1 << k) == 0 { W } else { B })
                            .collect()
                    })
                    .collect();
                model.add(Relation::new(&cells, &tuples));
            }
        }
        model
    }

    fn add(&mut self, relation: Relation) {
        let idx = self.relations.len();
        for &(cell, masks) in &relation.supports {
            self.incidence[cell].push((idx, masks));
        }
        self.relations.push(relation);
    }

    fn sight_relation(p: &Puzzle, i: usize, n: u16) -> Relation {
        let (w, h) = (p.w(), p.h());
        let (x, y) = (i % w, i / w);
        let lines: [Vec<usize>; 4] = [
            (0..x).rev().map(|a| y * w + a).collect(),
            (x + 1..w).map(|a| y * w + a).collect(),
            (0..y).rev().map(|b| b * w + x).collect(),
            (y + 1..h).map(|b| b * w + x).collect(),
        ];
        let length = usize::from(n);
        let cells: Vec<_> = lines
            .iter()
            .flat_map(|line| line.iter().take(length.max(1)).copied())
            .collect();
        let mut tuples = Vec::new();
        if length >= 2 {
            for (d, line) in lines.iter().enumerate() {
                if line.len() < length - 1 {
                    continue;
                }
                let tuple = lines
                    .iter()
                    .enumerate()
                    .flat_map(|(k, l)| {
                        (0..l.len().min(length)).map(move |pos| {
                            if d == k {
                                if pos < length - 1 {
                                    W
                                } else {
                                    B
                                }
                            } else if pos == 0 {
                                B
                            } else {
                                ANY
                            }
                        })
                    })
                    .collect();
                tuples.push(tuple);
            }
        }
        Relation::new(&cells, &tuples)
    }
}

#[derive(Clone)]
struct Domains {
    cells: Vec<u8>,
    tuples: Vec<u32>,
    remaining: usize,
}

impl Domains {
    fn restrict(&mut self, i: usize, color: u8, queue: &mut Vec<usize>) -> bool {
        if self.cells[i] == color {
            return true;
        }
        if self.cells[i] & color == 0 {
            return false;
        }
        self.cells[i] = color;
        self.remaining -= 1;
        queue.push(i);
        true
    }

    fn filter(&mut self, model: &Model<'_>, r: usize, mask: u32, queue: &mut Vec<usize>) -> bool {
        let live = self.tuples[r] & mask;
        if live == 0 {
            return false;
        }
        if live == self.tuples[r] {
            return true;
        }
        self.tuples[r] = live;
        self.support(model, r, queue)
    }

    fn support(&mut self, model: &Model<'_>, r: usize, queue: &mut Vec<usize>) -> bool {
        let live = self.tuples[r];
        if live == 0 {
            return false;
        }
        for &(i, [white, black]) in &model.relations[r].supports {
            if live & white == 0 && !self.restrict(i, B, queue)
                || live & black == 0 && !self.restrict(i, W, queue)
            {
                return false;
            }
        }
        true
    }

    fn propagate(&mut self, model: &Model<'_>, mut queue: Vec<usize>) -> bool {
        loop {
            while let Some(i) = queue.pop() {
                let k = usize::from(self.cells[i] == B);
                for &(r, masks) in &model.incidence[i] {
                    if !self.filter(model, r, masks[k], &mut queue) {
                        return false;
                    }
                }
            }
            if !self.cells.contains(&B) {
                if self.remaining == 0 {
                    return false;
                }
                if self.remaining == 1 {
                    let i = self.cells.iter().position(|&c| c == ANY).unwrap();
                    self.restrict(i, B, &mut queue);
                    continue;
                }
            }
            if !self.connect_white(model, &mut queue) {
                return false;
            }
            if queue.is_empty() {
                return true;
            }
        }
    }
    fn connect_white(&mut self, model: &Model<'_>, queue: &mut Vec<usize>) -> bool {
        let Some(root) = self.cells.iter().position(|&c| c == W) else {
            return true;
        };
        let mut graph = WhiteGraph {
            model,
            cells: &self.cells,
            order: vec![0; self.cells.len()],
            clock: 0,
            mandatory: Vec::new(),
        };
        let total = self.cells.iter().filter(|&&c| c == W).count();
        let (_, found) = graph.walk(root, usize::MAX, total);
        if found != total {
            return false;
        }
        let unreachable: Vec<_> = graph
            .order
            .iter()
            .enumerate()
            .filter_map(|(i, &o)| (o == 0 && self.cells[i] == ANY).then_some(i))
            .collect();
        let mandatory = graph.mandatory;
        for i in unreachable {
            if !self.restrict(i, B, queue) {
                return false;
            }
        }
        for i in mandatory {
            if !self.restrict(i, W, queue) {
                return false;
            }
        }
        true
    }
}

// Connectivity pruning in the independent search. Find separating vertices
// of the remaining domain graph, using subtree counts of white vertices.
struct WhiteGraph<'a, 'p> {
    model: &'a Model<'p>,
    cells: &'a [u8],
    order: Vec<usize>,
    clock: usize,
    mandatory: Vec<usize>,
}
impl WhiteGraph<'_, '_> {
    fn walk(&mut self, i: usize, parent: usize, total: usize) -> (usize, usize) {
        self.clock += 1;
        let rank = self.clock;
        self.order[i] = rank;
        let mut low = rank;
        let mut count = usize::from(self.cells[i] == W);
        for &j in &self.model.adjacent[i] {
            if self.cells[j] == B || j == parent {
                continue;
            }
            if self.order[j] != 0 {
                low = low.min(self.order[j]);
            } else {
                let (child_low, child_count) = self.walk(j, i, total);
                low = low.min(child_low);
                count += child_count;
                if child_low >= rank
                    && child_count > 0
                    && child_count < total
                    && self.cells[i] == ANY
                {
                    self.mandatory.push(i);
                }
            }
        }
        (low, count)
    }
}
struct Search<'a> {
    model: Model<'a>,
    result: Count,
    max: usize,
    nodes: u64,
    limit: u64,
}

impl Search<'_> {
    // Singleton consistency at the root: remove a colour whose domain
    // propagation has no support, and intersect assignments common to the
    // two surviving branches. Each probe consumes a search node.
    fn reduce_root(&mut self, state: &mut Domains) -> bool {
        'again: loop {
            if state.remaining == 0 {
                return true;
            }
            let mut candidates: Vec<_> = (0..state.cells.len())
                .filter(|&i| state.cells[i] == ANY)
                .collect();
            candidates.sort_by_key(|&i| std::cmp::Reverse(self.branch_score(state, i)));
            for i in candidates {
                if self.nodes.saturating_add(2) > self.limit {
                    return true;
                }
                self.nodes += 2;
                let mut a = state.clone();
                let mut b = state.clone();
                let mut qa = Vec::new();
                let mut qb = Vec::new();
                a.restrict(i, W, &mut qa);
                b.restrict(i, B, &mut qb);
                let white = a.propagate(&self.model, qa);
                let black = b.propagate(&self.model, qb);
                match (white, black) {
                    (false, false) => return false,
                    (true, false) => {
                        *state = a;
                        continue 'again;
                    }
                    (false, true) => {
                        *state = b;
                        continue 'again;
                    }
                    (true, true) => {
                        let mut queue = Vec::new();
                        for j in 0..state.cells.len() {
                            if a.cells[j] == b.cells[j] && state.cells[j] != a.cells[j] {
                                state.restrict(j, a.cells[j], &mut queue);
                            }
                        }
                        if !queue.is_empty() {
                            if !state.propagate(&self.model, queue) {
                                return false;
                            }
                            continue 'again;
                        }
                    }
                }
            }
            return true;
        }
    }

    fn branch_score(&self, state: &Domains, i: usize) -> (usize, std::cmp::Reverse<usize>) {
        let fixed = self.model.adjacent[i]
            .iter()
            .filter(|&&j| state.cells[j] != ANY)
            .count();
        let tight: usize = self.model.incidence[i]
            .iter()
            .map(|&(r, masks)| {
                let live = state.tuples[r];
                if live.count_ones() <= 4 && (live & masks[0]) != (live & masks[1]) {
                    self.model.relations[r].supports.len()
                } else {
                    0
                }
            })
            .sum();
        (fixed * 8 + tight, std::cmp::Reverse(i))
    }

    fn visit(&mut self, state: Domains, queue: Vec<usize>) {
        // Iterative DFS: each entry is an independent branch with its pending
        // assignments. No platform stack depth dependency for large boards.
        let mut stack = vec![(state, queue, 0)];
        while let Some((mut state, queue, depth)) = stack.pop() {
            if self.result.solutions >= self.max {
                return;
            }
            if self.nodes >= self.limit {
                self.result.exhausted = true;
                return;
            }
            self.nodes += 1;
            if !state.propagate(&self.model, queue) {
                continue;
            }
            if depth <= 1 && !self.reduce_root(&mut state) {
                continue;
            }
            if state.remaining == 0 {
                let black: Vec<_> = state.cells.iter().map(|&c| c == B).collect();
                if check_solution(self.model.p, &black).is_ok() {
                    self.result.solutions += 1;
                    if self.result.first.is_none() {
                        self.result.first = Some(black);
                    }
                }
                continue;
            }
            // Prefer cells constrained by known neighbours and tight
            // relations, in row order on ties.
            let i = (0..state.cells.len())
                .filter(|&i| state.cells[i] == ANY)
                .max_by_key(|&i| self.branch_score(&state, i))
                .unwrap();
            let mut other = state.clone();
            let mut pending = Vec::new();
            other.restrict(i, B, &mut pending);
            stack.push((other, pending, depth + 1));
            let mut pending = Vec::new();
            state.restrict(i, W, &mut pending);
            stack.push((state, pending, depth + 1));
        }
    }
}

pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let model = Model::new(p);
    let mut search = Search {
        result: Count {
            solutions: 0,
            first: None,
            exhausted: false,
        },
        max,
        nodes: 0,
        limit: node_limit,
        model,
    };
    if max == 0 {
        return search.result;
    }
    if node_limit == 0 {
        search.result.exhausted = true;
        return search.result;
    }
    let mut state = Domains {
        cells: vec![ANY; p.len()],
        tuples: search.model.relations.iter().map(|r| r.all).collect(),
        remaining: p.len(),
    };
    let mut queue = Vec::new();
    for r in 0..state.tuples.len() {
        if !state.support(&search.model, r, &mut queue) {
            return search.result;
        }
    }
    search.visit(state, queue);
    search.result
}
