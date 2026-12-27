// SpanningTree.ts
use crate::{
    color_balance::edge,
    insert,
    num::Num,
    number_reasons::reason,
    route_capacity::{self, Edge},
    DIRS, NONE, OPP,
};
use serde_json::{json, Value};

type Limit = (usize, usize, usize, i32);
pub(crate) struct TreePlan {
    pub changes: Vec<Limit>,
    pub reasons: Vec<Value>,
    pub reserve: bool,
}
pub(crate) fn plan(nums: &[Num]) -> Option<TreePlan> {
    let mut roots = vec![];
    for n in nums {
        insert(&mut roots, n.parent);
    }
    let remain: i32 = nums.iter().map(|n| n.remain).sum();
    let surplus = remain / 2 - (roots.len() as i32 - 1);
    if remain == 0 || remain % 2 != 0 || surplus < 0 {
        return None;
    }
    let reserve = surplus > 0;
    let mut need = vec![0; nums.len()];
    let mut reasons = vec![reason(
        "islands",
        json!([roots.len()]),
        json!({"blue":roots}),
    )];
    if reserve {
        let mut groups: Vec<(usize, Vec<usize>)> = vec![];
        for n in nums {
            let external: i32 = DIRS
                .into_iter()
                .filter(|&d| n.adj[d] != NONE && nums[n.adj[d]].parent != n.parent)
                .map(|d| edge(nums, n.id, d).limit)
                .sum();
            need[n.id] = (n.remain - external).max(0);
            if need[n.id] == 0 {
                continue;
            }
            if let Some((_, ids)) = groups.iter_mut().find(|(r, _)| *r == n.parent) {
                ids.push(n.id);
            } else {
                groups.push((n.parent, vec![n.id]));
            }
        }
        let mut total = 0;
        for (root, ids) in groups {
            let mut sum = 0;
            let mut largest = 0;
            let mut shared = 0;
            let mut candidates = vec![];
            for &id in &ids {
                sum += need[id];
                largest = largest.max(need[id]);
                for d in DIRS {
                    let to = nums[id].adj[d];
                    if to == NONE || nums[to].parent != root || (need[to] > 0 && to < id) {
                        continue;
                    }
                    let limit = edge(nums, id, d).limit;
                    if limit == 0 {
                        continue;
                    }
                    candidates.push([id, to]);
                    shared += limit.min(need[id]).min(need[to]);
                }
            }
            let minimum = largest.max((sum + 1) / 2).max(sum - shared);
            total += minimum;
            if total > surplus {
                return None;
            }
            reasons.push(reason(
                "treeReserve",
                json!([sum, largest, shared, minimum]),
                json!({"blue":ids,"candidates":candidates}),
            ));
        }
        if total != surplus {
            return None;
        }
    }
    let mut changes = vec![];
    let checked: Vec<_> = nums.iter().filter(|n| n.remain > 0).map(|n| n.id).collect();
    reasons.push(if reserve {
        reason(
            "treeBalance",
            json!([remain, surplus]),
            json!({"blue":checked}),
        )
    } else {
        reason("remaining", json!([remain]), json!({"blue":checked}))
    });
    for n in nums {
        if n.remain == 0 {
            continue;
        }
        for d in [2, 3] {
            let to = n.adj[d];
            if to == NONE {
                continue;
            }
            let internal = n.parent == nums[to].parent;
            if internal && reserve && (need[n.id] > 0 || need[to] > 0) {
                continue;
            }
            let max = i32::from(!internal);
            if edge(nums, n.id, d).limit > max {
                changes.push((n.id, to, d, max));
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    for limit in [0, 1] {
        let pairs: Vec<_> = changes
            .iter()
            .filter(|c| c.3 == limit)
            .map(|c| [c.0, c.1])
            .collect();
        if !pairs.is_empty() {
            reasons.push(reason(
                "treeLimit",
                json!([limit]),
                if limit > 0 {
                    json!({"candidates":pairs})
                } else {
                    json!({"blocked":pairs})
                },
            ));
        }
    }
    Some(TreePlan {
        changes,
        reasons,
        reserve,
    })
}
pub(crate) struct CrossingTree {
    pub edges: Vec<Edge>,
    pub cycles: usize,
    pub reasons: Vec<Value>,
}
pub(crate) fn crossing_tree(nums: &[Num]) -> Option<CrossingTree> {
    let mut roots = vec![];
    for n in nums {
        insert(&mut roots, n.parent);
    }
    let needed = roots.len().checked_sub(1)?;
    if needed == 0 {
        return None;
    }
    let mut edges = vec![];
    for n in nums {
        if n.remain == 0 {
            continue;
        }
        for dir in [2, 3] {
            let b = n.adj[dir];
            if b == NONE || n.limits[dir] == 0 {
                continue;
            }
            let other = &nums[b];
            if n.parent == other.parent || other.remain == 0 || other.limits[OPP[dir]] == 0 {
                continue;
            }
            edges.push(Edge {
                a: n.id,
                b,
                dir,
                limit: 1,
                crosses: vec![],
            });
        }
    }
    if edges.len() <= needed {
        return None;
    }
    route_capacity::index_crossings(nums, &mut edges);
    let mut mate = vec![NONE; edges.len()];
    let mut prev = vec![NONE; edges.len()];
    let mut seen = vec![NONE; edges.len()];
    let mut matching = 0;
    for start in 0..edges.len() {
        if edges[start].dir != 2 || edges[start].crosses.is_empty() {
            continue;
        }
        let mut queue = vec![start];
        let mut pos = 0;
        'search: while pos < queue.len() {
            let x = queue[pos];
            pos += 1;
            for &v in &edges[x].crosses {
                if seen[v] == start {
                    continue;
                }
                seen[v] = start;
                prev[v] = x;
                if mate[v] != NONE {
                    queue.push(mate[v]);
                    continue;
                }
                let mut y = v;
                while y != NONE {
                    let x = prev[y];
                    let old = mate[x];
                    mate[x] = y;
                    mate[y] = x;
                    y = old;
                }
                matching += 1;
                break 'search;
            }
        }
    }
    let surplus = edges.len().checked_sub(matching + needed)?;
    if matching == 0 {
        return None;
    }
    let mut required: Vec<_> = mate
        .iter()
        .enumerate()
        .filter_map(|(i, &m)| (m == NONE).then_some(i))
        .collect();
    let mut pos = 0;
    while pos < required.len() {
        let i = required[pos];
        pos += 1;
        for &j in &edges[i].crosses {
            if mate[j] != NONE {
                insert(&mut required, mate[j]);
            }
        }
    }
    let links: Vec<_> = edges
        .iter()
        .map(|e| [nums[e.a].parent, nums[e.b].parent])
        .collect();
    let mut adj = vec![vec![]; nums.len()];
    let mut count = 0;
    let mut parent: Vec<_> = (0..nums.len()).collect();
    fn root(parent: &mut [usize], mut id: usize) -> usize {
        while parent[id] != id {
            id = parent[id];
        }
        id
    }
    let mut cycles = 0;
    for (i, e) in edges.iter().enumerate() {
        if !e.crosses.is_empty() {
            continue;
        }
        let [a, b] = links[i];
        adj[a].push(i);
        adj[b].push(i);
        count += 1;
        let x = root(&mut parent, a);
        let y = root(&mut parent, b);
        if x == y {
            cycles += 1;
        } else {
            parent[x] = y;
        }
    }
    let _ = count;
    if surplus != cycles {
        return None;
    }
    let (_, bridges) = route_capacity::bridges(&adj, &links, None);
    let forced: Vec<_> = edges
        .iter()
        .enumerate()
        .filter(|(i, e)| {
            if e.crosses.is_empty() {
                bridges.contains(i)
            } else {
                required.contains(i)
            }
        })
        .map(|(_, e)| e.clone())
        .collect();
    if forced.is_empty() {
        return None;
    }
    let mut left: Vec<_> = nums.iter().map(|n| n.remain).collect();
    for e in &forced {
        left[e.a] -= 1;
        left[e.b] -= 1;
        if left[e.a] < 0 || left[e.b] < 0 {
            return None;
        }
    }
    let intersections: Vec<_> = edges
        .iter()
        .enumerate()
        .filter(|(i, e)| mate[*i] != NONE && e.dir == 2)
        .map(|(i, e)| [edges[mate[i]].a, e.a])
        .collect();
    let positions: Vec<_> = edges.iter().map(Edge::pair).collect();
    let mut reasons = vec![
        reason("islands", json!([needed + 1]), json!({"blue":roots})),
        reason(
            "positions",
            json!([edges.len()]),
            json!({"candidates":positions}),
        ),
        reason(
            "crossings",
            json!([edges.len(), matching]),
            json!({"intersections":intersections,"candidates":edges.iter().enumerate().filter(|(i,_)|mate[*i]!=NONE).map(|(_,e)|e.pair()).collect::<Vec<_>>()}),
        ),
    ];
    let ring: Vec<_> = edges
        .iter()
        .enumerate()
        .filter(|(i, e)| e.crosses.is_empty() && !bridges.contains(i))
        .map(|(_, e)| e.pair())
        .collect();
    if cycles > 0 {
        reasons.push(reason("cycles", json!([cycles]), json!({"blocked":ring})));
    }
    reasons.push(reason(
        "tight",
        json!([edges.len(), matching, cycles]),
        json!({"candidates":positions,"blocked":ring}),
    ));
    reasons.push(reason(
        "required",
        json!([forced.len()]),
        json!({"forced":forced.iter().map(Edge::pair).collect::<Vec<_>>()}),
    ));
    Some(CrossingTree {
        edges: forced,
        cycles,
        reasons,
    })
}
