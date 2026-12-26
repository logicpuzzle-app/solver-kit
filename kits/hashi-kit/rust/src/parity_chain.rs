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
