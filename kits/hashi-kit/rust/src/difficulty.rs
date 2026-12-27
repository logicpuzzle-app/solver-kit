// Difficulty.ts
use crate::{board::Solver, insert, where_draw, Draw, DIRS};
pub(crate) const LEVELS: [f64; 24] = [
    1., 1.5, 2., 3., 4., 4.25, 4.5, 4.625, 4.75, 4.76, 4.77, 4.772, 4.775, 4.79, 4.795, 4.8, 4.9,
    4.95, 4.96, 4.975, 4.99, 4.995, 5., 6.,
];
pub(crate) struct Candidate {
    pub id: usize,
    pub draw: Draw,
    pub code: &'static str,
    pub level: f64,
}
pub(crate) fn inspect(solver: &Solver, id: usize) -> Result<Option<Candidate>, &'static str> {
    let n = &solver.nums[id];
    if n.remain == 0 && !n.unknown {
        return Ok(None);
    }
    let (draw, code) = solver.preview(id);
    if code.starts_with('9') || code == "ERR" {
        return Err(code);
    }
    if !code.starts_with('1') {
        return Ok(None);
    }
    let simple = matches!(
        code,
        "1X01"
            | "1B00"
            | "1101"
            | "1301"
            | "1501"
            | "1701"
            | "1211"
            | "12111"
            | "12112"
            | "1311"
            | "13111"
            | "13112"
            | "1411"
            | "1511"
            | "15111"
            | "15112"
            | "1611"
    );
    if !simple && n.limits.iter().sum::<i32>() - n.remain == 1 {
        let minimum = where_draw(|d| n.limits[d] > 1);
        if minimum.contains(&1) && DIRS.iter().any(|&d| minimum[d] < draw[d]) {
            return Ok(Some(Candidate {
                id: n.id,
                draw: minimum,
                code: "1B00",
                level: 1.,
            }));
        }
    }
    Ok(Some(Candidate {
        id: n.id,
        draw,
        code,
        level: if simple { 1. } else { 2. },
    }))
}
pub(crate) struct Queue {
    dirty: Vec<usize>,
    buckets: [Vec<usize>; 2],
}
impl Queue {
    pub fn new(n: usize) -> Self {
        Self {
            dirty: (0..n).collect(),
            buckets: [vec![], vec![]],
        }
    }
    pub fn invalidate(&mut self, ids: impl IntoIterator<Item = usize>) {
        for id in ids {
            insert(&mut self.dirty, id);
        }
    }
    pub fn take(&mut self, solver: &Solver, max: f64) -> Result<Option<Candidate>, &'static str> {
        for id in self.dirty.drain(..) {
            for b in &mut self.buckets {
                b.retain(|&i| i != id);
            }
            if let Some(c) = inspect(solver, id)? {
                self.buckets[c.level as usize - 1].push(id);
            }
        }
        for (i, b) in self.buckets.iter_mut().enumerate() {
            if i as f64 + 1. > max {
                break;
            }
            if let Some(&id) = b.iter().min() {
                b.retain(|&i| i != id);
                let c = inspect(solver, id)?.ok_or("ERR")?;
                if c.level != i as f64 + 1. {
                    return Err("ERR");
                }
                return Ok(Some(c));
            }
        }
        Ok(None)
    }
}

// SearchLoad from Difficulty.ts. Only the main history contributes to load.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SearchCost {
    pub candidates: usize,
    pub already: bool,
    pub points: usize,
}

#[derive(Default)]
pub(crate) struct SearchLoad {
    previous: Option<(Solver, Vec<usize>, bool)>,
}
fn capacity_only(solver: &Solver) -> bool {
    solver.has_unknown
        && solver
            .nums
            .iter()
            .all(|n| n.parent == solver.nums[0].parent)
}
fn by_capacity(n: &crate::num::Num, draw: Draw) -> bool {
    let slack = n.limits.iter().sum::<i32>() - n.remain;
    DIRS.into_iter()
        .all(|d| draw[d] <= (n.limits[d] - slack).max(0))
}
impl SearchLoad {
    pub fn record(
        &mut self,
        solver: &Solver,
        level: f64,
        id: usize,
        draw: Draw,
        code: &str,
    ) -> Option<SearchCost> {
        if level != 1. && level != 2. {
            self.previous = None;
            return None;
        }
        let only = capacity_only(solver);
        let mut ends = vec![id];
        ends.extend(
            DIRS.into_iter()
                .filter(|&d| draw[d] > 0)
                .map(|d| solver.nums[id].adj[d]),
        );
        let mut nearby = ends.clone();
        for end in ends {
            for n in solver.nums[end].adj {
                if n != crate::NONE {
                    insert(&mut nearby, n);
                }
            }
        }
        let (prev, near, prev_only) = self.previous.replace((solver.snapshot(), nearby, only))?;
        if code == "1X01" || near.contains(&id) {
            return None;
        }
        let mut candidates = 0;
        for n in &solver.nums {
            let Ok(Some(c)) = inspect(solver, n.id) else {
                continue;
            };
            if c.level != level || (only && !by_capacity(n, c.draw)) {
                continue;
            }
            if near.contains(&n.id) {
                return None;
            }
            candidates += 1;
        }
        if candidates == 0 {
            return None;
        }
        let already = inspect(&prev, id).ok().flatten().is_some_and(|c| {
            (!prev_only || (c.level == 1. && by_capacity(&prev.nums[id], c.draw)))
                && DIRS.into_iter().all(|d| draw[d] <= c.draw[d])
        });
        let points = if candidates == 1 {
            if already {
                5
            } else {
                4
            }
        } else if candidates <= 3 {
            2
        } else {
            1
        };
        Some(SearchCost {
            candidates,
            already,
            points,
        })
    }
}
