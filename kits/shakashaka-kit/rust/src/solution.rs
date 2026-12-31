use crate::{Clue, Puzzle};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleError {
    Cells,
    Number,
    Rectangle,
    NoTriangle,
}
impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for RuleError {}
/// A white half exposes exactly the two sides opposite the black right angle.
fn open(state: u8, side: usize) -> bool {
    state == 0 || ((state as usize - 1 + 2) % 4 == side || (state as usize - 1 + 1) % 4 == side)
}
pub fn check_solution(p: &Puzzle, a: &[u8]) -> Result<(), RuleError> {
    check(p, a, true)
}
/// True when the board with no triangle at all meets every other rule. pzpr wants at least
/// one triangle, so that board is no answer here; a solver without that rule counts it as one.
pub fn blank_fits(p: &Puzzle) -> bool {
    check(p, &vec![0; p.len()], false).is_ok()
}
fn check(p: &Puzzle, a: &[u8], triangle: bool) -> Result<(), RuleError> {
    if a.len() != p.len()
        || a.iter()
            .zip(p.clues())
            .any(|(&v, &c)| v > 4 || (c != Clue::None && v != 0))
    {
        return Err(RuleError::Cells);
    }
    if triangle && !a.iter().any(|&v| v != 0) {
        return Err(RuleError::NoTriangle);
    }
    for (i, &c) in p.clues().iter().enumerate() {
        if let Clue::Number(n) = c {
            if p.neighbors(i)
                .iter()
                .flatten()
                .filter(|&&j| a[j] != 0)
                .count()
                != n as usize
            {
                return Err(RuleError::Number);
            }
        }
    }
    let mut component = vec![usize::MAX; p.len()];
    for i in 0..p.len() {
        if component[i] != usize::MAX || p.clues()[i] != Clue::None {
            continue;
        }
        let mut group = vec![i];
        component[i] = i;
        let mut k = 0;
        while k < group.len() {
            let j = group[k];
            k += 1;
            for (d, n) in p.neighbors(j).into_iter().enumerate() {
                if let Some(n) = n {
                    if p.clues()[n] == Clue::None
                        && open(a[j], d)
                        && open(a[n], (d + 2) % 4)
                        && component[n] == usize::MAX
                    {
                        component[n] = i;
                        group.push(n);
                    }
                }
            }
        }
        if group.iter().all(|&j| a[j] == 0) {
            let (mut x0, mut x1, mut y0, mut y1) = (p.w(), 0, p.h(), 0);
            for &j in &group {
                let (x, y) = (j % p.w(), j / p.w());
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            if (x1 - x0 + 1) * (y1 - y0 + 1) != group.len() {
                return Err(RuleError::Rectangle);
            }
        } else {
            for &j in &group {
                for (d, n) in p.neighbors(j).into_iter().enumerate() {
                    let connected = n.is_some_and(|n| component[n] == i);
                    if connected != open(a[j], d) {
                        return Err(RuleError::Rectangle);
                    }
                }
            }
        }
    }
    Ok(())
}
