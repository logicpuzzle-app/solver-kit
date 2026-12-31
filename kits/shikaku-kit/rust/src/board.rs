use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Clue {
    Unknown,
    Number(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
impl Rect {
    pub(crate) fn cells(self, width: usize) -> impl Iterator<Item = usize> {
        (self.y..self.y + self.h)
            .flat_map(move |y| (self.x..self.x + self.w).map(move |x| y * width + x))
    }
    pub(crate) fn area(self) -> usize {
        self.w * self.h
    }
    pub(crate) fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
    pub(crate) fn contains(self, i: usize, width: usize) -> bool {
        let (x, y) = (i % width, i / width);
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    w: usize,
    h: usize,
    clues: Vec<Option<Clue>>,
    numbers: Vec<(usize, Clue)>,
}
impl Puzzle {
    pub fn new(w: usize, h: usize, clues: Vec<Option<Clue>>) -> Option<Self> {
        if w == 0
            || h == 0
            || w.checked_mul(h)? != clues.len()
            || clues
                .iter()
                .any(|c| matches!(c, Some(Clue::Number(0 | 1126352..=u32::MAX))))
        {
            return None;
        }
        let numbers = clues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.map(|v| (i, v)))
            .collect();
        Some(Self {
            w,
            h,
            clues,
            numbers,
        })
    }
    pub fn w(&self) -> usize {
        self.w
    }
    pub fn h(&self) -> usize {
        self.h
    }
    pub fn len(&self) -> usize {
        self.clues.len()
    }
    pub fn is_empty(&self) -> bool {
        self.clues.is_empty()
    }
    pub fn clues(&self) -> &[Option<Clue>] {
        &self.clues
    }
    pub fn numbers(&self) -> &[(usize, Clue)] {
        &self.numbers
    }
    pub fn edge_count(&self) -> usize {
        (self.w - 1) * self.h + self.w * (self.h - 1)
    }
    pub fn edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.len())
            .filter(|i| i % self.w + 1 < self.w)
            .map(|i| (i, i + 1))
            .chain((0..self.len() - self.w).map(|i| (i, i + self.w)))
    }
    pub(crate) fn area_possible(&self) -> bool {
        let minimum: u64 = self
            .numbers
            .iter()
            .map(|&(_, c)| match c {
                Clue::Unknown => 1,
                Clue::Number(n) => u64::from(n),
            })
            .sum();
        !self.numbers.is_empty()
            && minimum <= self.len() as u64
            && (minimum == self.len() as u64
                || self.numbers.iter().any(|&(_, c)| c == Clue::Unknown))
    }
}
