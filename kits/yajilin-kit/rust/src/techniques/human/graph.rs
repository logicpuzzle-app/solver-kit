//! Cuts in the graph of possible loop edges.
use super::{
    arrows::{direction_bit, Exclusions},
    positions, undecided, white,
};
use crate::answer_methods::AnswerMethods;
use crate::position::{add, around, Position};
use crate::reasons::{CHECKERBOARD, DISCONNECTION_WHITE, GENERAL_PARITY, GLOBAL_SMALL_LOOP};
use crate::status::Status;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) ends: [usize; 2],
    pub(super) line: bool,
}

pub(super) struct Graph {
    cols: usize,
    pub(super) playable: Vec<bool>,
    pub(super) edges: Vec<Edge>,
    pub(super) adj: Vec<Vec<(usize, usize)>>,
}

impl Graph {
    pub(super) fn new(a: &AnswerMethods<'_>) -> Self {
        let snapshot = Exclusions::new(a);
        let mut graph = Self {
            cols: a.board.cols as usize,
            playable: snapshot.active.clone(),
            edges: Vec::new(),
            adj: vec![Vec::new(); a.board.cell.len()],
        };
        for p in positions(a.board) {
            for d in [Position { x: 1, y: 0 }, Position { x: 0, y: 1 }] {
                let q = add(p, d);
                if snapshot.exits(p) & direction_bit(p, q) != 0 {
                    let ends = [graph.index(p), graph.index(q)];
                    let line = snapshot.line_between(p, q);
                    let i = graph.edges.len();
                    graph.edges.push(Edge { ends, line });
                    graph.adj[ends[0]].push((ends[1], i));
                    graph.adj[ends[1]].push((ends[0], i));
                }
            }
        }
        graph
    }

    pub(super) fn index(&self, p: Position) -> usize {
        p.y as usize * self.cols + p.x as usize
    }

    pub(super) fn position(&self, i: usize) -> Position {
        Position {
            x: (i % self.cols) as i32,
            y: (i / self.cols) as i32,
        }
    }

    pub(super) fn endpoints(&self, edge: usize) -> [Position; 2] {
        self.edges[edge].ends.map(|i| self.position(i))
    }
}

// Depth-first forest, including isolated playable vertices. Low-link values
// identify bridges without enumerating arbitrary subsets of cells.
struct Forest {
    tin: Vec<usize>,
    low: Vec<usize>,
    tout: Vec<usize>,
    parent_edge: Vec<Option<usize>>,
    order: Vec<usize>,
    roots: Vec<usize>,
    bridges: Vec<(usize, usize)>,
}

impl Forest {
    fn new(g: &Graph, unknown_only: bool, skip: Option<usize>) -> Self {
        let n = g.playable.len();
        let mut forest = Self {
            tin: vec![usize::MAX; n],
            low: vec![usize::MAX; n],
            tout: vec![0; n],
            parent_edge: vec![None; n],
            order: Vec::new(),
            roots: Vec::new(),
            bridges: Vec::new(),
        };
        for (v, &active) in g.playable.iter().enumerate() {
            if active && forest.tin[v] == usize::MAX {
                forest.roots.push(v);
                forest.visit(g, v, unknown_only, skip);
            }
        }
        forest
    }

    fn visit(&mut self, g: &Graph, v: usize, unknown_only: bool, skip: Option<usize>) {
        self.tin[v] = self.order.len();
        self.low[v] = self.tin[v];
        self.order.push(v);
        for &(w, e) in &g.adj[v] {
            if Some(e) == self.parent_edge[v]
                || Some(e) == skip
                || (unknown_only && g.edges[e].line)
            {
                continue;
            }
            if self.tin[w] == usize::MAX {
                self.parent_edge[w] = Some(e);
                self.visit(g, w, unknown_only, skip);
                self.low[v] = self.low[v].min(self.low[w]);
                if self.low[w] > self.tin[v] {
                    self.bridges.push((e, w));
                }
            } else {
                self.low[v] = self.low[v].min(self.tin[w]);
            }
        }
        self.tout[v] = self.order.len();
    }

    fn contains(&self, root: usize, v: usize) -> bool {
        (self.tin[root]..self.tout[root]).contains(&self.tin[v])
    }
}

pub(super) fn set_edge(
    a: &mut AnswerMethods<'_>,
    pair: [Position; 2],
    line: bool,
    reason: &'static str,
) {
    if line {
        a.add_line(&pair, reason);
    } else {
        a.set_line_bar(pair[0], pair[1]);
        if let Some(recorder) = &mut a.recorder {
            recorder.add("bar", pair.to_vec(), reason);
        }
    }
}

fn parity(a: &mut AnswerMethods<'_>, graph: &Graph, forest: &Forest) -> Status {
    let mut odd = vec![false; graph.playable.len()];
    for edge in &graph.edges {
        if edge.line {
            for v in edge.ends {
                odd[v] ^= true;
            }
        }
    }
    // The internal fixed lines contribute twice and cancel. The parity sum
    // over a subtree is precisely the parity of fixed lines in its cut.
    for &v in forest.order.iter().rev() {
        if let Some(e) = forest.parent_edge[v] {
            let [x, y] = graph.edges[e].ends;
            let parent = if x == v { y } else { x };
            odd[parent] ^= odd[v];
        }
    }
    if forest.roots.iter().any(|&v| odd[v]) {
        return Status::Broken;
    }
    for &(e, child) in &forest.bridges {
        set_edge(a, graph.endpoints(e), odd[child], GENERAL_PARITY);
    }
    if forest.bridges.is_empty() {
        Status::Stopped
    } else {
        Status::Advanced
    }
}

// A side must contain the loop if it has a known white cell or two
// orthogonally adjacent playable cells, even when their connecting edge is barred.
fn required_sides(a: &AnswerMethods<'_>, g: &Graph, inside: impl Fn(usize) -> bool) -> bool {
    let mut required = [false; 2];
    for (v, &active) in g.playable.iter().enumerate() {
        if !active {
            continue;
        }
        let side = usize::from(inside(v));
        if required[side] {
            continue;
        }
        let p = g.position(v);
        required[side] = white(a, p)
            || around(p).iter().any(|(q, _)| {
                a.board.in_board(*q) && g.playable[g.index(*q)] && inside(g.index(*q)) == inside(v)
            });
        if required[0] && required[1] {
            return true;
        }
    }
    false
}

// Fundamental cycles form a basis of all cycles in an undirected graph.
// Two non-bridge edges are a two-edge cut iff they occur in exactly the
// same fundamental cycles: deleting the first makes the second a bridge.
// Use exact bitsets (not probabilistic hashes) to compare these memberships.
// This computes the same cuts as deleting each edge and finding bridges,
// without rebuilding the DFS forest for every deletion.
fn cycle_masks(g: &Graph, forest: &Forest) -> (Vec<Vec<u64>>, Vec<Option<usize>>) {
    let mut children = vec![None; g.edges.len()];
    for &v in &forest.order {
        if let Some(e) = forest.parent_edge[v] {
            children[e] = Some(v);
        }
    }
    let chords: Vec<_> = children
        .iter()
        .enumerate()
        .filter_map(|(e, v)| v.is_none().then_some(e))
        .collect();
    let words = chords.len().div_ceil(64);
    let mut masks = vec![vec![0u64; words]; g.edges.len()];
    let mut ends = vec![vec![0u64; words]; g.playable.len()];
    for (i, e) in chords.into_iter().enumerate() {
        let word = i / 64;
        let bit = 1u64 << (i % 64);
        masks[e][word] = bit;
        for v in g.edges[e].ends {
            ends[v][word] ^= bit;
        }
    }
    for &v in forest.order.iter().rev() {
        if let Some(e) = forest.parent_edge[v] {
            let [x, y] = g.edges[e].ends;
            let parent = if x == v { y } else { x };
            masks[e].copy_from_slice(&ends[v]);
            for (to, from) in ends[parent].iter_mut().zip(&masks[e]) {
                *to ^= *from;
            }
        }
    }
    (masks, children)
}

fn global_loop(a: &mut AnswerMethods<'_>, g: &Graph, forest: &Forest) -> Status {
    let (masks, children) = cycle_masks(g, forest);
    // C2 gives a deduction only when no fixed line crosses the cut, so
    // two-edge cuts of G consisting of unknown edges are exactly enough.
    let mut groups: HashMap<&[u64], Vec<usize>> = HashMap::new();
    for (e, edge) in g.edges.iter().enumerate() {
        if !edge.line && masks[e].iter().any(|&word| word != 0) {
            groups.entry(&masks[e]).or_default().push(e);
        }
    }
    for (e, edge) in g.edges.iter().enumerate() {
        if edge.line {
            continue;
        }
        let Some(group) = groups.get(masks[e].as_slice()) else {
            continue;
        };
        for &f in group {
            if f <= e {
                continue;
            }
            // One tree edge gives its subtree cut; two tree edges give
            // the symmetric difference of their subtree cuts. Equal
            // masks cancel all other crossing edges.
            let inside = |v| {
                children[e].is_some_and(|c| forest.contains(c, v))
                    ^ children[f].is_some_and(|c| forest.contains(c, v))
            };
            if required_sides(a, g, inside) {
                set_edge(a, g.endpoints(e), true, GLOBAL_SMALL_LOOP);
                set_edge(a, g.endpoints(f), true, GLOBAL_SMALL_LOOP);
                return Status::Advanced;
            }
        }
    }
    Status::Stopped
}

fn articulation_white(a: &mut AnswerMethods<'_>, g: &Graph, forest: &Forest) -> Status {
    let mut separating_children = vec![0; g.playable.len()];
    for &v in &forest.order {
        if let Some(e) = forest.parent_edge[v] {
            let [x, y] = g.edges[e].ends;
            let parent = if x == v { y } else { x };
            if forest.low[v] >= forest.tin[parent] {
                separating_children[parent] += 1;
            }
        }
    }
    for &v in &forest.order {
        let p = g.position(v);
        // A DFS root needs at least two children; a non-root needs one
        // separating child and has a remaining parent component.
        let minimum = if forest.parent_edge[v].is_none() {
            2
        } else {
            1
        };
        if !undecided(a, p) || separating_children[v] < minimum {
            continue;
        }
        let mut components = vec![usize::MAX; g.playable.len()];
        let mut count = 0;
        for &root in &forest.order {
            if root == v || components[root] != usize::MAX {
                continue;
            }
            components[root] = count;
            let mut stack = vec![root];
            while let Some(w) = stack.pop() {
                for &(next, _) in &g.adj[w] {
                    if next != v && components[next] == usize::MAX {
                        components[next] = count;
                        stack.push(next);
                    }
                }
            }
            count += 1;
        }
        let mut required = vec![false; count];
        for &w in &forest.order {
            if w == v {
                continue;
            }
            let component = components[w];
            let q = g.position(w);
            required[component] |= white(a, q)
                || around(q).iter().any(|(next, _)| {
                    a.board.in_board(*next) && components[g.index(*next)] == component
                });
        }
        if required.iter().filter(|&&r| r).count() >= 2 {
            // A black articulation cell would leave mandatory loop vertices
            // in different components of the possible-edge graph.
            a.add_white_cell(p, DISCONNECTION_WHITE);
            return Status::Advanced;
        }
    }
    Status::Stopped
}

fn color(p: Position) -> usize {
    ((p.x + p.y) & 1) as usize
}

fn checkerboard(a: &mut AnswerMethods<'_>, g: &Graph, forest: &Forest) -> Status {
    let n = g.playable.len();
    let mut component = vec![usize::MAX; n];
    let mut difference = vec![0i32; forest.roots.len()];
    let mut outgoing = vec![0i32; forest.roots.len()];
    let sign = |v| if color(g.position(v)) == 0 { 1 } else { -1 };
    for (i, &root) in forest.roots.iter().enumerate() {
        for &v in &forest.order[forest.tin[root]..forest.tout[root]] {
            component[v] = i;
            difference[i] += sign(v);
        }
    }
    for edge in &g.edges {
        let [v, w] = edge.ends;
        if edge.line && component[v] != component[w] {
            outgoing[component[v]] += sign(v);
            outgoing[component[w]] += sign(w);
        }
    }
    let mut used = vec![false; n];
    let mut lower = vec![0i32; forest.roots.len()];
    let mut upper = vec![0i32; forest.roots.len()];
    for (pairs, delta) in [
        (&a.black_candidates_horizontal, Position { x: 1, y: 0 }),
        (&a.black_candidates_vertical, Position { x: 0, y: 1 }),
    ] {
        for id in pairs.iter() {
            let p = Position {
                x: (id & 0xffff) as i32,
                y: (id >> 16) as i32,
            };
            let q = add(p, delta);
            if !undecided(a, p) || !undecided(a, q) {
                continue;
            }
            let (v, w) = (g.index(p), g.index(q));
            if used[v] || used[w] || component[v] != component[w] {
                continue;
            }
            used[v] = true;
            used[w] = true;
            // Exactly one of these opposite-color cells is black.
            lower[component[v]] -= 1;
            upper[component[v]] += 1;
        }
    }
    for &v in &forest.order {
        if !used[v] && undecided(a, g.position(v)) {
            if sign(v) == 1 {
                upper[component[v]] += 1;
            } else {
                lower[component[v]] -= 1;
            }
        }
    }
    for (i, &root) in forest.roots.iter().enumerate() {
        // 2 W0 - out0 = 2 W1 - out1, so the remaining black
        // difference is P0 - P1 - (out0-out1)/2. G excludes known blacks.
        if outgoing[i] % 2 != 0 {
            return Status::Broken;
        }
        let target = difference[i] - outgoing[i] / 2;
        if target < lower[i] || target > upper[i] {
            return Status::Broken;
        }
        if target != lower[i] && target != upper[i] {
            continue;
        }
        let mut changed = false;
        for &v in &forest.order[forest.tin[root]..forest.tout[root]] {
            let p = g.position(v);
            if undecided(a, p) {
                if (target == upper[i]) == (color(p) == 0) {
                    changed |= a.add_black_cell(p, CHECKERBOARD);
                } else {
                    changed |= a.add_white_cell(p, CHECKERBOARD);
                }
            }
        }
        if changed {
            return Status::Advanced;
        }
    }
    Status::Stopped
}

// All four graph techniques use the same immutable open-edge snapshot.
// A method that advances immediately restarts the cascade. If it stops,
// the graph and its forests remain valid for the next method.
pub(super) struct Analysis {
    pub(super) graph: Graph,
    unknown: Forest,
    open: Forest,
}
impl Analysis {
    pub(super) fn new(a: &AnswerMethods<'_>) -> Self {
        let graph = Graph::new(a);
        let unknown = Forest::new(&graph, true, None);
        let open = Forest::new(&graph, false, None);
        Self {
            graph,
            unknown,
            open,
        }
    }
    pub(super) fn parity(&self, a: &mut AnswerMethods<'_>) -> Status {
        parity(a, &self.graph, &self.unknown)
    }
    pub(super) fn global_loop(&self, a: &mut AnswerMethods<'_>) -> Status {
        global_loop(a, &self.graph, &self.open)
    }
    pub(super) fn articulation_white(&self, a: &mut AnswerMethods<'_>) -> Status {
        articulation_white(a, &self.graph, &self.open)
    }
    pub(super) fn checkerboard(&self, a: &mut AnswerMethods<'_>) -> Status {
        checkerboard(a, &self.graph, &self.unknown)
    }
}

#[cfg(test)]
#[path = "../../../tests/human/graph.rs"]
mod tests;
