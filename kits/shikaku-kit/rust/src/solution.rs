use crate::{Clue, Puzzle};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    Length,
    NoNumber,
    DoubleNumber,
    NotRectangle,
    Size,
    ExtraWall,
}

pub fn check_solution(p: &Puzzle, walls: &[bool]) -> Result<(), RuleError> {
    solution_owner(p, walls).map(|_| ())
}
pub fn solution_owner(p: &Puzzle, walls: &[bool]) -> Result<Vec<usize>, RuleError> {
    if walls.len() != p.edge_count() {
        return Err(RuleError::Length);
    }
    let mut neighbors = vec![Vec::new(); p.len()];
    for ((a, b), &wall) in p.edges().zip(walls) {
        if !wall {
            neighbors[a].push(b);
            neighbors[b].push(a);
        }
    }
    let mut group = vec![usize::MAX; p.len()];
    let mut clue_ids = vec![None; p.len()];
    for (id, &(i, c)) in p.numbers().iter().enumerate() {
        clue_ids[i] = Some((id, c));
    }
    let mut owners = vec![0; p.len()];
    for start in 0..p.len() {
        if group[start] != usize::MAX {
            continue;
        }
        let mut queue = vec![start];
        group[start] = start;
        let (mut l, mut r, mut t, mut b) = (p.w(), 0, p.h(), 0);
        let mut clue = None;
        let mut j = 0;
        while j < queue.len() {
            let i = queue[j];
            j += 1;
            let (x, y) = (i % p.w(), i / p.w());
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
            if let Some(c) = clue_ids[i] {
                if clue.replace(c).is_some() {
                    return Err(RuleError::DoubleNumber);
                }
            }
            for &v in &neighbors[i] {
                if group[v] == usize::MAX {
                    group[v] = start;
                    queue.push(v);
                }
            }
        }
        let (id, c) = clue.ok_or(RuleError::NoNumber)?;
        if queue.len() != (r - l + 1) * (b - t + 1) {
            return Err(RuleError::NotRectangle);
        }
        if let Clue::Number(n) = c {
            if n as usize != queue.len() {
                return Err(RuleError::Size);
            }
        }
        for i in queue {
            owners[i] = id;
        }
    }
    if p.edges()
        .zip(walls)
        .any(|((a, b), &wall)| wall && group[a] == group[b])
    {
        return Err(RuleError::ExtraWall);
    }
    Ok(owners)
}
