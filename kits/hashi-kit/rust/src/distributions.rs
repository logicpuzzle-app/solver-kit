// Distributions.ts
use crate::{
    color_balance::{Edge, Move},
    diagonal_ab::Diagonal,
    insert,
    num::Num,
    number_reasons::reason,
    Draw, DIRS, NEXT, OPP,
};
use serde_json::{json, Value};
type Domains = Vec<Vec<Draw>>;
fn vertical(row: &Draw) -> bool {
    row[1] > 0
}
fn straight(row: &Draw) -> bool {
    (row[0] > 0 && row[2] > 0 && row[1] == 0 && row[3] == 0)
        || (row[1] > 0 && row[3] > 0 && row[0] == 0 && row[2] == 0)
}
fn propagate(domains: &mut Domains, links: &[Edge], cross: Option<&[Vec<usize>]>) -> bool {
    if domains.iter().any(Vec::is_empty) {
        return false;
    }
    loop {
        let mut changed = false;
        for (i, e) in links.iter().enumerate() {
            let back = OPP[e.dir];
            let left = domains[e.from]
                .iter()
                .fold(0, |m, row| m | (1 << row[e.dir]));
            let right = domains[e.to].iter().fold(0, |m, row| m | (1 << row[back]));
            let common = left & right;
            if common == 0 {
                return false;
            }
            if left != common {
                domains[e.from].retain(|row| common & (1 << row[e.dir]) != 0);
                changed = true;
            }
            if right != common {
                domains[e.to].retain(|row| common & (1 << row[back]) != 0);
                changed = true;
            }
            if common & 1 == 0 {
                if let Some(cross) = cross {
                    for &j in &cross[i] {
                        let e = links[j];
                        let old = domains[e.from].len();
                        domains[e.from].retain(|row| row[e.dir] == 0);
                        if domains[e.from].is_empty() {
                            return false;
                        }
                        changed |= old != domains[e.from].len();
                    }
                }
            }
        }
        if !changed {
            return true;
        }
    }
}
fn groups(nums: &[Num], domains: &Domains, links: &[Edge]) -> Vec<Vec<usize>> {
    let mut neighbors = vec![vec![]; nums.len()];
    for e in links {
        neighbors[e.from].push(e.to);
        neighbors[e.to].push(e.from);
    }
    let mut pending: Vec<_> = domains
        .iter()
        .enumerate()
        .filter_map(|(id, rows)| {
            (!nums[id].unknown
                && nums[id].hands == [0; 4]
                && rows.iter().all(straight)
                && rows.iter().any(vertical)
                && rows.iter().any(|r| !vertical(r)))
            .then_some(id)
        })
        .collect();
    let mut result = vec![];
    while !pending.is_empty() {
        let mut ids = vec![pending.remove(0)];
        let mut pos = 0;
        while pos < ids.len() {
            let i = ids[pos];
            pos += 1;
            for &via in &neighbors[i] {
                if let Some(k) = pending.iter().position(|&v| v == via) {
                    ids.push(pending.remove(k));
                }
                for &j in &neighbors[via] {
                    if let Some(k) = pending.iter().position(|&v| v == j) {
                        ids.push(pending.remove(k));
                    }
                }
            }
        }
        if (2..=8).contains(&ids.len()) {
            result.push(ids);
        }
    }
    result
}
pub(crate) fn allocations(nums: &[Num], graph: &Diagonal) -> Option<Move> {
    let links = &graph.links;
    let cross = &graph.cross;
    let mut limits = vec![[0; 4]; nums.len()];
    for e in links {
        limits[e.from][e.dir] = e.limit;
        limits[e.to][OPP[e.dir]] = e.limit;
    }
    let mut sources: Vec<Vec<Value>> = vec![vec![]; nums.len()];
    let mut domains: Domains = nums
        .iter()
        .map(|n| {
            let mut rows: Vec<Draw> = (0..81)
                .map(|i| DIRS.map(|d| (i / 3_i32.pow(d as u32)) % 3))
                .filter(|row| {
                    DIRS.into_iter().all(|d| row[d] <= limits[n.id][d])
                        && (n.unknown || row.iter().sum::<i32>() == n.remain)
                })
                .collect();
            for d in DIRS {
                let next = NEXT[d];
                if !rows.iter().any(|r| r[d] > 0 && r[next] > 0) {
                    continue;
                }
                if let Some(proof) = graph.conflict([n.id, n.adj[d]], [n.id, n.adj[next]]) {
                    sources[n.id].extend(proof);
                    rows.retain(|r| r[d] == 0 || r[next] == 0);
                }
            }
            rows
        })
        .collect();
    let initial = domains.clone();
    if !propagate(&mut domains, links, Some(cross)) {
        return None;
    }
    let mut patterns = vec![];
    for ids in groups(nums, &domains, links) {
        let mut contacts = vec![0; nums.len()];
        for e in links {
            if ids.contains(&e.from) {
                contacts[e.to] += 1;
            }
            if ids.contains(&e.to) {
                contacts[e.from] += 1;
            }
        }
        let inside: Vec<_> = links
            .iter()
            .copied()
            .filter(|e| {
                (ids.contains(&e.from) && (ids.contains(&e.to) || contacts[e.to] >= 2))
                    || (ids.contains(&e.to) && contacts[e.from] >= 2)
            })
            .collect();
        let mut local = 0;
        let mut adjacent = 0;
        let mut masks = 0;
        let mut possible: Domains = vec![vec![]; nums.len()];
        for mask in 0..1 << ids.len() {
            let mut reduced = initial.clone();
            for (k, &id) in ids.iter().enumerate() {
                reduced[id].retain(|r| vertical(r) == (mask & (1 << k) != 0));
            }
            if !propagate(&mut reduced, &inside, None) {
                continue;
            }
            local += 1;
            if !propagate(&mut reduced, links, None) {
                continue;
            }
            adjacent += 1;
            if !patterns.is_empty() {
                for (id, rows) in reduced.iter_mut().enumerate() {
                    rows.retain(|r| domains[id].contains(r));
                }
            }
            if !propagate(&mut reduced, links, Some(cross)) {
                continue;
            }
            masks += 1;
            for (id, rows) in reduced.into_iter().enumerate() {
                for row in rows {
                    insert(&mut possible[id], row);
                }
            }
        }
        if masks == 0 {
            return None;
        }
        patterns.push((ids, local, adjacent, masks));
        for (id, rows) in domains.iter_mut().enumerate() {
            rows.retain(|r| possible[id].contains(r));
        }
    }
    for e in links {
        let min = domains[e.from].iter().map(|r| r[e.dir]).min()?;
        let max = domains[e.from].iter().map(|r| r[e.dir]).max()?;
        if min == 0 && max == e.limit {
            continue;
        }
        let mut checked = vec![e.from, e.to];
        let mut reasons = vec![];
        for (ids, local, adjacent, masks) in &patterns {
            for &id in ids {
                insert(&mut checked, id);
            }
            reasons.push(reason(
                "straightGroup",
                json!([1 << ids.len(), local, adjacent, masks]),
                json!({"blue":ids}),
            ));
        }
        for (id, rows) in domains.iter().enumerate() {
            if initial[id].len() != rows.len() {
                insert(&mut checked, id);
            }
        }
        for id in checked.clone() {
            for next in nums[id].adj {
                if sources.get(next).is_some_and(|s| !s.is_empty()) {
                    insert(&mut checked, next);
                }
            }
        }
        let mut printed = vec![];
        for (id, rows) in domains.iter().enumerate() {
            if !checked.contains(&id) {
                continue;
            }
            for row in &sources[id] {
                if !printed.contains(row) {
                    printed.push(row.clone());
                    reasons.push(row.clone());
                }
            }
            let directions = DIRS.map(|d| {
                let mut values: Vec<_> = rows.iter().map(|r| r[d]).collect();
                values.sort_unstable();
                values.dedup();
                values
            });
            reasons.push(reason(
                "distribution",
                json!([rows.len(), directions]),
                json!({"blue":[id]}),
            ));
        }
        let target = [e.from, e.to];
        reasons.push(reason(
            "result",
            json!([min, max]),
            if min > 0 {
                json!({"forced":[target]})
            } else if max > 0 {
                json!({"candidates":[target]})
            } else {
                json!({"blocked":[target]})
            },
        ));
        return Some(Move {
            edge: *e,
            min,
            max,
            checked,
            reasons,
            crossing: false,
        });
    }
    None
}
