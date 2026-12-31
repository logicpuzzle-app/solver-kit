use crate::{Clue, Puzzle};

#[derive(Debug, Clone)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<bool>>,
    pub exhausted: bool,
    pub nodes: u64,
}

// Independent exact cover. A row is generated from its top-left and
// bottom-right corners, and covers a rectangle of cells plus its clue.
#[derive(Clone, Copy)]
struct Row {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    clue: usize,
}
impl Row {
    fn contains(self, x: usize, y: usize) -> bool {
        self.left <= x && x < self.right && self.top <= y && y < self.bottom
    }
    fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
    fn area(self) -> usize {
        (self.right - self.left) * (self.bottom - self.top)
    }
}
struct Search<'a> {
    puzzle: &'a Puzzle,
    max: usize,
    limit: u64,
    result: Count,
    chosen: Vec<Row>,
}
impl Search<'_> {
    // Select the smallest unsatisfied exact-cover column (cell or clue).
    fn choices(&self, rows: &[Row]) -> Vec<Row> {
        // A difference grid counts rows covering each cell without expanding
        // a large unknown rectangle into an incidence list.
        let p = self.puzzle;
        let stride = p.w() + 1;
        let mut cover = vec![0i32; stride * (p.h() + 1)];
        let mut clue_cover = vec![0usize; p.numbers().len()];
        for r in rows {
            cover[r.top * stride + r.left] += 1;
            cover[r.top * stride + r.right] -= 1;
            cover[r.bottom * stride + r.left] -= 1;
            cover[r.bottom * stride + r.right] += 1;
            clue_cover[r.clue] += 1;
        }
        let mut occupied = vec![false; p.len()];
        let mut used = vec![false; p.numbers().len()];
        for r in &self.chosen {
            used[r.clue] = true;
            for y in r.top..r.bottom {
                for x in r.left..r.right {
                    occupied[y * p.w() + x] = true;
                }
            }
        }
        let mut best = usize::MAX;
        let mut best_clue = None;
        for (id, &count) in clue_cover.iter().enumerate() {
            if !used[id] && count < best {
                best = count;
                best_clue = Some(id);
            }
        }
        if best == 0 {
            return Vec::new();
        }
        let mut best_cell = (0, 0);
        for y in 0..p.h() {
            for x in 0..p.w() {
                let i = y * stride + x;
                if x > 0 {
                    cover[i] += cover[i - 1];
                }
                if y > 0 {
                    cover[i] += cover[i - stride];
                }
                if x > 0 && y > 0 {
                    cover[i] -= cover[i - stride - 1];
                }
                if !occupied[y * p.w() + x] && (cover[i] as usize) < best {
                    best = cover[i] as usize;
                    best_clue = None;
                    best_cell = (x, y);
                }
            }
        }
        if best == 0 {
            return Vec::new();
        }
        rows.iter()
            .copied()
            .filter(|r| {
                best_clue.map_or_else(|| r.contains(best_cell.0, best_cell.1), |id| r.clue == id)
            })
            .collect()
    }
    fn complete(&mut self) {
        self.result.solutions += 1;
        if self.result.first.is_none() {
            let mut groups = vec![0; self.puzzle.len()];
            for r in &self.chosen {
                for y in r.top..r.bottom {
                    for x in r.left..r.right {
                        groups[y * self.puzzle.w() + x] = r.clue;
                    }
                }
            }
            self.result.first = Some(
                self.puzzle
                    .edges()
                    .map(|(a, b)| groups[a] != groups[b])
                    .collect(),
            );
        }
    }
    fn dfs(&mut self, rows: &mut [Row], mut remaining: usize) {
        struct Frame {
            rows: usize,
            remaining: usize,
            chosen: usize,
            choices: Vec<Row>,
            next: usize,
        }
        let mut frames = Vec::<Frame>::new();
        let mut row_count = rows.len();
        loop {
            if self.result.solutions >= self.max || self.result.exhausted {
                return;
            }
            if self.result.nodes >= self.limit {
                self.result.exhausted = true;
                return;
            }
            self.result.nodes += 1;
            if remaining == 0 {
                self.complete();
                if self.result.solutions >= self.max {
                    return;
                }
            } else {
                let choices = self.choices(&rows[..row_count]);
                if let Some(&r) = choices.first() {
                    // A forced row requires no stack frame. A branch
                    // remembers the compatible prefix and its choice order.
                    if choices.len() > 1 {
                        frames.push(Frame {
                            rows: row_count,
                            remaining,
                            chosen: self.chosen.len(),
                            choices,
                            next: 1,
                        });
                    }
                    self.chosen.push(r);
                    remaining -= r.area();
                    row_count = partition(&mut rows[..row_count], r);
                    continue;
                }
            }
            // Restore the parent's compatible prefix and try the next
            // sibling, exactly as recursive DFS would do.
            loop {
                let Some(frame) = frames.last_mut() else {
                    return;
                };
                self.chosen.truncate(frame.chosen);
                if let Some(&r) = frame.choices.get(frame.next) {
                    frame.next += 1;
                    self.chosen.push(r);
                    remaining = frame.remaining - r.area();
                    row_count = partition(&mut rows[..frame.rows], r);
                    break;
                }
                frames.pop();
            }
        }
    }
}
// All rows remain in the slice. Each branch uses the compatible prefix,
// so returning to a sibling restores the full set without copying it.
fn partition(rows: &mut [Row], chosen: Row) -> usize {
    let mut end = 0;
    for i in 0..rows.len() {
        if !chosen.intersects(rows[i]) {
            rows.swap(end, i);
            end += 1;
        }
    }
    end
}
pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let mut result = Count {
        solutions: 0,
        first: None,
        exhausted: false,
        nodes: 0,
    };
    if max == 0 || !p.area_possible() {
        return result;
    }
    if p.len() > crate::MAX_CELLS || node_limit == 0 {
        result.exhausted = true;
        return result;
    }
    let stride = p.w() + 1;
    let mut counts = vec![0usize; stride * (p.h() + 1)];
    let mut ids = vec![0u64; counts.len()];
    let mut index = 0;
    for y in 0..p.h() {
        for x in 0..p.w() {
            let i = (y + 1) * stride + x + 1;
            let clue = p.clues()[y * p.w() + x];
            counts[i] = counts[i - 1] + counts[i - stride] - counts[i - stride - 1]
                + usize::from(clue.is_some());
            ids[i] = ids[i - 1] + ids[i - stride] - ids[i - stride - 1]
                + if clue.is_some() {
                    index += 1;
                    index as u64
                } else {
                    0
                };
        }
    }
    let min: usize = p
        .numbers()
        .iter()
        .map(|&(_, c)| match c {
            Clue::Unknown => 1,
            Clue::Number(n) => n as usize,
        })
        .sum();
    let unknown_max = p.len() - min + 1;
    let max_area = p
        .numbers()
        .iter()
        .map(|&(_, clue)| match clue {
            Clue::Unknown => unknown_max,
            Clue::Number(n) => n as usize,
        })
        .max()
        .unwrap();
    let mut rows = Vec::new();
    let cap = crate::candidate_limit(p.len(), 500_000, 32);
    for y in 0..p.h() {
        for x in 0..p.w() {
            let a = y * stride + x;
            let end = p.h() * stride + p.w();
            if counts[end] + counts[a] == counts[p.h() * stride + x] + counts[y * stride + p.w()] {
                continue;
            }
            'bottom: for b in y + 1..=p.h().min(y + max_area) {
                for r in x + 1..=p.w().min(x + max_area / (b - y)) {
                    let br = b * stride + r;
                    let n =
                        counts[br] + counts[a] - counts[b * stride + x] - counts[y * stride + r];
                    if n > 1 {
                        if r == x + 1 {
                            break 'bottom;
                        }
                        break;
                    }
                    if n == 0 {
                        continue;
                    }
                    let area = (b - y) * (r - x);
                    let id =
                        (ids[br] + ids[a] - ids[b * stride + x] - ids[y * stride + r] - 1) as usize;
                    let valid = match p.numbers()[id].1 {
                        Clue::Number(v) => v as usize == area,
                        Clue::Unknown => area <= unknown_max,
                    };
                    if !valid {
                        continue;
                    }
                    if rows.len() >= cap {
                        result.exhausted = true;
                        return result;
                    }
                    rows.push(Row {
                        left: x,
                        top: y,
                        right: r,
                        bottom: b,
                        clue: id,
                    });
                }
            }
        }
    }
    let mut s = Search {
        puzzle: p,
        max,
        limit: node_limit,
        result,
        chosen: Vec::new(),
    };
    s.dfs(&mut rows, p.len());
    s.result
}
