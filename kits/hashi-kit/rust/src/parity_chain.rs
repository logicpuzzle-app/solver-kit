// ParityChain.ts
use crate::{num::Num, DIRS};
pub(crate) fn path(nums: &[Num], active: &[usize]) -> Option<Vec<usize>> {
    if active.len() < 3 || active.iter().any(|&i| nums[i].remain != 1) {
        return None;
    }
    let mut inside = vec![vec![]; nums.len()];
    let mut ends = vec![];
    for &id in active {
        let n = &nums[id];
        let mut outside = false;
        for d in DIRS {
            if n.limits[d] == 0 {
                continue;
            }
            let to = n.adj[d];
            if nums[to].parent != n.parent {
                outside = true;
            } else {
                if n.hands[d] != 1 {
                    return None;
                }
                inside[id].push(to);
            }
        }
        if inside[id].len() != if outside { 1 } else { 2 } {
            return None;
        }
        if outside {
            ends.push(id);
        }
    }
    if ends.len() != 2 {
        return None;
    }
    let mut path = vec![ends[0].min(ends[1])];
    while path.len() < active.len() {
        let prev = path.len().checked_sub(2).map(|i| path[i]);
        let &next = inside[*path.last()?].iter().find(|&&i| Some(i) != prev)?;
        path.push(next);
    }
    (path.last() == Some(&ends[0].max(ends[1]))).then_some(path)
}

// A partial odd chain must have no usable exit from any remaining member
// outside the path except into a terminal island.
pub(crate) fn partial(nums: &[Num], members: &[usize]) -> Option<Vec<usize>> {
    use crate::{color_balance::edge, insert};
    let remaining: Vec<_> = members
        .iter()
        .copied()
        .filter(|&id| nums[id].remain > 0)
        .collect();
    if remaining.len() < 4 {
        return None;
    }
    let mut visited = vec![];
    for &start in &remaining {
        if visited.contains(&start) || nums[start].remain != 1 {
            continue;
        }
        let mut group = vec![start];
        let mut pos = 0;
        while pos < group.len() {
            let id = group[pos];
            pos += 1;
            insert(&mut visited, id);
            for dir in DIRS {
                if nums[id].limits[dir] == 0 {
                    continue;
                }
                let e = edge(nums, id, dir);
                if e.limit > 0 && nums[e.to].parent == nums[id].parent {
                    insert(&mut group, e.to);
                }
            }
        }
        if group.len() < 3 || group.len() % 2 == 0 || group.len() == remaining.len() {
            continue;
        }
        let Some(path) = path(nums, &group) else {
            continue;
        };
        let mut terminals = vec![nums[start].parent];
        let closed = remaining.iter().all(|&id| {
            group.contains(&id)
                || DIRS.into_iter().all(|dir| {
                    let n = &nums[id];
                    if n.limits[dir] == 0 {
                        return true;
                    }
                    let e = edge(nums, id, dir);
                    if e.limit <= 0 || nums[e.to].parent == n.parent {
                        return true;
                    }
                    if !n.ends[dir][1] || (e.limit != 1 && !n.ends[dir][2]) {
                        return false;
                    }
                    insert(&mut terminals, nums[e.to].parent);
                    true
                })
        });
        if !closed {
            continue;
        }
        let mut outside = vec![];
        for n in nums {
            if !terminals.contains(&n.parent) {
                insert(&mut outside, n.parent);
            }
            if outside.len() >= 2 {
                return Some(path);
            }
        }
    }
    None
}
