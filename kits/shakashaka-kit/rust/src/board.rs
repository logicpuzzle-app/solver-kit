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
            || clues.iter().any(|c| matches!(c, Clue::Number(n) if *n > 4))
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

impl Puzzle {
    pub(crate) fn neighbors(&self, i: usize) -> [Option<usize>; 4] {
        let (x, y) = (i % self.w, i / self.w);
        [
            (y > 0).then(|| i - self.w),
            (x + 1 < self.w).then(|| i + 1),
            (y + 1 < self.h).then(|| i + self.w),
            (x > 0).then(|| i - 1),
        ]
    }
}
