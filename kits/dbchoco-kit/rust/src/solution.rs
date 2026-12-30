use crate::Puzzle;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    Length,
    SingleColor,
    SmallNumberArea,
    TooManyTiles,
    DifferentShape,
    LargeNumberArea,
    Deadend,
}
pub fn check_solution(p: &Puzzle, walls: &[bool]) -> Result<(), RuleError> {
    if walls.len() != p.edge_count() {
        return Err(RuleError::Length);
    }
    let (block, blocks) = p.groups(|_, _, e| !walls[e]);
    let (_, tiles) = p.groups(|a, b, e| !walls[e] && p.gray()[a] == p.gray()[b]);
    let mut parts = vec![Vec::new(); blocks.len()];
    for tile in &tiles {
        parts[block[tile[0]]].push(tile)
    }
    if parts.iter().any(|v| v.len() < 2) {
        return Err(RuleError::SingleColor);
    }
    if tiles.iter().any(|v| {
        v.iter()
            .any(|&i| p.clues()[i].size().is_some_and(|n| n > v.len()))
    }) {
        return Err(RuleError::SmallNumberArea);
    }
    if parts.iter().any(|v| v.len() > 2) {
        return Err(RuleError::TooManyTiles);
    }
    for v in parts {
        if v[0].len() != v[1].len() || !congruent(p, v[0], v[1]) {
            return Err(RuleError::DifferentShape);
        }
    }
    if tiles.iter().any(|v| {
        v.iter()
            .any(|&i| p.clues()[i].size().is_some_and(|n| n < v.len()))
    }) {
        return Err(RuleError::LargeNumberArea);
    }
    if p.vertices
        .iter()
        .any(|v| v.iter().filter(|&&e| walls[e]).count() == 1)
    {
        return Err(RuleError::Deadend);
    }
    Ok(())
}

// Compare translations of the actual tile cell coordinates under all
// rotations and reflections; no candidate-generation code is involved.
fn congruent(p: &Puzzle, a: &[usize], b: &[usize]) -> bool {
    let coords = |cells: &[usize]| {
        cells
            .iter()
            .map(|&i| ((i % p.w()) as i32, (i / p.w()) as i32))
            .collect::<Vec<_>>()
    };
    let a = coords(a);
    let b = coords(b);
    let target: BTreeSet<_> = b.iter().copied().collect();
    for transpose in [false, true] {
        for sx in [-1, 1] {
            for sy in [-1, 1] {
                let transformed: Vec<_> = a
                    .iter()
                    .map(|&(x, y)| {
                        if transpose {
                            (sx * y, sy * x)
                        } else {
                            (sx * x, sy * y)
                        }
                    })
                    .collect();
                let origin = *transformed.iter().min().unwrap();
                let destination = *target.iter().next().unwrap();
                if transformed.iter().all(|&(x, y)| {
                    target.contains(&(x - origin.0 + destination.0, y - origin.1 + destination.1))
                }) {
                    return true;
                }
            }
        }
    }
    false
}
