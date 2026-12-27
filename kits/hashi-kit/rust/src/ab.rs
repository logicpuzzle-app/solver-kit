// AB.ts
use crate::{
    color_balance::{edge, region_balance, Move},
    num::Num,
    wide_balance, DIRS, NONE,
};
fn expand(
    adj: &[[usize; 4]],
    colors: &[(usize, usize)],
    sources: &[usize],
    dirs: &[usize],
) -> Option<Vec<(usize, usize)>> {
    let mut next = colors.to_vec();
    for &id in sources {
        let color = 1 - colors.iter().find(|&&(i, _)| i == id)?.1;
        for &d in dirs {
            let to = adj[id][d];
            if to == NONE || colors.iter().any(|&(i, _)| i == to) {
                continue;
            }
            if adj[to].iter().any(|&k| next.contains(&(k, color))) {
                return None;
            }
            if let Some(c) = next.iter_mut().find(|(i, _)| *i == to) {
                c.1 = color;
            } else {
                next.push((to, color));
            }
        }
    }
    (next.len() > colors.len()).then_some(next)
}
pub(crate) fn adjacency(nums: &[Num]) -> Vec<[usize; 4]> {
    nums.iter()
        .map(|n| {
            DIRS.map(|d| {
                if n.limits[d] != 0 && edge(nums, n.id, d).limit != 0 {
                    n.adj[d]
                } else {
                    NONE
                }
            })
        })
        .collect()
}
pub(crate) fn balance(nums: &[Num]) -> Option<(Move, usize)> {
    let all = adjacency(nums);
    let adj: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(id, row)| {
            row.map(|to| {
                if nums[id].unknown || (to != NONE && nums[to].unknown) {
                    NONE
                } else {
                    to
                }
            })
        })
        .collect();
    let mut rectangles = vec![];
    for n in nums {
        let a = n.id;
        let b = adj[a][2];
        if b == NONE {
            continue;
        }
        let c = adj[b][3];
        if c == NONE {
            continue;
        }
        let d = adj[c][0];
        if d == NONE || adj[d][1] != a {
            continue;
        }
        let rect = vec![(a, 0), (b, 1), (c, 0), (d, 1)];
        let kind = if n.remain + nums[c].remain - nums[b].remain - nums[d].remain == 0 {
            2
        } else {
            3
        };
        if let Some(m) = region_balance(nums, &rect) {
            return Some((m, kind));
        }
        rectangles.push(rect);
    }
    let mut seen = vec![];
    let mut regions = vec![];
    let mut add = |colors: Vec<(usize, usize)>| {
        let mut key: Vec<_> = colors.iter().map(|&(i, _)| i).collect();
        key.sort_unstable();
        if !seen.contains(&key) {
            seen.push(key);
            regions.push(colors);
        }
    };
    for rect in &rectangles {
        for &(id, _) in rect {
            if let Some(c) = expand(&adj, rect, &[id], &DIRS) {
                add(c);
            }
        }
        for d in DIRS {
            let mut layer = rect.clone();
            while let Some(c) = expand(
                &adj,
                &layer,
                &layer.iter().map(|&(i, _)| i).collect::<Vec<_>>(),
                &[d],
            ) {
                layer = c;
                add(layer.clone());
            }
        }
    }
    regions.sort_by_key(Vec::len);
    for region in &regions {
        if let Some(m) = region_balance(nums, region) {
            return Some((m, 4));
        }
    }
    rectangles.extend(regions);
    if let Some(graph) = crate::diagonal_ab::Diagonal::new(nums, &all) {
        if let Some(m) = graph.movement(&rectangles) {
            return Some((m, 4));
        }
        if let Some(m) = crate::distributions::allocations(nums, &graph) {
            return Some((m, 4));
        }
    }
    wide_balance::balance(nums, &all)
}
