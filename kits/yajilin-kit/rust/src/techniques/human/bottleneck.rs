//! Vertex cuts after contracting disjoint exactly-one-black pairs.
use super::{
    arrows::open,
    cases::{self, Decision},
    graph::Graph,
    parity::black_pairs,
    positions, undecided, white,
};
use crate::{
    answer_methods::AnswerMethods,
    position::{around, Position},
    reasons::BOTTLENECK,
    status::Status,
};

const MISSING: usize = usize::MAX;

struct Contracted {
    representative: Vec<usize>,
    active: Vec<bool>,
    mandatory: Vec<bool>,
    adj: Vec<Vec<(usize, usize)>>,
    physical: Vec<(usize, usize)>,
}

impl Contracted {
    fn new(a: &AnswerMethods<'_>, g: &Graph) -> Self {
        let n = g.playable.len();
        let mut h = Self {
            representative: (0..n).collect(),
            active: g.playable.clone(),
            mandatory: vec![false; n],
            adj: vec![Vec::new(); n],
            physical: Vec::new(),
        };
        let mut paired = vec![false; n];
        for [p, q] in black_pairs(a) {
            let (u, v) = (g.index(p), g.index(q));
            if !paired[u] && !paired[v] {
                paired[u] = true;
                paired[v] = true;
                h.representative[v] = u;
                h.active[v] = false;
                h.mandatory[u] = true;
            }
        }
        for p in positions(a.board) {
            let i = g.index(p);
            if !g.playable[i] {
                continue;
            }
            let u = h.representative[i];
            h.mandatory[u] |= white(a, p);
            for (q, _) in around(p) {
                if a.board.in_board(q) && g.playable[g.index(q)] && i < g.index(q) {
                    let v = h.representative[g.index(q)];
                    if u != v {
                        h.physical.push((u, v));
                    }
                }
            }
        }
        for (e, edge) in g.edges.iter().enumerate() {
            let [u, v] = edge.ends.map(|i| h.representative[i]);
            if u != v {
                h.adj[u].push((v, e));
                h.adj[v].push((u, e));
            }
        }
        h
    }

    fn components(&self, u: usize, v: usize) -> Components {
        let n = self.active.len();
        let mut result = Components {
            labels: vec![MISSING; n],
            required: Vec::new(),
        };
        let mut stack = Vec::new();
        for start in 0..n {
            if !self.active[start] || start == u || start == v || result.labels[start] != MISSING {
                continue;
            }
            let label = result.required.len();
            result.required.push(false);
            result.labels[start] = label;
            stack.push(start);
            while let Some(i) = stack.pop() {
                result.required[label] |= self.mandatory[i];
                for &(j, _) in &self.adj[i] {
                    if j != u && j != v && result.labels[j] == MISSING {
                        result.labels[j] = label;
                        stack.push(j);
                    }
                }
            }
        }
        // A pair of physically adjacent cells cannot both be black, even
        // when their common edge is barred. Both must belong to this component.
        for &(i, j) in &self.physical {
            let label = result.labels[i];
            if label != MISSING && label == result.labels[j] {
                result.required[label] = true;
            }
        }
        result
    }

    fn articulations(&self, skip: usize) -> Articulations {
        let n = self.active.len();
        let mut dfs = Articulations {
            tin: vec![MISSING; n],
            low: vec![0; n],
            tout: vec![0; n],
            parent: vec![MISSING; n],
            cuts: vec![false; n],
            time: 0,
        };
        for i in 0..n {
            if self.active[i] && i != skip && dfs.tin[i] == MISSING {
                dfs.visit(self, i, skip, MISSING);
            }
        }
        dfs
    }
}

struct Components {
    labels: Vec<usize>,
    required: Vec<bool>,
}
impl Components {
    fn must_visit(&self) -> Vec<usize> {
        self.required
            .iter()
            .enumerate()
            .filter_map(|(i, &required)| required.then_some(i))
            .collect()
    }
}

struct Articulations {
    tin: Vec<usize>,
    low: Vec<usize>,
    tout: Vec<usize>,
    parent: Vec<usize>,
    cuts: Vec<bool>,
    time: usize,
}
impl Articulations {
    fn visit(&mut self, h: &Contracted, u: usize, skip: usize, incoming: usize) {
        self.tin[u] = self.time;
        self.low[u] = self.time;
        self.time += 1;
        let mut children = 0;
        for &(v, e) in &h.adj[u] {
            if v == skip || e == incoming {
                continue;
            }
            if self.tin[v] == MISSING {
                children += 1;
                self.parent[v] = u;
                self.visit(h, v, skip, e);
                self.low[u] = self.low[u].min(self.low[v]);
                if incoming != MISSING && self.low[v] >= self.tin[u] {
                    self.cuts[u] = true;
                }
            } else {
                self.low[u] = self.low[u].min(self.tin[v]);
            }
        }
        if incoming == MISSING && children > 1 {
            self.cuts[u] = true;
        }
        self.tout[u] = self.time;
    }

    fn vertices(&self) -> impl Iterator<Item = usize> + '_ {
        self.cuts
            .iter()
            .enumerate()
            .filter_map(|(i, &cut)| cut.then_some(i))
    }

    // If H is connected and both cut vertices already have two fixed lines,
    // every remaining component touches a fixed line and is mandatory. The
    // one-vertex checks ensure H-u is connected. In that case the DFS child
    // intervals give all component labels without a second graph traversal.
    fn fixed_cut(&self, h: &Contracted, u: usize, v: usize) -> Status {
        if h.adj[u].iter().any(|&(w, _)| w == v) {
            return Status::Broken;
        }
        let separating: Vec<_> = h.adj[v]
            .iter()
            .filter_map(|&(w, _)| (self.parent[w] == v && self.low[w] >= self.tin[v]).then_some(w))
            .collect();
        let parts = separating.len() + usize::from(self.parent[v] != MISSING);
        if parts >= 3 {
            return Status::Broken;
        }
        let label = |w: usize| {
            separating
                .iter()
                .position(|&c| (self.tin[c]..self.tout[c]).contains(&self.tin[w]))
                .unwrap_or(separating.len())
        };
        for gate in [u, v] {
            if label(h.adj[gate][0].0) == label(h.adj[gate][1].0) {
                return Status::Broken;
            }
        }
        Status::Stopped
    }
}

// The stored equation is exactly one, which is stronger than its GF(2)
// projection. Retain it even when the original cut ceases to be visible.
fn one_crossing(
    a: &AnswerMethods<'_>,
    edges: &[[Position; 2]],
    decisions: &mut Vec<Decision>,
) -> Status {
    let mut lines = 0;
    let mut unknown = Vec::new();
    for &pair in edges {
        if a.is_line_connection(pair[0], pair[1]) {
            lines += 1;
        } else if open(a, pair[0], pair[1]) {
            unknown.push(pair);
        }
    }
    if lines > 1 || (lines == 0 && unknown.is_empty()) {
        return Status::Broken;
    }
    if lines == 1 || unknown.len() == 1 {
        decisions.extend(unknown.into_iter().map(|pair| Decision::Edge {
            pair,
            line: lines == 0,
        }));
    }
    Status::Stopped
}

fn apply_cut(
    a: &mut AnswerMethods<'_>,
    g: &Graph,
    h: &Contracted,
    cut: [usize; 2],
    components: &Components,
    must: &[usize],
) -> Status {
    let mut decisions = Vec::new();
    let mut relations = Vec::new();
    for &u in &cut {
        if !h.mandatory[u] && undecided(a, g.position(u)) {
            decisions.push(Decision::Cell {
                p: g.position(u),
                black: false,
            });
        }
        for &label in must {
            let mut edges: Vec<_> = h.adj[u]
                .iter()
                .filter_map(|&(v, e)| (components.labels[v] == label).then_some(e))
                .collect();
            edges.sort_unstable();
            let edges: Vec<_> = edges.into_iter().map(|e| g.endpoints(e)).collect();
            if one_crossing(a, &edges, &mut decisions) == Status::Broken {
                return Status::Broken;
            }
            if edges.len() >= 2
                && edges
                    .iter()
                    .all(|pair| !a.is_line_connection(pair[0], pair[1]))
                && !a.answer.human_parity_relations.contains(&edges)
            {
                relations.push(edges);
            }
        }
        for &(v, e) in &h.adj[u] {
            if !must.contains(&components.labels[v]) {
                if g.edges[e].line {
                    return Status::Broken;
                }
                decisions.push(Decision::Edge {
                    pair: g.endpoints(e),
                    line: false,
                });
            }
        }
    }
    for (i, &active) in g.playable.iter().enumerate() {
        if !active {
            continue;
        }
        let u = h.representative[i];
        if !cut.contains(&u) && !must.contains(&components.labels[u]) {
            decisions.push(Decision::Cell {
                p: g.position(i),
                black: true,
            });
        }
    }
    let mut changed = cases::commit(a, &decisions, BOTTLENECK) != 0;
    for relation in relations {
        if !a.answer.human_parity_relations.contains(&relation) {
            a.answer.human_parity_relations.push(relation);
            changed = true;
        }
    }
    if changed {
        Status::Advanced
    } else {
        Status::Stopped
    }
}

pub(super) fn deduce(a: &mut AnswerMethods<'_>, g: &Graph) -> Status {
    let mut decisions = Vec::new();
    for relation in &a.answer.human_parity_relations {
        if one_crossing(a, relation, &mut decisions) == Status::Broken {
            return Status::Broken;
        }
    }
    if cases::commit(a, &decisions, BOTTLENECK) != 0 {
        return Status::Advanced;
    }
    let h = Contracted::new(a, g);
    let initial = h.components(MISSING, MISSING);
    if initial.must_visit().len() >= 2 {
        return Status::Broken;
    }
    let connected = initial.required.len() == 1;
    let fixed: Vec<_> = h
        .adj
        .iter()
        .map(|edges| edges.len() == 2 && edges.iter().all(|&(_, e)| g.edges[e].line))
        .collect();
    let articulation = h.articulations(MISSING);
    for u in articulation.vertices() {
        if h.components(u, MISSING).must_visit().len() >= 2 {
            return Status::Broken;
        }
    }
    for u in 0..h.active.len() {
        if !h.active[u] {
            continue;
        }
        // If deleting v does not split a component of H-u, it cannot
        // create another required component. Only articulation points matter.
        let forest = h.articulations(u);
        for v in forest.vertices() {
            if v <= u && !articulation.cuts[v] {
                continue;
            }
            if connected && fixed[u] && fixed[v] {
                let status = forest.fixed_cut(&h, u, v);
                if status != Status::Stopped {
                    return status;
                }
                continue;
            }
            let components = h.components(u, v);
            let must = components.must_visit();
            if must.len() >= 3 {
                return Status::Broken;
            }
            if must.len() == 2 {
                let status = apply_cut(a, g, &h, [u, v], &components, &must);
                if status != Status::Stopped {
                    return status;
                }
            }
        }
    }
    Status::Stopped
}

#[cfg(test)]
#[path = "../../../tests/human/bottleneck.rs"]
mod tests;
