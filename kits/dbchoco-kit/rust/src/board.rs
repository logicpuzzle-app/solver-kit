#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clue {
    None,
    Unknown,
    Number(u32),
}
impl Clue {
    pub(crate) fn size(self) -> Option<usize> {
        match self {
            Self::Number(n) if n > 0 => Some(n as usize),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    w: usize,
    h: usize,
    gray: Vec<bool>,
    clues: Vec<Clue>,
    edges: Vec<(usize, usize)>,
    pub(crate) adjacent: Vec<Vec<(usize, usize)>>,
    pub(crate) vertices: Vec<[usize; 4]>,
}

impl Puzzle {
    pub fn new(w: usize, h: usize, gray: Vec<bool>, clues: Vec<Clue>) -> Option<Self> {
        let n = w.checked_mul(h)?;
        if w == 0
            || h == 0
            || n != gray.len()
            || n != clues.len()
            || n > 1_000_000
            || clues
                .iter()
                .any(|c| matches!(c, Clue::Number(n) if *n > 1_126_351))
        {
            return None;
        }
        let mut edges = Vec::new();
        for y in 0..h {
            for x in 0..w - 1 {
                edges.push((y * w + x, y * w + x + 1));
            }
        }
        for i in 0..w * (h - 1) {
            edges.push((i, i + w));
        }
        let mut adjacent = vec![Vec::new(); n];
        for (e, &(a, b)) in edges.iter().enumerate() {
            adjacent[a].push((b, e));
            adjacent[b].push((a, e));
        }
        let mut vertices = Vec::new();
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                let v = y * (w - 1) + x;
                let u = (w - 1) * h + y * w + x;
                vertices.push([v, v + w - 1, u, u + 1]);
            }
        }
        Some(Self {
            w,
            h,
            gray,
            clues,
            edges,
            adjacent,
            vertices,
        })
    }
    pub fn w(&self) -> usize {
        self.w
    }
    pub fn h(&self) -> usize {
        self.h
    }
    pub fn len(&self) -> usize {
        self.gray.len()
    }
    pub fn is_empty(&self) -> bool {
        self.gray.is_empty()
    }
    pub fn gray(&self) -> &[bool] {
        &self.gray
    }
    pub fn clues(&self) -> &[Clue] {
        &self.clues
    }
    pub fn edges(&self) -> &[(usize, usize)] {
        &self.edges
    }
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
    pub fn edge_cells(&self, edge: usize) -> Option<(usize, usize)> {
        self.edges.get(edge).copied()
    }
    pub(crate) fn groups(
        &self,
        mut link: impl FnMut(usize, usize, usize) -> bool,
    ) -> (Vec<usize>, Vec<Vec<usize>>) {
        let mut ids = vec![usize::MAX; self.len()];
        let mut groups = Vec::new();
        for i in 0..self.len() {
            if ids[i] != usize::MAX {
                continue;
            }
            let mut group = vec![i];
            ids[i] = groups.len();
            let mut head = 0;
            while head < group.len() {
                let a = group[head];
                head += 1;
                for &(b, e) in &self.adjacent[a] {
                    if ids[b] == usize::MAX && link(a, b, e) {
                        ids[b] = groups.len();
                        group.push(b);
                    }
                }
            }
            group.sort_unstable();
            groups.push(group);
        }
        (ids, groups)
    }
}

// Normalized geometry, independent of the location of a tile.
pub(crate) fn orientations(p: &Puzzle, cells: &[usize]) -> Vec<Vec<(i32, i32)>> {
    crate::polyomino::orientations(&crate::polyomino::coordinates(p.w(), cells))
}
