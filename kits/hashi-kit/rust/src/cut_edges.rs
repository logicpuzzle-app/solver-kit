// CutEdges.ts
use crate::color_balance::edge;
use crate::num::Num;
use crate::{insert, DIRS, NONE, OPP};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub from: usize,
    pub to: usize,
    pub dir: usize,
    a: usize,
    b: usize,
}
// White hints have no degree equation. Their contribution to an island's
// remaining budget is the current upper bound on bridges leaving the island.
pub(crate) fn external_capacity(nums: &[Num], n: &Num) -> i32 {
    DIRS.into_iter()
        .filter_map(|d| {
            let to = n.adj[d];
            (to != NONE && nums[to].parent != n.parent).then(|| {
                n.limits[d]
                    .min(nums[to].limits[OPP[d]])
                    .min(nums[to].remain)
            })
        })
        .sum()
}
pub(crate) fn island_budgets(nums: &[Num], basic: bool) -> Vec<i32> {
    let mut budget = vec![0; nums.len()];
    for n in nums {
        if basic && n.original == 1 {
            continue;
        }
        budget[n.parent] += if n.unknown {
            external_capacity(nums, n)
        } else {
            n.remain
        };
    }
    budget
}
fn graph_with_ends(
    nums: &[Num],
    mode: i32,
    ends: &[usize],
) -> (Vec<Vec<usize>>, Vec<Candidate>, Vec<i32>, i32) {
    let mut budget = island_budgets(nums, mode == 0);
    if mode == 1 {
        for &id in ends {
            budget[id] = 1;
        }
    }
    let min = if mode == 1 { 2 } else { 1 };
    let mut adj = vec![vec![]; nums.len()];
    let mut edges = vec![];
    for n in nums {
        let a = n.parent;
        if budget[a] < min || n.remain == 0 {
            continue;
        }
        for dir in [2, 3] {
            let to = n.adj[dir];
            if to == NONE || n.limits[dir] <= 0 {
                continue;
            }
            let m = &nums[to];
            let b = m.parent;
            if a == b || budget[b] < min || m.remain == 0 || m.limits[OPP[dir]] <= 0 {
                continue;
            }
            adj[a].push(edges.len());
            adj[b].push(edges.len());
            edges.push(Candidate {
                from: n.id,
                to,
                dir,
                a,
                b,
            });
        }
    }
    (adj, edges, budget, min)
}
fn graph(nums: &[Num], mode: i32) -> (Vec<Vec<usize>>, Vec<Candidate>, Vec<i32>, i32) {
    graph_with_ends(nums, mode, &[])
}
fn other(e: Candidate, id: usize) -> usize {
    if e.a == id {
        e.b
    } else {
        e.a
    }
}
fn graph_cuts(adj: &[Vec<usize>], edges: &[Candidate], budget: &[i32], min: i32) -> Vec<usize> {
    let Some(start) = budget.iter().position(|&n| n >= min) else {
        return vec![];
    };
    let mut order = vec![0; adj.len()];
    let mut low = order.clone();
    let mut stack = vec![(start, NONE, 0)];
    let mut time = 1;
    order[start] = 1;
    low[start] = 1;
    let mut required = vec![false; edges.len()];
    while let Some((id, parent, i)) = stack.pop() {
        if i < adj[id].len() {
            stack.push((id, parent, i + 1));
            let index = adj[id][i];
            if index == parent {
                continue;
            }
            let next = other(edges[index], id);
            if order[next] != 0 {
                low[id] = low[id].min(order[next]);
            } else {
                time += 1;
                order[next] = time;
                low[next] = time;
                stack.push((next, index, 0));
            }
        } else if let Some(&(p, _, _)) = stack.last() {
            if low[id] > order[p] {
                required[parent] = true;
            }
            low[p] = low[p].min(low[id]);
        }
    }
    if budget
        .iter()
        .enumerate()
        .any(|(i, &n)| n >= min && order[i] == 0)
    {
        return vec![];
    }
    required
        .iter()
        .enumerate()
        .filter_map(|(i, &r)| r.then_some(i))
        .collect()
}
pub(crate) fn cuts_with_ends(nums: &[Num], mode: i32, ends: &[usize]) -> Vec<Candidate> {
    let (adj, edges, budget, min) = graph_with_ends(nums, mode, ends);
    graph_cuts(&adj, &edges, &budget, min)
        .into_iter()
        .map(|i| edges[i])
        .collect()
}
fn root(par: &mut [usize], mut i: usize) -> usize {
    while par[i] != i {
        par[i] = par[par[i]];
        i = par[i];
    }
    i
}
pub(crate) fn first_distance(nums: &[Num], mode: i32, ends: &[usize]) -> Option<i32> {
    let (adj, edges, budget, min) = graph_with_ends(nums, mode, ends);
    let cuts = graph_cuts(&adj, &edges, &budget, min);
    let first = edges[*cuts.first()?];
    let mut par: Vec<_> = (0..nums.len()).collect();
    for (i, e) in edges.iter().enumerate() {
        if !cuts.contains(&i) {
            let a = root(&mut par, e.a);
            par[a] = root(&mut par, e.b);
        }
    }
    let mut tree = vec![vec![]; nums.len()];
    for &i in &cuts {
        let e = edges[i];
        let a = root(&mut par, e.a);
        let b = root(&mut par, e.b);
        tree[a].push(b);
        tree[b].push(a);
    }
    let mut q = vec![root(&mut par, first.a), root(&mut par, first.b)];
    let mut dep = vec![0; nums.len()];
    dep[q[0]] = 1;
    dep[q[1]] = 1;
    let mut i = 0;
    while i < q.len() {
        let id = q[i];
        i += 1;
        if tree[id].len() == 1 {
            return Some(dep[id]);
        }
        for &j in &tree[id] {
            if dep[j] == 0 {
                dep[j] = dep[id] + 1;
                q.push(j);
            }
        }
    }
    None
}
pub(crate) fn dead_end_pairs(nums: &[Num]) -> Vec<(usize, usize, usize, i32)> {
    let mut out = vec![];
    for a in nums {
        let count = a.remain;
        if a.unknown || !matches!(count, 1 | 2) {
            continue;
        }
        for dir in DIRS {
            let to = a.adj[dir];
            if to == NONE || to <= a.id || a.limits[dir] < count || !a.ends[dir][count as usize] {
                continue;
            }
            let b = &nums[to];
            let back = OPP[dir];
            if b.unknown
                || b.remain != count
                || b.limits[back] < count
                || !b.ends[back][count as usize]
            {
                continue;
            }
            let mut reached = vec![a.id, to];
            let mut i = 0;
            while i < reached.len() {
                let id = reached[i];
                i += 1;
                let n = &nums[id];
                for d in DIRS {
                    let j = n.adj[d];
                    if j == NONE || reached.contains(&j) {
                        continue;
                    }
                    if n.hands[d] != 0
                        || (id != a.id
                            && id != to
                            && n.remain != 0
                            && n.limits[d] != 0
                            && nums[j].remain != 0
                            && nums[j].limits[OPP[d]] != 0)
                    {
                        reached.push(j);
                    }
                }
            }
            if reached.len() < nums.len() {
                out.push((a.id, to, dir, count - 1));
            }
        }
    }
    out
}
pub(crate) struct CutEnd {
    pub count: i32,
    pub targets: Vec<(usize, usize)>,
    pub checked: Vec<usize>,
}
pub(crate) fn cut_ends(nums: &[Num], ends: &[usize]) -> Option<CutEnd> {
    let adj: Vec<Vec<usize>> = nums
        .iter()
        .map(|n| {
            DIRS.into_iter()
                .filter_map(|d| {
                    let to = n.adj[d];
                    (to != NONE
                        && (n.hands[d] != 0
                            || (n.remain > 0
                                && nums[to].remain > 0
                                && n.limits[d] > 0
                                && nums[to].limits[OPP[d]] > 0)))
                        .then_some(to)
                })
                .collect()
        })
        .collect();
    let budget = island_budgets(nums, false);
    let mut members = vec![vec![]; nums.len()];
    for n in nums {
        members[n.parent].push(n.id);
    }
    for gate in nums {
        let count = gate.remain;
        if gate.unknown || !(1..=2).contains(&count) {
            continue;
        }
        let mut rear = vec![];
        let mut candidates = vec![];
        for dir in DIRS {
            let from = gate.adj[dir];
            let back = OPP[dir];
            if from == NONE {
                continue;
            }
            if gate.hands[dir] != 0 {
                insert(&mut rear, from);
                continue;
            }
            let n = &nums[from];
            if gate.limits[dir] < count
                || n.remain < count
                || n.limits[back] < count
                || n.ends[back][count as usize]
            {
                continue;
            }
            candidates.push((from, back));
        }
        let local_end = |seeds: Vec<usize>, targets: &[(usize, usize)]| {
            let mut core = seeds;
            let mut i = 0;
            while i < core.len() {
                let v = core[i];
                i += 1;
                for d in DIRS {
                    let to = nums[v].adj[d];
                    if to != gate.id && nums[v].hands[d] != 0 {
                        insert(&mut core, to);
                    }
                }
            }
            let mut checked = vec![gate.id];
            checked.extend(&core);
            for &v in &core {
                for &to in &adj[v] {
                    if to == gate.id || core.contains(&to) {
                        continue;
                    }
                    let island = nums[to].parent;
                    if island == gate.parent || (budget[island] > 1 && !ends.contains(&island)) {
                        return None;
                    }
                    for &member in &members[island] {
                        insert(&mut checked, member);
                    }
                }
            }
            let targets: Vec<_> = targets
                .iter()
                .copied()
                .filter(|&(id, _)| {
                    !checked.contains(&id)
                        && nums.iter().any(|other| {
                            other.parent != nums[id].parent
                                && other.parent != gate.parent
                                && !checked.contains(&other.id)
                        })
                })
                .collect();
            (!targets.is_empty()).then_some(CutEnd {
                count,
                targets,
                checked,
            })
        };
        if count == 1 && rear.len() == 2 {
            let white = rear.iter().copied().find(|&v| nums[v].unknown);
            let from = rear.iter().copied().find(|&v| !nums[v].unknown);
            if let (Some(white), Some(from)) = (white, from) {
                if nums[white].hands.iter().filter(|&&h| h > 0).count() == 1 {
                    let dir = nums[from].adj.iter().position(|&id| id == gate.id)?;
                    if edge(nums, from, dir).limit > 0 && !nums[from].ends[dir][1] {
                        if let Some(end) = local_end(vec![white], &[(from, dir)]) {
                            return Some(end);
                        }
                    }
                }
            }
        }
        if rear.is_empty() || candidates.is_empty() {
            continue;
        }
        if let Some(end) = local_end(rear.clone(), &candidates) {
            return Some(end);
        }
        let mut i = 0;
        while i < rear.len() {
            let v = rear[i];
            i += 1;
            if nums[v].original == 1 {
                continue;
            }
            for &to in &adj[v] {
                if to != gate.id {
                    insert(&mut rear, to);
                }
            }
            if candidates.iter().all(|(id, _)| rear.contains(id)) {
                break;
            }
        }
        if rear.len() + 2 >= nums.len() {
            continue;
        }
        // The island of the notified number, the gate and the numbers behind it must leave
        // something outside; otherwise entering the gate joins the whole board.
        let island = |id: usize| nums.iter().filter(|n| n.parent == nums[id].parent).count();
        candidates
            .retain(|&(id, _)| !rear.contains(&id) && island(id) + 1 + rear.len() < nums.len());
        if !candidates.is_empty() {
            let mut checked = vec![gate.id];
            checked.extend(rear);
            return Some(CutEnd {
                count,
                targets: candidates,
                checked,
            });
        }
    }
    None
}
pub(crate) struct OneCut {
    pub edge: Candidate,
    pub checked: Vec<usize>,
    pub region: Vec<usize>,
    pub total: i32,
    pub add: i32,
}
pub(crate) fn one_edge(nums: &[Num]) -> Option<OneCut> {
    let mut adj = vec![vec![]; nums.len()];
    let mut edges = vec![];
    let hints: Vec<_> = nums.iter().map(|n| n.original).collect();
    if hints.iter().sum::<i32>() % 2 != 0 {
        return None;
    }
    for n in nums {
        for dir in [2, 3] {
            let to = n.adj[dir];
            if to == NONE || (n.hands[dir] == 0 && edge(nums, n.id, dir).limit == 0) {
                continue;
            }
            adj[n.id].push(edges.len());
            adj[to].push(edges.len());
            edges.push(Candidate {
                from: n.id,
                to,
                dir,
                a: n.id,
                b: to,
            });
        }
    }
    for i in graph_cuts(&adj, &edges, &hints, 1) {
        let e = edges[i];
        let limit = edge(nums, e.from, e.dir).limit;
        if limit == 0 {
            continue;
        }
        let mut side = vec![e.from];
        let mut j = 0;
        while j < side.len() {
            let id = side[j];
            j += 1;
            for &k in &adj[id] {
                if k != i {
                    insert(&mut side, other(edges[k], id));
                }
            }
        }
        let region = if side.len() <= nums.len() / 2 {
            side
        } else {
            (0..nums.len()).filter(|id| !side.contains(id)).collect()
        };
        let total = if region.iter().map(|&id| hints[id]).sum::<i32>() % 2 != 0 {
            1
        } else {
            2
        };
        let add = total - nums[e.from].hands[e.dir];
        if add < 0 || add > limit {
            continue;
        }
        let mut checked = region.clone();
        insert(&mut checked, e.from);
        insert(&mut checked, e.to);
        return Some(OneCut {
            edge: e,
            checked,
            region,
            total,
            add,
        });
    }
    None
}
pub(crate) struct CutSpace {
    pub adj: Vec<Vec<usize>>,
    pub edges: Vec<Candidate>,
    pub order: Vec<usize>,
    pub groups: Vec<(Vec<u64>, Vec<usize>)>,
    pub parity: Vec<i32>,
    parent: Vec<usize>,
}
impl CutSpace {
    pub fn smaller_side(&self, nums: &[Num], boundary: &[usize]) -> Vec<usize> {
        let mut side = vec![0; nums.len()];
        for &id in self.order.iter().skip(1) {
            let k = self.parent[id];
            side[id] = side[other(self.edges[k], id)] ^ usize::from(boundary.contains(&k));
        }
        let mut halves = [vec![], vec![]];
        for n in nums {
            halves[side[n.parent]].push(n.id);
        }
        if halves[0].len() < halves[1].len() {
            std::mem::take(&mut halves[0])
        } else {
            std::mem::take(&mut halves[1])
        }
    }
}
pub(crate) fn cut_space(nums: &[Num]) -> Option<CutSpace> {
    if nums.iter().any(|n| n.unknown) {
        return None;
    }
    let (adj, edges, mut budget, _) = graph(nums, 2);
    if edges.len() < 2 {
        return None;
    }
    let start = edges[0].a;
    let mut parent = vec![NONE; nums.len()];
    parent[start] = edges.len();
    let mut order = vec![start];
    let mut tree = vec![false; edges.len()];
    let mut k = 0;
    while k < order.len() {
        let id = order[k];
        k += 1;
        for &i in &adj[id] {
            let next = other(edges[i], id);
            if parent[next] != NONE {
                continue;
            }
            parent[next] = i;
            tree[i] = true;
            order.push(next);
        }
    }
    if nums.iter().any(|n| parent[n.parent] == NONE) {
        return None;
    }
    let words = edges.len().div_ceil(64);
    let mut cycles = vec![vec![0u64; words]; edges.len()];
    let mut masks = vec![vec![0u64; words]; nums.len()];
    let mut parity = vec![0; edges.len()];
    for (i, e) in edges.iter().enumerate() {
        if !tree[i] {
            let bit = 1u64 << (i % 64);
            cycles[i][i / 64] = bit;
            masks[e.a][i / 64] ^= bit;
            masks[e.b][i / 64] ^= bit;
        }
    }
    for &id in order.iter().skip(1).rev() {
        let i = parent[id];
        let up = other(edges[i], id);
        cycles[i].clone_from(&masks[id]);
        for (mask, child) in masks[up].iter_mut().zip(&cycles[i]) {
            *mask ^= child;
        }
        parity[i] = budget[id] % 2;
        budget[up] += budget[id];
    }
    if budget[start] % 2 != 0 {
        return None;
    }
    let mut groups: Vec<(Vec<u64>, Vec<usize>)> = vec![];
    for (i, mask) in cycles.into_iter().enumerate() {
        if mask.iter().all(|&v| v == 0) {
            continue;
        }
        if let Some((_, g)) = groups.iter_mut().find(|(m, _)| *m == mask) {
            g.push(i);
        } else {
            groups.push((mask, vec![i]));
        }
    }
    Some(CutSpace {
        adj,
        edges,
        order,
        groups,
        parity,
        parent,
    })
}
pub(crate) struct Allocation {
    pub bounds: [(Candidate, i32, i32, i32); 2],
    pub rejected: Vec<serde_json::Value>,
}
fn allocations(
    nums: &[Num],
    space: &CutSpace,
    i: usize,
    j: usize,
    odd: i32,
) -> Result<Option<Allocation>, ()> {
    use crate::number_reasons::reason;
    use serde_json::json;
    let a = space.edges[i];
    let b = space.edges[j];
    let max_a = edge(nums, a.from, a.dir).limit;
    let max_b = edge(nums, b.from, b.dir).limit;
    let can_fill = |e: Candidate, limit| nums[e.from].remain == limit || nums[e.to].remain == limit;
    if !can_fill(a, max_a)
        && !can_fill(b, max_b)
        && ![a.from, a.to].iter().any(|id| [b.from, b.to].contains(id))
    {
        return Ok(None);
    }
    let mut ids = vec![];
    for id in [a.from, a.to, b.from, b.to] {
        insert(&mut ids, id);
    }
    let pairs = [[a.from, a.to], [b.from, b.to]];
    let mut rejected = vec![];
    let (mut lo_a, mut lo_b, mut hi_a, mut hi_b) = (3, 3, -1, -1);
    for x in 0..=max_a {
        for y in 0..=max_b {
            if (x == 0 && y == 0) || (x + y) % 2 != odd {
                continue;
            }
            let mut full = vec![];
            let mut over = vec![];
            for &id in &ids {
                let used = if pairs[0].contains(&id) { x } else { 0 }
                    + if pairs[1].contains(&id) { y } else { 0 };
                if used > nums[id].remain {
                    over.push(id);
                } else if used == nums[id].remain {
                    full.push(id);
                }
            }
            if !over.is_empty() {
                rejected.push(reason(
                    "cutOver",
                    json!([x, y]),
                    json!({"orange":over,"candidates":pairs}),
                ));
                continue;
            }
            if !full.is_empty() {
                let mut seen = vec![a.a];
                let mut pos = 0;
                while pos < seen.len() {
                    let id = seen[pos];
                    pos += 1;
                    for &k in &space.adj[id] {
                        let e = space.edges[k];
                        if if k == i {
                            x == 0
                        } else if k == j {
                            y == 0
                        } else {
                            full.contains(&e.from) || full.contains(&e.to)
                        } {
                            continue;
                        }
                        insert(&mut seen, other(e, id));
                    }
                }
                if seen.len() != space.order.len() {
                    rejected.push(reason("cutClosed",json!([x,y]),json!({"orange":full,"blue":nums.iter().filter(|n|!seen.contains(&n.parent)).map(|n|n.id).collect::<Vec<_>>(),"forced":pairs.into_iter().zip([x,y]).filter_map(|(p,n)|(n>0).then_some(p)).collect::<Vec<_>>(),"blocked":pairs.into_iter().zip([x,y]).filter_map(|(p,n)|(n==0).then_some(p)).collect::<Vec<_>>()})));
                    continue;
                }
            }
            lo_a = lo_a.min(x);
            hi_a = hi_a.max(x);
            lo_b = lo_b.min(y);
            hi_b = hi_b.max(y);
        }
    }
    if hi_a < 0 {
        return Err(());
    }
    if rejected.is_empty()
        || (lo_a == i32::from(odd == 0 && max_b == 1)
            && lo_b == i32::from(odd == 0 && max_a == 1)
            && hi_a == max_a
            && hi_b == max_b)
    {
        return Ok(None);
    }
    Ok(Some(Allocation {
        bounds: [(a, lo_a, hi_a, max_a), (b, lo_b, hi_b, max_b)],
        rejected,
    }))
}
pub(crate) struct TwoCut {
    pub edge: Candidate,
    pub other: Candidate,
    pub checked: Vec<usize>,
    pub region: Vec<usize>,
    pub extra: Option<Allocation>,
}
pub(crate) fn two_edge(nums: &[Num]) -> Option<TwoCut> {
    let space = cut_space(nums)?;
    let result = |i: usize, j: usize, extra| {
        let region = space.smaller_side(nums, &[i, j]);
        let mut checked = region.clone();
        for id in [
            space.edges[i].from,
            space.edges[i].to,
            space.edges[j].from,
            space.edges[j].to,
        ] {
            insert(&mut checked, id);
        }
        TwoCut {
            edge: space.edges[j],
            other: space.edges[i],
            checked,
            region,
            extra,
        }
    };
    for (_, group) in &space.groups {
        for &i in group {
            if edge(nums, space.edges[i].from, space.edges[i].dir).limit != 1 {
                continue;
            }
            let Some(&j) = group
                .iter()
                .find(|&&k| k != i && space.parity[k] == space.parity[i])
            else {
                continue;
            };
            if let Ok(extra) = allocations(nums, &space, i, j, 0) {
                return Some(result(i, j, extra));
            }
        }
    }
    for (_, group) in &space.groups {
        for (p, &i) in group.iter().enumerate() {
            for &j in &group[p + 1..] {
                if let Ok(Some(extra)) =
                    allocations(nums, &space, i, j, space.parity[i] ^ space.parity[j])
                {
                    return Some(result(i, j, Some(extra)));
                }
            }
        }
    }
    None
}

pub(crate) fn cut_reasons(
    nums: &[Num],
    mode: i32,
    cut: Candidate,
    ends: &[usize],
) -> Vec<serde_json::Value> {
    use crate::number_reasons::reason;
    use serde_json::json;
    let (adj, edges, budget, min) = graph_with_ends(nums, mode, ends);
    let mut side = vec![cut.a];
    let mut pos = 0;
    while pos < side.len() {
        let a = side[pos];
        pos += 1;
        for &i in &adj[a] {
            let e = edges[i];
            if e != cut {
                insert(&mut side, other(e, a));
            }
        }
    }
    let (mut blue, mut orange, mut excluded) = (vec![], vec![], vec![]);
    for n in nums {
        if budget[n.parent] < min {
            if mode == 1 || n.original == 1 {
                excluded.push(n.id);
            }
        } else if side.contains(&n.parent) {
            blue.push(n.id);
        } else {
            orange.push(n.id);
        }
    }
    let mut reasons = vec![];
    if !excluded.is_empty() {
        reasons.push(reason(
            "terminalIslands",
            json!([mode == 1]),
            json!({"orange":excluded}),
        ));
    }
    reasons.push(reason(
        "partition",
        json!([]),
        json!({"blue":blue,"orange":orange,"candidates":[[cut.from,cut.to]]}),
    ));
    reasons.push(reason(
        "add",
        json!([1]),
        json!({"forced":[[cut.from,cut.to]]}),
    ));
    reasons
}

pub(crate) struct GateMove {
    pub from: usize,
    pub to: usize,
    pub dir: usize,
    pub checked: Vec<usize>,
    pub reasons: Vec<serde_json::Value>,
    pub draw: bool,
    pub max: i32,
}

pub(crate) fn exit_pair(nums: &[Num]) -> Option<GateMove> {
    use crate::number_reasons::reason;
    use serde_json::json;
    let mut islands = vec![];
    for n in nums {
        if n.remain != 1 {
            continue;
        }
        for d in [2, 3] {
            let to = n.adj[d];
            if to != NONE
                && nums[to].remain == 1
                && nums[to].parent == n.parent
                && edge(nums, n.id, d).limit > 0
            {
                insert(&mut islands, n.parent);
            }
        }
    }
    if islands.is_empty() {
        return None;
    }
    let (adj, edges, _, _) = graph(nums, 0);
    for island in islands {
        let mut seen = vec![island];
        for &i in &adj[island] {
            let start = other(edges[i], island);
            if seen.contains(&start) {
                continue;
            }
            let mut region = vec![start];
            let mut roots = vec![];
            let mut exits = vec![];
            let mut pos = 0;
            while pos < region.len() {
                let id = region[pos];
                pos += 1;
                insert(&mut seen, id);
                for &j in &adj[id] {
                    let link = edges[j];
                    let next = other(link, id);
                    if next != island {
                        insert(&mut region, next);
                    } else {
                        let (root, exit) = if link.a == island {
                            (link.from, link.to)
                        } else {
                            (link.to, link.from)
                        };
                        insert(&mut roots, root);
                        insert(&mut exits, exit);
                    }
                }
            }
            if roots.len() != 2 {
                continue;
            }
            roots.sort_unstable();
            let (from, to) = (roots[0], roots[1]);
            if nums[from].remain != 1 || nums[to].remain != 1 {
                continue;
            }
            let Some(dir) = nums[from].adj.iter().position(|&id| id == to) else {
                continue;
            };
            if edge(nums, from, dir).limit == 0 {
                continue;
            }
            let outlets: Vec<_> = adj[island]
                .iter()
                .map(|&i| edges[i])
                .filter(|e| region.contains(&e.a) || region.contains(&e.b))
                .map(|e| [e.from, e.to])
                .collect();
            let blue: Vec<_> = nums
                .iter()
                .filter(|n| region.contains(&n.parent))
                .map(|n| n.id)
                .collect();
            let reasons = vec![
                reason(
                    "roots",
                    json!([]),
                    json!({"blue":blue,"orange":[from,to],"candidates":outlets}),
                ),
                reason("result", json!([0, 0]), json!({"blocked":[[from,to]]})),
            ];
            let mut checked = vec![from, to];
            checked.extend(exits);
            return Some(GateMove {
                from,
                to,
                dir,
                checked,
                reasons,
                draw: false,
                max: 0,
            });
        }
    }
    None
}

pub(crate) fn single_gate(nums: &[Num]) -> Option<GateMove> {
    use crate::number_reasons::reason;
    use serde_json::json;
    let gates: Vec<_> = nums
        .iter()
        .filter(|n| !n.unknown && n.remain == 1 && n.limits.iter().filter(|&&v| v > 0).count() >= 2)
        .collect();
    if gates.is_empty() {
        return None;
    }
    let (adj, edges, _, _) = graph(nums, 2);
    let links: Vec<_> = edges.iter().map(|e| [e.a, e.b]).collect();
    for gate in gates {
        let id = gate.id;
        let outside = gate.parent;
        let incident: Vec<_> = adj[outside]
            .iter()
            .copied()
            .filter(|&i| edges[i].from == id || edges[i].to == id)
            .collect();
        let inner = |i: usize| other(edges[i], outside);
        let mut roots = vec![];
        for &i in &incident {
            insert(&mut roots, inner(i));
        }
        if roots.len() < 2 {
            continue;
        }
        let graph: Vec<Vec<usize>> = adj
            .iter()
            .map(|row| {
                row.iter()
                    .copied()
                    .filter(|i| !incident.contains(i))
                    .collect()
            })
            .collect();
        let mut exterior = vec![outside];
        let mut pos = 0;
        while pos < exterior.len() {
            let a = exterior[pos];
            pos += 1;
            for &j in &graph[a] {
                insert(&mut exterior, other(edges[j], a));
            }
        }
        let ports: Vec<_> = incident
            .iter()
            .copied()
            .filter(|&i| !exterior.contains(&inner(i)))
            .collect();
        let mut port_roots = vec![];
        for &i in &ports {
            insert(&mut port_roots, inner(i));
        }
        if port_roots.len() < 2 {
            continue;
        }
        let (order, required) =
            crate::route_capacity::bridges(&graph, &links, Some(inner(ports[0])));
        if order[outside] != 0 || ports.iter().any(|&i| order[inner(i)] == 0) {
            continue;
        }
        let region: Vec<_> = nums
            .iter()
            .filter(|n| order[n.parent] != 0)
            .map(|n| n.id)
            .collect();
        let outlets: Vec<_> = ports
            .iter()
            .map(|&i| [edges[i].from, edges[i].to])
            .collect();
        let mut reasons = vec![reason(
            "singleGate",
            json!([]),
            json!({"blue":region,"orange":[id],"candidates":outlets}),
        )];
        let mut checked = vec![id];
        checked.extend(&region);
        if let Some((_, e)) = edges.iter().enumerate().find(|(i, _)| required.contains(i)) {
            reasons.push(reason(
                "insideCut",
                json!([]),
                json!({"forced":[[e.from,e.to]]}),
            ));
            return Some(GateMove {
                from: e.from,
                to: e.to,
                dir: e.dir,
                checked,
                reasons,
                draw: true,
                max: 0,
            });
        }
        for island in port_roots {
            let links: Vec<_> = graph[island].iter().map(|&i| edges[i]).collect();
            let mut roots = vec![];
            for e in &links {
                insert(&mut roots, if e.a == island { e.from } else { e.to });
            }
            if roots.is_empty() || roots.len() > 2 || roots.iter().any(|&r| nums[r].unknown) {
                continue;
            }
            let from = roots[0];
            for dir in DIRS {
                let to = nums[from].adj[dir];
                if to == NONE
                    || (to != id && nums[to].parent != island)
                    || (roots.len() == 2 && roots[1] != to)
                {
                    continue;
                }
                let used = roots.iter().map(|&r| nums[r].remain).max().unwrap();
                if used < 1 || edge(nums, from, dir).limit < used {
                    continue;
                }
                let max = used - 1;
                reasons.push(reason("reserveInside",json!([]),json!({"orange":roots,"blue":region.iter().filter(|&&r|nums[r].parent==island).collect::<Vec<_>>(),"candidates":links.iter().map(|e|[e.from,e.to]).collect::<Vec<_>>()})));
                reasons.push(reason(
                    "result",
                    json!([0, max]),
                    if max > 0 {
                        json!({"candidates":[[from,to]]})
                    } else {
                        json!({"blocked":[[from,to]]})
                    },
                ));
                return Some(GateMove {
                    from,
                    to,
                    dir,
                    checked,
                    reasons,
                    draw: false,
                    max,
                });
            }
        }
    }
    None
}
