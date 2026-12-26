// SpanningTree.ts
use crate::{color_balance::edge, insert, num::Num, NONE};
pub(crate) fn limits(nums: &[Num]) -> Vec<(usize, usize, usize, i32)> {
    let mut islands = vec![];
    let mut remaining = 0;
    for n in nums {
        insert(&mut islands, n.parent);
        remaining += n.remain;
    }
    if remaining == 0 || remaining != 2 * (islands.len() as i32 - 1) {
        return vec![];
    }
    let mut changes = vec![];
    for n in nums {
        if n.remain == 0 {
            continue;
        }
        for d in [2, 3] {
            let to = n.adj[d];
            if to == NONE {
                continue;
            }
            let max = i32::from(n.parent != nums[to].parent);
            if edge(nums, n.id, d).limit > max {
                changes.push((n.id, to, d, max));
            }
        }
    }
    changes
}
