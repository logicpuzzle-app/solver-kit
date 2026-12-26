// Difficulty.ts
use crate::{board::Solver, insert, where_draw, Draw, DIRS};
pub(crate) const LEVELS: [f64; 17] = [
    1., 1.5, 2., 3., 4., 4.25, 4.5, 4.625, 4.75, 4.775, 4.79, 4.8, 4.9, 4.95, 4.975, 5., 6.,
];
pub(crate) struct Candidate {
    pub id: usize,
    pub draw: Draw,
    pub code: &'static str,
    pub level: f64,
}
fn inspect(solver: &Solver, id: usize) -> Result<Option<Candidate>, &'static str> {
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
        "1U01"
            | "1X01"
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
