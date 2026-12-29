use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Clue {
    None,
    Unknown,
    Number(u16),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Puzzle {
    w: usize,
    h: usize,
    clues: Vec<Clue>,
}

impl Puzzle {
    pub fn new(w: usize, h: usize, clues: Vec<Clue>) -> Option<Self> {
        if w == 0
            || h == 0
            || w.checked_mul(h) != Some(clues.len())
            || clues
                .iter()
                .any(|c| matches!(c, Clue::Number(n) if *n > 4095))
        {
            return None;
        }
        Some(Self { w, h, clues })
    }

    pub fn w(&self) -> usize {
        self.w
    }
    pub fn h(&self) -> usize {
        self.h
    }
    pub fn clues(&self) -> &[Clue] {
        &self.clues
    }
    pub fn len(&self) -> usize {
        self.clues.len()
    }
    pub fn is_empty(&self) -> bool {
        self.clues.is_empty()
    }
}

// Geometry is immutable and shared by all human deductions.
pub(crate) struct Geometry<'a> {
    pub p: &'a Puzzle,
    pub neighbours: Vec<[Option<usize>; 4]>,
    pub squares: Vec<[usize; 4]>,
    pub circles: Vec<usize>,
    pub rays: Vec<Vec<crate::techniques::Pattern>>,
    pub rays_at: Vec<Vec<usize>>,
    pub ray_pairs: Vec<Vec<usize>>,
    pub ray_near: Vec<Vec<usize>>,
    pub three_squares: Vec<crate::techniques::three_square::Choice>,
    pub holes: Vec<Vec<crate::techniques::hole::Hole>>,
    pub extensions: Vec<Vec<crate::techniques::white_extension::Corner>>,
    pub read_rules: Vec<Vec<crate::techniques::read::Rule>>,
}

impl<'a> Geometry<'a> {
    #[cfg(test)]
    pub fn new(p: &'a Puzzle) -> Self {
        Self::with_patterns(p, false)
    }

    pub fn with_patterns(p: &'a Puzzle, patterns: bool) -> Self {
        let neighbours = (0..p.len())
            .map(|i| {
                let (x, y) = (i % p.w(), i / p.w());
                [
                    (y > 0).then(|| i - p.w()),
                    (x + 1 < p.w()).then(|| i + 1),
                    (y + 1 < p.h()).then(|| i + p.w()),
                    (x > 0).then(|| i - 1),
                ]
            })
            .collect();
        let mut squares = Vec::new();
        for y in 0..p.h() - 1 {
            for x in 0..p.w() - 1 {
                let i = y * p.w() + x;
                squares.push([i, i + 1, i + p.w(), i + p.w() + 1]);
            }
        }
        let circles = p
            .clues()
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (*c != Clue::None).then_some(i))
            .collect();
        let mut g = Self {
            p,
            neighbours,
            squares,
            circles,
            rays: Vec::new(),
            rays_at: vec![Vec::new(); p.len()],
            ray_pairs: Vec::new(),
            ray_near: Vec::new(),
            three_squares: Vec::new(),
            holes: Vec::new(),
            extensions: Vec::new(),
            read_rules: Vec::new(),
        };
        g.rays = g
            .circles
            .iter()
            .map(|&i| crate::techniques::patterns(&g, i))
            .collect();
        for (a, rays) in g.rays.iter().enumerate() {
            for &(i, _) in rays.iter().flatten() {
                if g.rays_at[i].last() != Some(&a) {
                    g.rays_at[i].push(a);
                }
            }
        }
        for (a, rays) in g.rays.iter().enumerate() {
            let mut near = Vec::new();
            let mut dependencies = Vec::new();
            for &(i, _) in rays.iter().flatten() {
                for j in std::iter::once(i).chain(g.neighbours[i].into_iter().flatten()) {
                    for k in std::iter::once(j).chain(g.neighbours[j].into_iter().flatten()) {
                        near.extend(g.rays_at[k].iter().copied().filter(|&b| b > a));
                        dependencies.push(k);
                    }
                }
            }
            near.sort_unstable();
            near.dedup();
            g.ray_pairs.push(near);
            dependencies.sort_unstable();
            dependencies.dedup();
            g.ray_near.push(dependencies);
        }
        if patterns {
            g.holes = crate::techniques::hole::build(&g);
            g.extensions = crate::techniques::white_extension::build(&g);
        }
        g.read_rules = crate::techniques::read::affected_rules(&g);
        g
    }
}
