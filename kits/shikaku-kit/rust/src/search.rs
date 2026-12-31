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
    fn dfs(&mut self, rows: &mut [Row], remaining: usize) {
        let start = self.chosen.len();
        self.walk(rows, remaining);
        self.chosen.truncate(start);
    }
    fn walk(&mut self, mut rows: &mut [Row], mut remaining: usize) {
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
                return;
            }
            let choices = self.choices(rows);
            match choices.as_slice() {
                [] => return,
                [r] => {
                    // A forced row needs no recursion or extra candidate buffer.
                    self.chosen.push(*r);
                    remaining -= r.area();
                    let end = partition(rows, *r);
                    rows = &mut rows[..end];
                }
                _ => {
                    for r in choices {
                        let end = partition(rows, r);
                        self.chosen.push(r);
                        self.dfs(&mut rows[..end], remaining - r.area());
                        self.chosen.pop();
                        if self.result.solutions >= self.max || self.result.exhausted {
                            break;
                        }
                    }
                    return;
                }
            }
        }
    }
}
// All rows remain in the slice. Recursion only uses the compatible prefix,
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
    if p.len() > 4096 || node_limit == 0 {
        result.exhausted = true;
        return result;
    }
    let stride = p.w() + 1;
    let mut counts = vec![0usize; stride * (p.h() + 1)];
    let mut ids = vec![0usize; counts.len()];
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
                    index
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
    let mut rows = Vec::new();
    for y in 0..p.h() {
        for x in 0..p.w() {
            let a = y * stride + x;
            for b in y + 1..=p.h() {
                for r in x + 1..=p.w() {
                    let br = b * stride + r;
                    let n =
                        counts[br] + counts[a] - counts[b * stride + x] - counts[y * stride + r];
                    if n > 1 {
                        break;
                    }
                    if n == 0 {
                        continue;
                    }
                    let area = (b - y) * (r - x);
                    let id = ids[br] + ids[a] - ids[b * stride + x] - ids[y * stride + r] - 1;
                    let valid = match p.numbers()[id].1 {
                        Clue::Number(v) => v as usize == area,
                        Clue::Unknown => area <= unknown_max,
                    };
                    if !valid {
                        continue;
                    }
                    if rows.len() >= 500_000 {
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
