use crate::Puzzle;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    Length,
    Room(usize),
    Square(usize),
    SameShape(usize),
    Disconnected,
}
impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for RuleError {}
pub fn check_solution(p: &Puzzle, black: &[bool]) -> Result<(), RuleError> {
    if black.len() != p.len() {
        return Err(RuleError::Length);
    }
    fn reach(p: &Puzzle, black: &[bool], start: usize, room: Option<usize>) -> usize {
        let mut seen = vec![false; p.len()];
        seen[start] = true;
        let mut stack = vec![start];
        let mut n = 0;
        while let Some(i) = stack.pop() {
            n += 1;
            for &j in if room.is_some() {
                &p.room_adj[i]
            } else {
                &p.adj[i]
            } {
                if black[j] && !seen[j] && room.is_none_or(|r| p.room_ids[j] == r) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        n
    }
    let mut shapes = vec![];
    for (r, room) in p.rooms.iter().enumerate() {
        let a: Vec<_> = room.iter().copied().filter(|&i| black[i]).collect();
        if a.len() != 4 || reach(p, black, a[0], Some(r)) != 4 {
            return Err(RuleError::Room(r));
        }
        shapes.push(canonical(p, &a));
    }
    for s in &p.squares {
        if s.iter().all(|&i| black[i]) {
            return Err(RuleError::Square(s[0]));
        }
    }
    for i in 0..p.len() {
        if black[i] {
            for &j in &p.adj[i] {
                let a = p.room_ids[i];
                let b = p.room_ids[j];
                if black[j] && a != b && shapes[a] == shapes[b] {
                    return Err(RuleError::SameShape(i));
                }
            }
        }
    }
    if reach(p, black, black.iter().position(|&b| b).unwrap(), None) != 4 * p.rooms.len() {
        return Err(RuleError::Disconnected);
    }
    Ok(())
}

// Compare shapes by canonical coordinates across all eight symmetries.
fn canonical(p: &Puzzle, a: &[usize]) -> Vec<(isize, isize)> {
    let mut variants = vec![];
    for flip in [false, true] {
        for sx in [-1, 1] {
            for sy in [-1, 1] {
                let mut coords: Vec<_> = a
                    .iter()
                    .map(|&i| {
                        let (x, y) = ((i % p.w()) as isize, (i / p.w()) as isize);
                        let (x, y) = if flip { (y, x) } else { (x, y) };
                        (sx * x, sy * y)
                    })
                    .collect();
                let minx = coords.iter().map(|a| a.0).min().unwrap();
                let miny = coords.iter().map(|a| a.1).min().unwrap();
                for (x, y) in &mut coords {
                    *x -= minx;
                    *y -= miny;
                }
                coords.sort_unstable();
                variants.push(coords);
            }
        }
    }
    variants.into_iter().min().unwrap()
}
