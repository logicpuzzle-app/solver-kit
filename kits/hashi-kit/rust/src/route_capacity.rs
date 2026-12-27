// RouteCapacity.ts, CutEdges.ts (bridgeIndices), SpanningTree.ts (indexCrossings)
use crate::{color_balance, insert, num::Num, number_reasons::reason, NONE};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub a: usize,
    pub b: usize,
    pub dir: usize,
    pub limit: i32,
    pub crosses: Vec<usize>,
}
impl Edge {
    pub fn pair(&self) -> [usize; 2] {
        [self.a, self.b]
    }
    fn other(&self, id: usize) -> usize {
        self.a + self.b - id
    }
    fn uses(&self, id: usize) -> i32 {
        i32::from(self.a == id || self.b == id)
    }
}
pub(crate) fn index_crossings(nums: &[Num], edges: &mut [Edge]) {
    let mut horizontal = std::collections::HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        if e.dir != 2 {
            continue;
        }
        for x in nums[e.a].x + 1..nums[e.b].x {
            horizontal.insert((x, nums[e.a].y), i);
        }
    }
    for i in 0..edges.len() {
        if edges[i].dir != 3 {
            continue;
        }
        let a = edges[i].a;
        let b = edges[i].b;
        for y in nums[a].y + 1..nums[b].y {
            if let Some(&j) = horizontal.get(&(nums[a].x, y)) {
                edges[j].crosses.push(i);
                edges[i].crosses.push(j);
            }
        }
    }
}
pub(crate) fn bridges(
    adj: &[Vec<usize>],
    links: &[[usize; 2]],
    start: Option<usize>,
) -> (Vec<usize>, Vec<usize>) {
    let mut order = vec![0; adj.len()];
    let mut low = order.clone();
    let mut required = vec![];
    let mut time = 0;
    let roots = start.map_or_else(|| (0..adj.len()).collect::<Vec<_>>(), |i| vec![i]);
    for root in roots {
        if order[root] != 0 {
            continue;
        }
        time += 1;
        order[root] = time;
        low[root] = time;
        let mut stack = vec![(root, NONE, 0)];
        while let Some((id, parent, pos)) = stack.pop() {
            if pos < adj[id].len() {
                stack.push((id, parent, pos + 1));
                let i = adj[id][pos];
                if i == parent {
                    continue;
                }
                let next = links[i][0] + links[i][1] - id;
                if order[next] != 0 {
                    low[id] = low[id].min(order[next]);
                } else {
                    time += 1;
                    order[next] = time;
                    low[next] = time;
                    stack.push((next, i, 0));
                }
            } else if let Some(&(p, _, _)) = stack.last() {
                if low[id] > order[p] {
                    required.push(parent);
                }
                low[p] = low[p].min(low[id]);
            }
        }
    }
    (order, required)
}
pub(crate) struct RouteGraph {
    roots: Vec<usize>,
    island: Vec<usize>,
    pub edges: Vec<Edge>,
    pub incident: Vec<Vec<usize>>,
    links: Vec<[usize; 2]>,
    adj: Vec<Vec<usize>>,
}
impl RouteGraph {
    fn new(nums: &[Num]) -> Self {
        let island: Vec<_> = nums.iter().map(|n| n.parent).collect();
        let mut roots = vec![];
        for &r in &island {
            insert(&mut roots, r);
        }
        let mut edges = vec![];
        let mut incident = vec![vec![]; nums.len()];
        for n in nums {
            for dir in [2, 3] {
                let b = n.adj[dir];
                if b == NONE {
                    continue;
                }
                let limit = color_balance::edge(nums, n.id, dir).limit;
                if limit <= 0 {
                    continue;
                }
                incident[n.id].push(edges.len());
                incident[b].push(edges.len());
                edges.push(Edge {
                    a: n.id,
                    b,
                    dir,
                    limit,
                    crosses: vec![],
                });
            }
        }
        index_crossings(nums, &mut edges);
        let links: Vec<_> = edges.iter().map(|e| [island[e.a], island[e.b]]).collect();
        let mut adj = vec![vec![]; nums.len()];
        for (i, &[a, b]) in links.iter().enumerate() {
            if a != b {
                adj[a].push(i);
                adj[b].push(i);
            }
        }
        Self {
            roots,
            island,
            edges,
            incident,
            links,
            adj,
        }
    }
    fn other(&self, i: usize, r: usize) -> usize {
        self.links[i][0] + self.links[i][1] - r
    }
    fn members(&self, r: usize) -> Vec<usize> {
        self.island
            .iter()
            .enumerate()
            .filter_map(|(i, &a)| (a == r).then_some(i))
            .collect()
    }
}
#[derive(Clone, Copy)]
struct Shortage {
    k: usize,
    need: i32,
    available: i32,
}
type Conflicts = Vec<Vec<(usize, Shortage)>>;
fn conflicts(nums: &[Num], g: &RouteGraph) -> Conflicts {
    let mut blocked = vec![vec![]; g.edges.len()];
    for (k, ends) in g.incident.iter().enumerate() {
        if ends.is_empty() || nums[k].unknown {
            continue;
        }
        let mut related = ends.clone();
        for &t in ends {
            let e = &g.edges[t];
            for &i in e.crosses.iter().chain(&g.incident[e.other(k)]) {
                insert(&mut related, i);
            }
        }
        for &i in &related {
            for &j in &related {
                if i >= j
                    || blocked[i].iter().any(|(v, _)| *v == j)
                    || g.edges[i].crosses.contains(&j)
                {
                    continue;
                }
                let x = &g.edges[i];
                let y = &g.edges[j];
                let rest = |id: usize| nums[id].remain - x.uses(id) - y.uses(id);
                let need = rest(k);
                let mut available = 0;
                if need >= 0 {
                    for &t in ends {
                        if x.crosses.contains(&t) || y.crosses.contains(&t) {
                            continue;
                        }
                        let e = &g.edges[t];
                        available += (e.limit - i32::from(t == i || t == j)).min(rest(e.other(k)));
                        if available >= need {
                            break;
                        }
                    }
                }
                if need < 0 || available < need {
                    let failure = Shortage { k, need, available };
                    blocked[i].push((j, failure));
                    blocked[j].push((i, failure));
                }
            }
        }
    }
    blocked
}
pub(crate) struct Move {
    pub edge: Edge,
    pub checked: Vec<usize>,
    pub draw: bool,
    pub extended: bool,
    pub reasons: Vec<Value>,
}
struct Routes<'a> {
    nums: &'a [Num],
    g: RouteGraph,
    blocked: Conflicts,
}
impl Routes<'_> {
    fn witness(&self, i: usize, j: usize) -> Option<Shortage> {
        self.blocked[i]
            .iter()
            .find_map(|&(t, s)| (t == j).then_some(s))
    }
    fn conflict(&self, i: usize, j: usize) -> Value {
        let e = &self.g.edges;
        if let Some(s) = self.witness(i, j) {
            let blocked: Vec<_> = self.g.incident[s.k]
                .iter()
                .filter(|t| e[i].crosses.contains(t) || e[j].crosses.contains(t))
                .map(|&t| e[t].pair())
                .collect();
            reason(
                "capacity",
                json!([s.need, s.available]),
                json!({"orange":[s.k],"candidates":[e[i].pair(),e[j].pair()],"blocked":blocked}),
            )
        } else {
            reason(
                "conflict",
                json!([]),
                json!({"candidates":[e[i].pair()],"blocked":[e[j].pair()]}),
            )
        }
    }
    fn forbidden(&self, i: usize, j: usize) -> bool {
        self.g.edges[i].crosses.contains(&j) || self.witness(i, j).is_some()
    }
    fn failure(&self, path: &[usize], omit: usize, left: &[i32]) -> Option<Vec<Value>> {
        let last = *path.last()?;
        for &i in path {
            if self.forbidden(i, last) {
                return Some(vec![self.conflict(i, last)]);
            }
        }
        for (k, n) in self.nums.iter().enumerate() {
            let need = left[k];
            if n.unknown || need == 0 {
                continue;
            }
            let mut available = 0;
            for &t in &self.g.incident[k] {
                if t == omit || path.iter().any(|&i| self.forbidden(i, t)) {
                    continue;
                }
                let e = &self.g.edges[t];
                available += (e.limit - i32::from(path.contains(&t))).min(left[e.other(k)]);
                if available >= need {
                    break;
                }
            }
            if need < 0 || available < need {
                let mut reasons = vec![];
                let mut excluded = vec![];
                for &t in &self.g.incident[k] {
                    if t == omit || path.iter().any(|&i| self.g.edges[i].crosses.contains(&t)) {
                        excluded.push(self.g.edges[t].pair());
                    } else if let Some(&i) = path.iter().find(|&&i| self.witness(i, t).is_some()) {
                        reasons.push(self.conflict(i, t));
                        excluded.push(self.g.edges[t].pair());
                    }
                }
                reasons.push(reason("routeLimit",json!([need,available]),json!({"orange":[k],"candidates":path.iter().map(|&i|self.g.edges[i].pair()).collect::<Vec<_>>(),"blocked":excluded})));
                return Some(reasons);
            }
        }
        None
    }
}
struct PathSearch<'a, 'b> {
    routes: &'a Routes<'b>,
    active: &'a [bool],
    adj: &'a [Vec<usize>],
    omit: usize,
    target: usize,
    seen: Vec<usize>,
    terminals: Vec<usize>,
    reasons: Vec<Value>,
    remaining: i32,
    left: Vec<i32>,
    path: Vec<usize>,
}
impl PathSearch<'_, '_> {
    fn possible(&mut self, r: usize) -> bool {
        if r == self.target || self.path.len() >= 4 {
            return true;
        }
        let g = &self.routes.g;
        for &i in &g.adj[r] {
            let next = g.other(i, r);
            if !self.active[next] {
                insert(&mut self.terminals, next);
            }
        }
        for &i in &self.adj[r] {
            let next = g.other(i, r);
            if i == self.omit || self.seen.contains(&next) {
                continue;
            }
            self.remaining -= 1;
            if self.remaining < 0 {
                return true;
            }
            let e = &g.edges[i];
            self.path.push(i);
            self.seen.push(next);
            self.left[e.a] -= 1;
            self.left[e.b] -= 1;
            let failed = self.routes.failure(&self.path, self.omit, &self.left);
            let open = failed.is_none() && self.possible(next);
            self.left[e.a] += 1;
            self.left[e.b] += 1;
            self.seen.pop();
            self.path.pop();
            if open {
                return true;
            }
            if let Some(reasons) = failed {
                self.reasons.extend(reasons);
            }
        }
        false
    }
}
pub(crate) fn route_capacity(
    nums: &[Num],
    chain_ends: &[usize],
    replay_edge: Option<[usize; 2]>,
) -> Option<Move> {
    let g = RouteGraph::new(nums);
    if g.roots.len() < 2 {
        return None;
    }
    let blocked = conflicts(nums, &g);
    let r = Routes { nums, g, blocked };
    let g = &r.g;
    let (order, initial) = bridges(&g.adj, &g.links, Some(g.roots[0]));
    if g.roots.iter().any(|&a| order[a] == 0) {
        return None;
    }
    if replay_edge.is_none() {
        for &root in &g.roots {
            let [i, j] = g.adj[root].as_slice() else {
                continue;
            };
            let Some(witness) = r.witness(*i, *j) else {
                continue;
            };
            let rest: Vec<_> = g
                .adj
                .iter()
                .map(|row| row.iter().copied().filter(|t| t != i && t != j).collect())
                .collect();
            let (_, required) = bridges(&rest, &g.links, None);
            for t in required {
                if initial.contains(&t) {
                    continue;
                }
                let mut checked = vec![];
                for id in g.edges[*i]
                    .pair()
                    .into_iter()
                    .chain(g.edges[*j].pair())
                    .chain([witness.k])
                    .chain(g.edges[t].pair())
                {
                    insert(&mut checked, id);
                }
                let reasons = vec![
                    reason(
                        "passage",
                        json!([]),
                        json!({"blue":g.members(root),"candidates":[g.edges[*i].pair(),g.edges[*j].pair()]}),
                    ),
                    r.conflict(*i, *j),
                    reason(
                        "detour",
                        json!([]),
                        json!({"blocked":[g.edges[*i].pair(),g.edges[*j].pair()],"forced":[g.edges[t].pair()]}),
                    ),
                ];
                return Some(Move {
                    edge: g.edges[t].clone(),
                    checked,
                    draw: true,
                    extended: false,
                    reasons,
                });
            }
        }
        for (i, e) in g.edges.iter().enumerate() {
            if r.blocked[i].is_empty() && e.crosses.is_empty() {
                continue;
            }
            let mut seen = vec![g.roots[0]];
            let mut pos = 0;
            while pos < seen.len() {
                let a = seen[pos];
                pos += 1;
                for &j in &g.adj[a] {
                    if !r.forbidden(i, j) {
                        insert(&mut seen, g.other(j, a));
                    }
                }
            }
            if seen.len() == g.roots.len() {
                continue;
            }
            let mut checked = e.pair().to_vec();
            let mut reasons = vec![reason(
                "trying",
                json!([]),
                json!({"candidates":[e.pair()]}),
            )];
            for (j, &[a, b]) in g.links.iter().enumerate() {
                if seen.contains(&a) == seen.contains(&b) {
                    continue;
                }
                for id in g.edges[j].pair() {
                    insert(&mut checked, id);
                }
                if let Some(w) = r.witness(i, j) {
                    insert(&mut checked, w.k);
                }
                reasons.push(r.conflict(i, j));
            }
            let group = |reachable| {
                nums.iter()
                    .filter(|n| seen.contains(&n.parent) == reachable)
                    .map(|n| n.id)
                    .collect::<Vec<_>>()
            };
            reasons.push(reason(
                "split",
                json!([seen.len(), g.roots.len()]),
                json!({"blue":group(true),"orange":group(false)}),
            ));
            reasons.push(reason(
                "result",
                json!([0, 0]),
                json!({"blocked":[e.pair()]}),
            ));
            return Some(Move {
                edge: e.clone(),
                checked,
                draw: false,
                extended: false,
                reasons,
            });
        }
    }
    let budget = crate::cut_edges::island_budgets(nums, false);
    let active: Vec<_> = budget
        .iter()
        .enumerate()
        .map(|(r, &b)| b >= 2 && !chain_ends.contains(&r))
        .collect();
    let adj: Vec<Vec<usize>> = g
        .adj
        .iter()
        .enumerate()
        .map(|(root, row)| {
            if active[root] {
                row.iter()
                    .copied()
                    .filter(|&i| active[g.other(i, root)])
                    .collect()
            } else {
                vec![]
            }
        })
        .collect();
    for &root in &g.roots {
        if adj[root].len() != 2 {
            continue;
        }
        for &omit in &adj[root] {
            if replay_edge.is_some_and(|p| p != g.edges[omit].pair()) {
                continue;
            }
            let mut p = PathSearch {
                routes: &r,
                active: &active,
                adj: &adj,
                omit,
                target: g.other(omit, root),
                seen: vec![root],
                terminals: vec![],
                reasons: vec![],
                remaining: 32,
                left: nums.iter().map(|n| n.remain).collect(),
                path: vec![],
            };
            if p.possible(root) || p.reasons.is_empty() {
                continue;
            }
            if !p.terminals.is_empty() {
                p.reasons.insert(0,reason("terminalIslands",json!([true]),json!({"orange":p.terminals.iter().flat_map(|&r|g.members(r)).collect::<Vec<_>>()})));
            }
            p.reasons.insert(
                0,
                reason(
                    "routeStart",
                    json!([]),
                    json!({"blue":g.members(root),"blocked":[g.edges[omit].pair()]}),
                ),
            );
            p.reasons.push(reason(
                "routeRequired",
                json!([]),
                json!({"forced":[g.edges[omit].pair()]}),
            ));
            let mut checked = vec![];
            for reason in &p.reasons {
                for key in ["blue", "orange", "candidates", "blocked"] {
                    if let Some(values) = reason[key].as_array() {
                        for value in values {
                            if let Some(ids) = value.as_array() {
                                for id in ids {
                                    insert(&mut checked, id.as_u64().unwrap() as usize);
                                }
                            } else {
                                insert(&mut checked, value.as_u64().unwrap() as usize);
                            }
                        }
                    }
                }
            }
            return Some(Move {
                edge: g.edges[omit].clone(),
                checked,
                draw: true,
                extended: true,
                reasons: p.reasons,
            });
        }
    }
    None
}

pub(crate) fn loop_capacity(nums: &[Num]) -> Option<Move> {
    if nums.len() < 3 || nums.iter().any(|n| n.original != 2) {
        return None;
    }
    let g = RouteGraph::new(nums);
    if g.roots.len() < 3 {
        return None;
    }
    let paths: Vec<_> = (0..nums.len()).map(|r| g.members(r)).collect();
    if !paths.iter().any(|p| p.len() > 1) {
        return None;
    }
    for (k, options) in g.incident.iter().enumerate() {
        if options.len() != 3 || nums[k].remain != 2 {
            continue;
        }
        for &omit in options {
            let used: Vec<_> = options.iter().copied().filter(|&i| i != omit).collect();
            let mut closed = vec![None; g.edges.len()];
            for &i in &used {
                let e = &g.edges[i];
                let end = e.other(k);
                for &j in &e.crosses {
                    closed[j] = Some((i, None));
                }
                if nums[end].remain == 1 {
                    for &j in &g.incident[end] {
                        if j != i {
                            closed[j] = Some((i, Some(end)));
                        }
                    }
                }
            }
            let adj: Vec<Vec<_>> = g
                .adj
                .iter()
                .map(|row| {
                    row.iter()
                        .copied()
                        .filter(|&i| i != omit && closed[i].is_none())
                        .collect()
                })
                .collect();
            let (order, _) = bridges(&adj, &g.links, Some(g.roots[0]));
            if g.roots.iter().any(|&r| order[r] == 0) {
                continue;
            }
            let reachable = |start: usize, excluded: usize| {
                let mut seen = vec![start];
                let mut pos = 0;
                while pos < seen.len() {
                    let r = seen[pos];
                    pos += 1;
                    for &i in &adj[r] {
                        let next = g.other(i, r);
                        if next != excluded {
                            insert(&mut seen, next);
                        }
                    }
                }
                seen
            };
            let path = g.roots.iter().copied().find(|&r| {
                paths[r].len() > 1 && {
                    let start = g.roots.iter().copied().find(|&x| x != r).unwrap();
                    reachable(start, r).len() + 1 < g.roots.len()
                }
            });
            let Some(path) = path else {
                continue;
            };
            let seen = reachable(g.island[k], path);
            let blue: Vec<_> = nums
                .iter()
                .filter(|n| seen.contains(&n.parent))
                .map(|n| n.id)
                .collect();
            let orange: Vec<_> = nums
                .iter()
                .filter(|n| n.parent != path && !seen.contains(&n.parent))
                .map(|n| n.id)
                .collect();
            let exits: Vec<_> = g
                .links
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    l[0] != path && l[1] != path && seen.contains(&l[0]) != seen.contains(&l[1])
                })
                .map(|(i, _)| i)
                .collect();
            if exits.is_empty() {
                continue;
            }
            let pairs = |indices: &[usize]| {
                indices
                    .iter()
                    .map(|&i| g.edges[i].pair())
                    .collect::<Vec<_>>()
            };
            let mut reasons = vec![
                reason("loopPath", json!([]), json!({"blue":paths[path]})),
                reason(
                    "loopExits",
                    json!([exits.len()]),
                    json!({"blue":blue,"orange":orange,"candidates":pairs(&exits)}),
                ),
            ];
            for j in exits {
                if j == omit {
                    reasons.push(reason(
                        "loopOmit",
                        json!([]),
                        json!({"blue":[k],"candidates":pairs(&used),"blocked":[g.edges[j].pair()]}),
                    ));
                } else {
                    let (by, full) = closed[j]?;
                    reasons.push(if let Some(full)=full{reason("loopFull",json!([]),json!({"orange":[full],"candidates":[g.edges[by].pair()],"blocked":[g.edges[j].pair()]}))}else{reason("conflict",json!([]),json!({"candidates":[g.edges[by].pair()],"blocked":[g.edges[j].pair()]}))});
                }
            }
            reasons.push(reason(
                "loopRequired",
                json!([]),
                json!({"blue":[k],"candidates":pairs(&used),"forced":[g.edges[omit].pair()]}),
            ));
            return Some(Move {
                edge: g.edges[omit].clone(),
                checked: (0..nums.len()).collect(),
                draw: true,
                extended: false,
                reasons,
            });
        }
    }
    None
}
