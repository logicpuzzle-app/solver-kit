use crate::{Clue, Puzzle};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    Length,
    NoBlack,
    Square(usize),
    Disconnected,
    BlackCircle(usize),
    Cape(usize),
    Sight(usize),
}
impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for RuleError {}

/// Validate a completed board directly from the rules.
pub fn check_solution(p: &Puzzle, black: &[bool]) -> Result<(), RuleError> {
    if black.len() != p.len() {
        return Err(RuleError::Length);
    }
    if !black.contains(&true) {
        return Err(RuleError::NoBlack);
    }
    let (w, h) = (p.w(), p.h());
    let dirs = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let cell = |x: isize, y: isize| {
        (x >= 0 && y >= 0 && x < w as isize && y < h as isize).then(|| y as usize * w + x as usize)
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if x + 1 < w
                && y + 1 < h
                && [i + 1, i + w, i + w + 1]
                    .iter()
                    .all(|&j| black[j] == black[i])
            {
                return Err(RuleError::Square(i));
            }
            let clue = p.clues()[i];
            if black[i] {
                if clue != Clue::None {
                    return Err(RuleError::BlackCircle(i));
                }
                continue;
            }
            let mut degree = 0;
            let mut visible = 1;
            for (dx, dy) in dirs {
                let (mut nx, mut ny) = (x as isize + dx, y as isize + dy);
                if cell(nx, ny).is_some_and(|j| !black[j]) {
                    degree += 1;
                }
                while cell(nx, ny).is_some_and(|j| !black[j]) {
                    visible += 1;
                    nx += dx;
                    ny += dy;
                }
            }
            if (degree == 1) != (clue != Clue::None) {
                return Err(RuleError::Cape(i));
            }
            if let Clue::Number(n) = clue {
                if visible != usize::from(n) {
                    return Err(RuleError::Sight(i));
                }
            }
        }
    }
    if let Some(start) = black.iter().position(|&b| !b) {
        let mut seen = vec![false; p.len()];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            for (dx, dy) in dirs {
                if let Some(j) = cell((i % w) as isize + dx, (i / w) as isize + dy) {
                    if !black[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if black.iter().zip(seen).any(|(&b, s)| !b && !s) {
            return Err(RuleError::Disconnected);
        }
    }
    Ok(())
}
