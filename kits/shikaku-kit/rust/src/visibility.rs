// Replay the displayed ownership, independently of the solver's deductions.
use crate::{Clue, Puzzle, Rect, Step};

const UNKNOWN_CAP: usize = 4000;
const REACH_CAP: usize = 400;

#[derive(Default)]
pub(crate) struct Visibility {
    pub obvious_scarcity: f64,
    pub no_obvious_count: usize,
    pub no_obvious_share: f64,
    pub ambiguity_mean: f64,
    pub ambiguity_count: usize,
    pub ambiguity_share: f64,
    pub ambiguity4_count: usize,
    pub ambiguity_max: f64,
    pub visible_reach_mean: f64,
}

fn prefix(p: &Puzzle, occupied: impl Iterator<Item = bool>, sums: &mut [usize]) {
    let stride = p.w() + 1;
    for (i, filled) in occupied.enumerate() {
        let j = (i / p.w() + 1) * stride + i % p.w() + 1;
        sums[j] = sums[j - 1] + sums[j - stride] - sums[j - stride - 1] + usize::from(filled);
    }
}

fn count(sums: &[usize], stride: usize, r: Rect) -> usize {
    let top = r.y * stride;
    let bottom = (r.y + r.h) * stride;
    sums[bottom + r.x + r.w] + sums[top + r.x] - sums[top + r.x + r.w] - sums[bottom + r.x]
}

fn visible_rects(p: &Puzzle, sums: &[usize], cell: usize, clue: Clue) -> Vec<Rect> {
    let (cx, cy) = (cell % p.w(), cell / p.w());
    let stride = p.w() + 1;
    let mut list = Vec::new();
    match clue {
        Clue::Number(n) => {
            let n = n as usize;
            for w in 1..=n.min(p.w()) {
                if !n.is_multiple_of(w) {
                    continue;
                }
                let h = n / w;
                if h > p.h() {
                    continue;
                }
                for x in (cx + 1).saturating_sub(w)..=cx.min(p.w() - w) {
                    for y in (cy + 1).saturating_sub(h)..=cy.min(p.h() - h) {
                        let r = Rect { x, y, w, h };
                        if count(sums, stride, r) == 1 {
                            list.push(r);
                        }
                    }
                }
            }
        }
        Clue::Unknown => {
            // Same order as the reference replay. Once another clue is
            // included, further extensions in that direction are impossible.
            for x in (0..=cx).rev() {
                for y in (0..=cy).rev() {
                    let mut r = Rect {
                        x,
                        y,
                        w: cx - x + 1,
                        h: cy - y + 1,
                    };
                    if count(sums, stride, r) != 1 {
                        break;
                    }
                    for right in cx..p.w() {
                        r.w = right - x + 1;
                        r.h = cy - y + 1;
                        if count(sums, stride, r) != 1 {
                            break;
                        }
                        for bottom in cy..p.h() {
                            r.h = bottom - y + 1;
                            if count(sums, stride, r) != 1 {
                                break;
                            }
                            list.push(r);
                            if list.len() == UNKNOWN_CAP {
                                return list;
                            }
                        }
                    }
                }
            }
        }
    }
    list
}

fn initial_reach(p: &Puzzle, lists: &[Vec<Rect>]) -> Vec<usize> {
    let stride = p.w() + 1;
    let mut diff = vec![0i32; stride * (p.h() + 1)];
    let mut reach = vec![0; p.len()];
    for list in lists {
        diff.fill(0);
        for r in list.iter().take(REACH_CAP) {
            let top = r.y * stride;
            let bottom = (r.y + r.h) * stride;
            diff[top + r.x] += 1;
            diff[top + r.x + r.w] -= 1;
            diff[bottom + r.x] -= 1;
            diff[bottom + r.x + r.w] += 1;
        }
        for (y, row) in reach.chunks_mut(p.w()).enumerate() {
            let mut horizontal = 0;
            for (x, value) in row.iter_mut().enumerate() {
                let i = y * stride + x;
                horizontal += diff[i];
                diff[i] = horizontal + if y == 0 { 0 } else { diff[i - stride] };
                *value += usize::from(diff[i] > 0);
            }
        }
    }
    reach
}

pub(crate) fn replay(p: &Puzzle, steps: &[Step]) -> Visibility {
    let mut stats = Visibility::default();
    if steps.is_empty() {
        return stats;
    }
    let stride = p.w() + 1;
    let mut sums = vec![0; stride * (p.h() + 1)];
    let mut occupied: Vec<_> = p.clues().iter().map(Option::is_some).collect();
    prefix(p, occupied.iter().copied(), &mut sums);
    let mut lists: Vec<_> = p
        .numbers()
        .iter()
        .map(|&(cell, clue)| visible_rects(p, &sums, cell, clue))
        .collect();
    let reach = initial_reach(p, &lists);
    let mut done: Vec<_> = lists
        .iter()
        .map(|list| list.len() == 1 && list[0].area() == 1)
        .collect();
    let mut bounds: Vec<_> = p
        .numbers()
        .iter()
        .map(|&(cell, _)| Rect {
            x: cell % p.w(),
            y: cell / p.w(),
            w: 1,
            h: 1,
        })
        .collect();
    let mut owned = vec![1; lists.len()];

    for (index, step) in steps.iter().enumerate() {
        let remaining = done.iter().filter(|&&fixed| !fixed).count();
        let obvious = lists
            .iter()
            .zip(&done)
            .filter(|(list, fixed)| !**fixed && list.len() == 1)
            .count();
        stats.obvious_scarcity += ((remaining + 1) as f64 / (obvious + 1) as f64).ln();
        stats.no_obvious_count += usize::from(obvious == 0);

        let c = step
            .cells
            .iter()
            .map(|&(_, id)| lists[id].len())
            .min()
            .unwrap_or(1)
            .max(1);
        let amb = (c as f64).ln();
        stats.ambiguity_mean += amb;
        stats.ambiguity_max = stats.ambiguity_max.max(amb);
        stats.ambiguity_count += usize::from(c >= 2);
        stats.ambiguity4_count += usize::from(c >= 4);
        let min_reach = step
            .cells
            .iter()
            .map(|&(cell, _)| reach[cell])
            .min()
            .unwrap_or(1);
        stats.visible_reach_mean += (min_reach.max(1) as f64).ln();

        if index + 1 == steps.len() {
            break;
        }

        // Only the newly displayed cells affect the lists. The owned bounding
        // box and occupied-cell prefix sum test each rectangle in constant time.
        for &(cell, id) in &step.cells {
            occupied[cell] = true;
            owned[id] += 1;
            let (x, y) = (cell % p.w(), cell / p.w());
            let b = &mut bounds[id];
            let right = (b.x + b.w).max(x + 1);
            let bottom = (b.y + b.h).max(y + 1);
            b.x = b.x.min(x);
            b.y = b.y.min(y);
            b.w = right - b.x;
            b.h = bottom - b.y;
        }
        prefix(p, occupied.iter().copied(), &mut sums);
        for (id, list) in lists.iter_mut().enumerate() {
            if done[id] {
                continue;
            }
            let b = bounds[id];
            list.retain(|r| {
                r.x <= b.x
                    && r.y <= b.y
                    && r.x + r.w >= b.x + b.w
                    && r.y + r.h >= b.y + b.h
                    && count(&sums, stride, *r) == owned[id]
            });
        }
        for &id in &step.rects {
            done[id] = true;
        }
    }

    let n = steps.len() as f64;
    stats.obvious_scarcity /= n;
    stats.no_obvious_share = stats.no_obvious_count as f64 / n;
    stats.ambiguity_mean /= n;
    stats.ambiguity_share = stats.ambiguity_count as f64 / n;
    stats.visible_reach_mean /= n;
    stats
}
