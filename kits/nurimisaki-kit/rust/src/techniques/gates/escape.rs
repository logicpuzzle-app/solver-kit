//! Select only rooms constrained by a dead end. Dead ends affect ordering
//! and selection, never the validity of a solution.
use super::*;
use crate::techniques::trial::{gate_probe, gate_singles, Budget};
use crate::{Limits, Solved, State};
use serde::Serialize;

const MAX_EXITS: usize = 512;
const LENGTH: usize = 6;
const ESCAPE_LIMIT: u64 = 40_000_000;

/// All alternatives actually tried for an adopted step. Cell indices and
/// step indices start at zero. A true assumption denotes black.
#[derive(Serialize, Debug)]
pub struct ExitCase {
    pub assumed: Vec<(usize, bool)>,
    pub rejected: bool,
}
#[derive(Serialize, Debug)]
pub struct RoomRead {
    pub step: usize,
    pub optional: bool,
    pub alternatives: Vec<ExitCase>,
}
#[derive(Default, Serialize, Debug)]
pub struct GateReport {
    pub normal_work: u64,
    pub escape_work: u64,
    pub route_work: u64,
    pub escape_cutoff: bool,
    pub route_cutoff: bool,
    pub rooms: usize,
    pub reads: Vec<RoomRead>,
    pub probes: usize,
    pub fallback_rooms: usize,
}

struct Graph {
    map: Map,
    detail: Details,
    adj: Vec<Vec<(usize, usize)>>,
    turns: BTreeMap<(usize, usize), Vec<(usize, usize)>>,
}

impl Graph {
    fn new(g: &Geometry<'_>, cells: &[u8], budget: &mut Budget) -> Option<Self> {
        if !budget.charge(cells.len() as u64) {
            return None;
        }
        let mut detail = Details::default();
        let map = build_map(g, cells, Some(&mut detail));
        if map.terminals.is_empty() {
            return None;
        }
        let mut adj = vec![vec![]; map.count];
        for (i, r) in map.routes.iter().enumerate() {
            if gate_probe(g, cells, &r.marks, budget).is_some() {
                let [a, b] = r.rooms;
                adj[a].push((i, b));
                adj[b].push((i, a));
            }
            if budget.used == budget.limit {
                return None;
            }
        }
        let mut turns = BTreeMap::<_, Vec<_>>::new();
        for (v, edges) in adj.iter().enumerate() {
            if map.terminals.binary_search(&v).is_ok() {
                continue;
            }
            let port = |i: usize| detail.ports[i][usize::from(map.routes[i].rooms[0] != v)];
            for (k, &(i, a)) in edges.iter().enumerate() {
                for &(j, b) in &edges[..k] {
                    if !budget.charge(cells.len() as u64) {
                        return None;
                    }
                    let mut pair = map.routes[i].marks.clone();
                    pair.extend_from_slice(&map.routes[j].marks);
                    let Some(x) = gate_probe(g, cells, &pair, budget) else {
                        continue;
                    };
                    // Both ports must still connect inside the room after propagation.
                    let mut c = Components::new(2 * cells.len());
                    for &(u, w) in &detail.internal {
                        if x[u % cells.len()] != BLACK && x[w % cells.len()] != BLACK {
                            c.join(u, w);
                        }
                    }
                    if c.root(port(i)) == c.root(port(j)) {
                        turns.entry((v, i)).or_default().push((j, b));
                        turns.entry((v, j)).or_default().push((i, a));
                    }
                }
            }
        }
        (budget.used < budget.limit).then_some(Self {
            map,
            detail,
            adj,
            turns,
        })
    }

    // Try the last through-pair of a wide room before selecting its neighbours.
    // Only a contradiction rules out this turn in both directions.
    fn check_last_pairs(&mut self, g: &Geometry<'_>, cells: &[u8], budget: &mut Budget) {
        for v in 0..self.map.count {
            if self.required(v) || self.thin(v) {
                continue;
            }
            let onward = |e, u| self.required(u) || !self.next(u, e).is_empty();
            let mut pairs = self.adj[v].iter().flat_map(|&(i, a)| {
                self.next(v, i).iter().filter_map(move |&(j, b)| {
                    (i < j && onward(i, a) && onward(j, b)).then_some((i, j))
                })
            });
            let Some((i, j)) = pairs.next() else {
                continue;
            };
            if pairs.next().is_some() {
                continue;
            }
            let mut seeds = self.map.routes[i].marks.clone();
            seeds.extend_from_slice(&self.map.routes[j].marks);
            let result =
                gate_probe(g, cells, &seeds, budget).and_then(|x| gate_singles(g, x, budget));
            if budget.used == budget.limit {
                return;
            }
            if result.is_none() {
                for (a, b) in [(i, j), (j, i)] {
                    self.turns
                        .get_mut(&(v, a))
                        .unwrap()
                        .retain(|&(e, _)| e != b);
                }
            }
        }
    }
    fn required(&self, v: usize) -> bool {
        self.map.terminals.binary_search(&v).is_ok()
    }
    fn next(&self, v: usize, e: usize) -> &[(usize, usize)] {
        self.turns
            .get(&(v, e))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn thin(&self, v: usize) -> bool {
        !self.required(v) && self.detail.core[v].len() < 3
    }

    fn targets(&self, optional: bool) -> BTreeSet<usize> {
        let onward = |e, u| self.required(u) || !self.next(u, e).is_empty();
        let dead: BTreeSet<_> = (0..self.map.count)
            .filter(|&v| {
                !self.required(v)
                    && (!optional || !self.thin(v))
                    && !self.adj[v].iter().any(|&(i, a)| {
                        self.next(v, i).iter().any(|&(j, b)| {
                            if optional {
                                onward(i, a) && onward(j, b)
                            } else {
                                a != b
                            }
                        })
                    })
            })
            .collect();
        let target = |v: usize| {
            if optional {
                !self.required(v) && !self.thin(v) && !dead.contains(&v)
            } else {
                self.required(v) && self.map.terminals.len() > 1
            }
        };
        let mut rooms = BTreeSet::new();
        for &d in &dead {
            for &(i, u) in &self.adj[d] {
                if target(u) {
                    rooms.insert(u);
                }
                if self.thin(u) {
                    for &(_, v) in self.next(u, i) {
                        if target(v) {
                            rooms.insert(v);
                        }
                    }
                }
            }
        }
        rooms
    }

    // A physical path may revisit a room, but never needs a repeated edge.
    // Keep an unfinished prefix at the depth limit. If enumeration is too
    // large, use every first edge instead of a truncated list of routes.
    fn walk(
        &self,
        v: usize,
        path: &mut Vec<usize>,
        out: &mut BTreeSet<Pattern>,
        budget: &mut Budget,
    ) -> bool {
        if !budget.charge(1) {
            return false;
        }
        if !path.is_empty() && (self.required(v) || path.len() == LENGTH) {
            let mut marks: Pattern = path
                .iter()
                .flat_map(|&e| self.map.routes[e].marks.iter().copied())
                .collect();
            marks.sort_unstable();
            marks.dedup();
            if !marks.windows(2).any(|w| w[0].0 == w[1].0) {
                out.insert(marks);
            }
            return out.len() <= MAX_EXITS;
        }
        let edges = match path.last() {
            Some(&i) => self.next(v, i),
            None => &self.adj[v],
        };
        for &(e, u) in edges {
            if path.contains(&e) {
                continue;
            }
            path.push(e);
            if !self.walk(u, path, out, budget) {
                return false;
            }
            path.pop();
        }
        true
    }
    fn plans(
        &self,
        budget: &mut Budget,
        report: &mut GateReport,
    ) -> Vec<(usize, BTreeSet<Pattern>)> {
        let mut plans = Vec::new();
        for optional in [false, true] {
            let mut group = Vec::new();
            for v in self.targets(optional) {
                let mut routes = BTreeSet::new();
                if !self.walk(v, &mut vec![], &mut routes, budget) {
                    if budget.used == budget.limit {
                        return vec![];
                    }
                    report.fallback_rooms += 1;
                    routes = self.adj[v]
                        .iter()
                        .map(|&(i, _)| self.map.routes[i].marks.clone())
                        .collect();
                }
                if optional {
                    routes.insert(self.detail.core[v].iter().map(|&i| (i, BLACK)).collect());
                }
                group.push((v, routes));
            }
            if !optional {
                group.sort_by_key(|(_, r)| r.len());
            }
            plans.extend(group);
        }
        report.rooms = plans.len();
        plans
    }
}

// A partial intersection is never evidence. Check the budget before
// interpreting a missing branch as a contradiction.
fn inspect(
    g: &Geometry<'_>,
    cells: &[u8],
    paths: &BTreeSet<Pattern>,
    budget: &mut Budget,
    report: &mut GateReport,
    read: &mut RoomRead,
) -> Option<Vec<u8>> {
    let mut common: Option<Vec<u8>> = None;
    for path in paths {
        if !compatible(cells, path) {
            continue;
        }
        if path.iter().all(|&(i, c)| cells[i] == c) {
            return None;
        }
        report.probes += 1;
        let result = gate_probe(g, cells, path, budget).and_then(|x| gate_singles(g, x, budget));
        if budget.used == budget.limit {
            return None;
        }
        read.alternatives.push(ExitCase {
            assumed: path
                .iter()
                .filter(|m| cells[m.0] == OPEN)
                .map(|&(i, c)| (i, c == BLACK))
                .collect(),
            rejected: result.is_none(),
        });
        let Some(x) = result else {
            continue;
        };
        if let Some(m) = &mut common {
            for (a, b) in m.iter_mut().zip(x) {
                if *a != b {
                    *a = OPEN;
                }
            }
            if m == cells {
                return None;
            }
        } else {
            common = Some(x);
        }
    }
    common.filter(|x| x != cells)
}

struct Run<'a, 'p> {
    g: &'a Geometry<'p>,
    patterns: bool,
    cells: Vec<u8>,
    result: Solved,
}
impl Run<'_, '_> {
    fn adopt(&mut self, after: &[u8], index: usize, focus: &[usize], cases: usize, work: u64) {
        let marks: Vec<_> = after
            .iter()
            .enumerate()
            .filter_map(|(i, &c)| (self.cells[i] == OPEN && c != OPEN).then_some((i, c)))
            .collect();
        if marks.is_empty() {
            return;
        }
        let mut ctx = Context::new(&mut self.cells, index);
        if ctx.emit(&marks, focus).is_err() {
            self.result.state = State::Broken;
            return;
        }
        let mut step = ctx.step.unwrap();
        step.cases = (cases > 0).then_some(cases as u32);
        step.work = work;
        self.result.steps.push(step);
        self.result.tier = 8;
        let local = crate::solver::solve_from(
            self.g.p,
            &Limits {
                max_tier: 5,
                ..Default::default()
            },
            self.patterns,
            true,
            self.cells.clone(),
        );
        self.result.steps.extend(local.steps);
        self.result.state = local.state;
        self.result.black = local.black;
        self.cells = colours(&self.result);
    }
    fn escape(&mut self, budget: &mut Budget, report: &mut GateReport) {
        let Some(mut graph) = Graph::new(self.g, &self.cells, budget) else {
            return;
        };
        graph.check_last_pairs(self.g, &self.cells, budget);
        let plans = graph.plans(budget, report);
        let mut charged = 0;
        loop {
            let before = self.result.steps.len();
            for (v, routes) in &plans {
                if budget.used == budget.limit {
                    return;
                }
                let mut read = RoomRead {
                    step: self.result.steps.len(),
                    optional: !graph.required(*v),
                    alternatives: vec![],
                };
                if let Some(after) = inspect(self.g, &self.cells, routes, budget, report, &mut read)
                {
                    self.adopt(
                        &after,
                        INDEX + 2,
                        &graph.detail.core[*v],
                        read.alternatives.len(),
                        budget.used - charged,
                    );
                    report.reads.push(read);
                    charged = budget.used;
                    if self.result.state != State::Stuck {
                        return;
                    }
                }
            }
            if self.result.steps.len() == before {
                return;
            }
        }
    }
    fn routes(&mut self, budget: &mut Budget) {
        if !budget.charge(self.cells.len() as u64) {
            return;
        }
        let map = build(self.g, &self.cells);
        if map.terminals.len() < 2 {
            return;
        }
        let mut focus = BTreeSet::new();
        let next = routes::explore(
            self.g,
            &map,
            &self.cells,
            budget,
            40,
            &mut focus,
            &mut vec![false; map.routes.len()],
        );
        if budget.used < budget.limit {
            if let Some(after) = next {
                self.adopt(
                    &after,
                    INDEX + 3,
                    &focus.into_iter().collect::<Vec<_>>(),
                    0,
                    budget.used,
                );
            }
        }
    }
}
fn colours(s: &Solved) -> Vec<u8> {
    s.black
        .iter()
        .map(|x| match x {
            Some(true) => BLACK,
            Some(false) => WHITE,
            None => OPEN,
        })
        .collect()
}

/// Run ordinary gates first. The extra allowance is shared by both deep
/// passes and does not affect how earlier trials divide their budget.
pub fn solve_with_work(
    p: &crate::Puzzle,
    limits: &Limits,
    patterns: bool,
    extra: u64,
) -> (Solved, GateReport) {
    let normal = crate::gates::solve(p, limits, patterns);
    let report = GateReport {
        normal_work: normal.work,
        ..Default::default()
    };
    if extra == 0
        || normal.state != State::Stuck
        || limits.max_tier < 8
        || limits.total_work_for(p.len()) == 0
        || limits.trial_work_for(p.len()) == 0
    {
        return (normal, report);
    }
    resume(p, patterns, normal, extra, ESCAPE_LIMIT)
}
fn resume(
    p: &crate::Puzzle,
    patterns: bool,
    normal: Solved,
    extra: u64,
    escape_cap: u64,
) -> (Solved, GateReport) {
    let mut report = GateReport {
        normal_work: normal.work,
        ..Default::default()
    };
    let mut g = Geometry::with_patterns(p, patterns);
    if patterns {
        let _ = crate::techniques::three_square::install(&mut g);
    }
    let mut run = Run {
        g: &g,
        patterns,
        cells: colours(&normal),
        result: normal,
    };
    let allowance = extra.min(u64::MAX - run.result.work);
    let mut b = Budget {
        used: 0,
        limit: escape_cap.min(allowance),
    };
    if b.limit > 0 {
        run.escape(&mut b, &mut report);
        report.escape_work = b.used;
        report.escape_cutoff = b.used == b.limit;
    }
    if run.result.state == State::Stuck && allowance > b.used {
        let mut r = Budget {
            used: 0,
            limit: allowance - b.used,
        };
        run.routes(&mut r);
        report.route_work = r.used;
        report.route_cutoff = r.used == r.limit;
    }
    run.result.work += report.escape_work + report.route_work;
    (run.result, report)
}

#[cfg(test)]
pub(super) mod tests;
