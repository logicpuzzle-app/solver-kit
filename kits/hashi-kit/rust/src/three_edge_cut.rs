// ThreeEdgeCut.ts
use crate::{
    color_balance::edge,
    cut_edges::{self, CutSpace, GateMove},
    insert,
    num::Num,
    number_reasons::reason,
    route_capacity::{self, Edge},
    NONE,
};
use serde_json::json;

fn capacity(nums: &[Num], links: &[Edge], exits: &[usize], target: &Edge, used: i32) -> i32 {
    let left = |id: usize| nums[id].remain - if target.pair().contains(&id) { used } else { 0 };
    let mut open: Vec<usize> = vec![];
    for &i in exits {
        if used != 0 && target.crosses.contains(&i) {
            continue;
        }
        let e = &links[i];
        let max = e.limit.min(left(e.a)).min(left(e.b));
        if max >= 2 {
            return 2;
        }
        if max == 0 {
            continue;
        }
        for &j in &open {
            if e.crosses.contains(&j) {
                continue;
            }
            let other = &links[j];
            if other.pair().contains(&e.a) && left(e.a) < 2 {
                continue;
            }
            if other.pair().contains(&e.b) && left(e.b) < 2 {
                continue;
            }
            return 2;
        }
        open.push(i);
    }
    i32::from(!open.is_empty())
}
fn check(
    nums: &[Num],
    space: &CutSpace,
    links: &[Edge],
    incident: &[Vec<usize>],
    exits: &[usize],
) -> Option<GateMove> {
    let minimum = if exits.iter().fold(0, |v, &i| v ^ space.parity[i]) != 0 {
        1
    } else {
        2
    };
    let mut affected = vec![];
    for &i in exits {
        let e = &links[i];
        for &j in e.crosses.iter().chain(&incident[e.a]).chain(&incident[e.b]) {
            insert(&mut affected, j);
        }
    }
    for j in affected {
        if exits.contains(&j) {
            continue;
        }
        let target = &links[j];
        if capacity(nums, links, exits, target, target.limit) >= minimum {
            continue;
        }
        if capacity(nums, links, exits, target, 0) < minimum {
            return None;
        }
        let limit =
            i32::from(target.limit == 2 && capacity(nums, links, exits, target, 1) >= minimum);
        let available = capacity(nums, links, exits, target, limit + 1);
        let region = space.smaller_side(nums, exits);
        let sum = region.iter().map(|&id| nums[id].remain).sum::<i32>();
        let candidates: Vec<_> = exits.iter().map(|&i| links[i].pair()).collect();
        let mut checked = region.clone();
        for id in candidates.iter().flatten().copied().chain(target.pair()) {
            insert(&mut checked, id);
        }
        let crossed: Vec<_> = exits
            .iter()
            .filter(|i| target.crosses.contains(i))
            .map(|&i| links[i].pair())
            .collect();
        let full: Vec<_> = target
            .pair()
            .into_iter()
            .filter(|&id| nums[id].remain == limit + 1)
            .collect();
        let closed: Vec<_> = exits
            .iter()
            .filter(|i| full.iter().any(|&id| incident[id].contains(i)))
            .map(|&i| links[i].pair())
            .collect();
        let mut reasons = vec![reason(
            "threeExits",
            json!([sum, minimum]),
            json!({"blue":region,"candidates":candidates}),
        )];
        if !closed.is_empty() {
            reasons.push(reason(
                "exitFull",
                json!([limit + 1]),
                json!({"orange":full,"candidates":[target.pair()],"blocked":closed}),
            ));
        }
        if !crossed.is_empty() {
            reasons.push(reason(
                "conflict",
                json!([]),
                json!({"candidates":[target.pair()],"blocked":crossed}),
            ));
        }
        reasons.push(reason("exitCapacity",json!([limit+1,available,minimum]),json!({"candidates":[target.pair()],"orange":target.pair(),"blocked":closed.into_iter().chain(crossed).collect::<Vec<_>>()})));
        reasons.push(reason(
            "cutBound",
            json!([0, limit]),
            if limit > 0 {
                json!({"candidates":[target.pair()]})
            } else {
                json!({"blocked":[target.pair()]})
            },
        ));
        return Some(GateMove {
            from: target.a,
            to: target.b,
            dir: target.dir,
            max: limit,
            checked,
            reasons,
            draw: false,
        });
    }
    None
}
pub(crate) fn three_edge(nums: &[Num]) -> Option<GateMove> {
    let space = cut_edges::cut_space(nums)?;
    if space.groups.len() < 3 {
        return None;
    }
    let mut links = vec![];
    let mut incident = vec![vec![]; nums.len()];
    let mut add = |a, dir| {
        let e = edge(nums, a, dir);
        if e.limit == 0 {
            return;
        }
        incident[a].push(links.len());
        incident[e.to].push(links.len());
        links.push(Edge {
            a,
            b: e.to,
            dir,
            limit: e.limit,
            crosses: vec![],
        });
    };
    for e in &space.edges {
        add(e.from, e.dir);
    }
    for n in nums {
        for dir in [2, 3] {
            let to = n.adj[dir];
            if to != NONE && n.parent == nums[to].parent {
                add(n.id, dir);
            }
        }
    }
    route_capacity::index_crossings(nums, &mut links);
    let lookup: std::collections::HashMap<_, _> =
        space.groups.iter().map(|(m, g)| (m.clone(), g)).collect();
    let less = |a: &[u64], b: &[u64]| a.iter().rev().cmp(b.iter().rev()).is_lt();
    for (x, xs) in &space.groups {
        for (y, ys) in &space.groups {
            if !less(x, y) {
                continue;
            }
            let z: Vec<_> = x.iter().zip(y).map(|(a, b)| a ^ b).collect();
            if !less(y, &z) {
                continue;
            }
            let Some(zs) = lookup.get(&z) else {
                continue;
            };
            for &i in xs {
                for &j in ys {
                    for &k in *zs {
                        if let Some(m) = check(nums, &space, &links, &incident, &[i, j, k]) {
                            return Some(m);
                        }
                    }
                }
            }
        }
    }
    None
}
