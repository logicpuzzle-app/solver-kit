use serde::Serialize;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Puzzle {
    w: usize,
    h: usize,
    pub(crate) vertical: Vec<bool>,
    pub(crate) horizontal: Vec<bool>,
    pub(crate) room_ids: Vec<usize>,
    pub(crate) rooms: Vec<Vec<usize>>,
    pub(crate) adj: Vec<Vec<usize>>,
    pub(crate) room_adj: Vec<Vec<usize>>,
    pub(crate) squares: Vec<[usize; 4]>,
    pub(crate) squares_at: Vec<Vec<[usize; 4]>>,
}
impl Puzzle {
    pub fn new(w: usize, h: usize, vertical: Vec<bool>, horizontal: Vec<bool>) -> Option<Self> {
        let n = w.checked_mul(h)?;
        if n == 0 || vertical.len() != (w - 1) * h || horizontal.len() != w * (h - 1) {
            return None;
        }
        let mut adj = vec![vec![]; n];
        let mut open = adj.clone();
        let mut squares = vec![];
        for i in 0..n {
            let (x, y) = (i % w, i / w);
            if x + 1 < w {
                adj[i].push(i + 1);
                adj[i + 1].push(i);
                if !vertical[y * (w - 1) + x] {
                    open[i].push(i + 1);
                    open[i + 1].push(i);
                }
            }
            if y + 1 < h {
                adj[i].push(i + w);
                adj[i + w].push(i);
                if !horizontal[i] {
                    open[i].push(i + w);
                    open[i + w].push(i);
                }
            }
            if x + 1 < w && y + 1 < h {
                squares.push([i, i + 1, i + w, i + w + 1]);
            }
        }
        let mut room_ids = vec![usize::MAX; n];
        let mut rooms = vec![];
        for i in 0..n {
            if room_ids[i] != usize::MAX {
                continue;
            }
            let r = rooms.len();
            let mut stack = vec![i];
            let mut cells = vec![];
            room_ids[i] = r;
            while let Some(j) = stack.pop() {
                cells.push(j);
                for &k in &open[j] {
                    if room_ids[k] == usize::MAX {
                        room_ids[k] = r;
                        stack.push(k);
                    }
                }
            }
            cells.sort_unstable();
            rooms.push(cells);
        }
        let mut squares_at = vec![vec![]; n];
        for &sq in &squares {
            for i in sq {
                squares_at[i].push(sq);
            }
        }
        Some(Self {
            w,
            h,
            vertical,
            horizontal,
            room_ids,
            rooms,
            adj,
            room_adj: open,
            squares,
            squares_at,
        })
    }
    pub fn w(&self) -> usize {
        self.w
    }
    pub fn h(&self) -> usize {
        self.h
    }
    pub fn len(&self) -> usize {
        self.room_ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.room_ids.is_empty()
    }
    pub fn vertical_borders(&self) -> &[bool] {
        &self.vertical
    }
    pub fn horizontal_borders(&self) -> &[bool] {
        &self.horizontal
    }
    pub fn room_ids(&self) -> &[usize] {
        &self.room_ids
    }
    pub fn rooms(&self) -> &[Vec<usize>] {
        &self.rooms
    }
}
// Classify a connected non-square tetromino by degree and straight triples.
pub(crate) fn shape(p: &Puzzle, a: &[usize]) -> u8 {
    let mut straight = 0;
    for &i in a {
        let neighbors: Vec<_> = p.adj[i].iter().filter(|j| a.contains(j)).copied().collect();
        if neighbors.len() == 3 {
            return 3;
        }
        if neighbors.len() == 2
            && (neighbors[0] % p.w == neighbors[1] % p.w
                || neighbors[0] / p.w == neighbors[1] / p.w)
        {
            straight += 1;
        }
    }
    straight
}
