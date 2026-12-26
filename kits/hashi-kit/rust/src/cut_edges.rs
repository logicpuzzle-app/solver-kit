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
fn graph(nums: &[Num], mode: i32) -> (Vec<Vec<usize>>, Vec<Candidate>, Vec<i32>, i32) {
    let mut budget = vec![0; nums.len()];
    for n in nums {
        if mode != 0 || n.original != 1 {
            budget[n.parent] += n.remain;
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
pub(crate) fn cuts(nums: &[Num], mode: i32) -> Vec<Candidate> {
    let (adj, edges, budget, min) = graph(nums, mode);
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
pub(crate) fn first_distance(nums: &[Num], mode: i32) -> Option<i32> {
    let (adj, edges, budget, min) = graph(nums, mode);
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
pub(crate) fn dead_end_pairs(nums: &[Num]) -> Vec<(usize, usize, usize)> {
    let mut out = vec![];
    for a in nums {
        if a.unknown || a.remain != 2 {
            continue;
        }
        for dir in DIRS {
            let to = a.adj[dir];
            if to == NONE || to <= a.id || a.limits[dir] < 2 || !a.ends[dir][2] {
                continue;
            }
            let b = &nums[to];
            let back = OPP[dir];
            if b.unknown || b.remain != 2 || b.limits[back] < 2 || !b.ends[back][2] {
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
                out.push((a.id, to, dir));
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
pub(crate) fn cut_ends(nums: &[Num]) -> Option<CutEnd> {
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
        if rear.is_empty() || candidates.is_empty() {
            continue;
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
pub(crate) fn one_edge(nums: &[Num]) -> Option<(Candidate, Vec<usize>, i32, i32)> {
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
        let mut region = if side.len() <= nums.len() / 2 {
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
        insert(&mut region, e.from);
        insert(&mut region, e.to);
        return Some((e, region, total, add));
    }
    None
}
pub(crate) fn two_edge(nums: &[Num]) -> Option<(Candidate, Vec<usize>)> {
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
    for (_, group) in groups {
        if group.len() < 2 {
            continue;
        }
        for &i in &group {
            if edge(nums, edges[i].from, edges[i].dir).limit != 1 {
                continue;
            }
            let Some(&j) = group.iter().find(|&&k| k != i && parity[k] == parity[i]) else {
                continue;
            };
            let mut side = vec![0; nums.len()];
            for &id in order.iter().skip(1) {
                let k = parent[id];
                side[id] = side[other(edges[k], id)] ^ usize::from(k == i || k == j);
            }
            let mut halves = [vec![], vec![]];
            for n in nums {
                halves[side[n.parent]].push(n.id);
            }
            let mut region = if halves[0].len() < halves[1].len() {
                std::mem::take(&mut halves[0])
            } else {
                std::mem::take(&mut halves[1])
            };
            for id in [edges[i].from, edges[i].to, edges[j].from, edges[j].to] {
                insert(&mut region, id);
            }
            return Some((edges[j], region));
        }
    }
    None
}
