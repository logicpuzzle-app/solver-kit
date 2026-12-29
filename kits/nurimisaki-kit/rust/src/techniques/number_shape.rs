use super::{Clue, Geometry, Pattern, BLACK, WHITE};

const WALL: usize = 26;
const PAIR: usize = 27;
const TURN: usize = 28;

type Deduction = (usize, Pattern, Vec<usize>);

pub(crate) fn deductions<'a>(g: &'a Geometry<'_>) -> impl Iterator<Item = Deduction> + 'a {
    g.circles
        .iter()
        .flat_map(move |&i| {
            let mut out = Vec::new();
            if let Clue::Number(n @ 3..) = g.p.clues()[i] {
                for d in 0..4 {
                    inspect(g, i, n, d, &mut out);
                }
            }
            out
        })
        .fuse()
}

// Local axes: d points towards a possible wall, r runs along it.
fn inspect(g: &Geometry<'_>, i: usize, n: u16, d: usize, out: &mut Vec<Deduction>) {
    let next = |j: usize, dir: usize| g.neighbours[j][dir % 4];
    let plain = |j: usize| g.p.clues()[j] == Clue::None;
    let a = next(i, d);
    let b = a.and_then(|j| next(j, d));
    let mut marks = Vec::new();
    if let Some(front) = b {
        // Visit each diagonal once, starting from its upper corner.
        if d == 2 {
            for r in [1, 3] {
                if let Some(j) = next(front, r).and_then(|j| next(j, r)) {
                    if matches!(g.p.clues()[j], Clue::Number(3..))
                        && plain(next(a.unwrap(), r).unwrap())
                    {
                        let side = next(next(i, r).unwrap(), r).unwrap();
                        out.push((PAIR, vec![(front, WHITE), (side, WHITE)], vec![i, j]));
                    }
                }
            }
        }
        if next(front, d).is_some() || !plain(front) {
            return;
        }
        // A black facing cell would trap a black or white square
        // on whichever side of the clue is black.
        for r in [d + 1, d + 3] {
            let (Some(edge), Some(inner)) = (next(front, r), next(a.unwrap(), r)) else {
                return;
            };
            if !plain(edge) || !plain(inner) {
                return;
            }
            if n >= 4 {
                marks.push((edge, WHITE));
            }
        }
        marks.push((front, WHITE));
        if n >= 4 {
            marks.push((a.unwrap(), BLACK));
        }
    } else if let Some(front) = a {
        marks.push((front, BLACK));
        for r in [d + 1, d + 3] {
            let Some(edge) = next(front, r).filter(|&j| plain(j)) else {
                continue;
            };
            marks.push((edge, BLACK));
            if next(edge, r).is_some_and(plain) {
                marks.push((next(next(i, r).unwrap(), r).unwrap(), WHITE));
            }
        }
    } else if n == 3 {
        // Along the wall, the last white must turn. If the exit is
        // elsewhere, black at that turn forces a white square inward.
        for r in [d + 1, d + 3] {
            let Some(side) = next(i, r) else { continue };
            let Some(end) = next(side, r).filter(|&j| plain(j)) else {
                continue;
            };
            let Some(inner) = next(side, d + 2).filter(|&j| plain(j)) else {
                continue;
            };
            marks.push((next(end, d + 2).unwrap(), WHITE));
            if next(i, r + 2).is_none() {
                // At a corner the perpendicular exit also turns.
                if next(i, d + 2)
                    .and_then(|j| next(j, d + 2))
                    .is_some_and(plain)
                {
                    marks.push((inner, BLACK));
                    marks.push((next(inner, d + 2).unwrap(), WHITE));
                }
            }
        }
    }
    if !marks.is_empty() {
        out.push((if a.is_none() { TURN } else { WALL }, marks, vec![i]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check_solution, Puzzle};

    #[test]
    fn thresholds_and_other_capes() {
        let marks = |i, n, extra: &[(usize, Clue)], rule| {
            let mut clues = vec![Clue::None; 81];
            clues[i] = Clue::Number(n);
            for &(j, c) in extra {
                clues[j] = c;
            }
            let p = Puzzle::new(9, 9, clues).unwrap();
            let g = Geometry::new(&p);
            let mut v: Pattern = deductions(&g)
                .filter(|(k, _, f)| *k == rule && f.contains(&i))
                .flat_map(|(_, m, _)| m)
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        for n in [3, 4, 7] {
            assert_eq!(
                marks(13, n, &[], WALL),
                [(3, BLACK), (4, BLACK), (5, BLACK), (11, WHITE), (15, WHITE)]
            );
            assert_eq!(
                marks(30, n, &[(50, Clue::Number(5))], PAIR),
                [(32, WHITE), (48, WHITE)]
            );
            assert!(marks(30, n, &[(40, Clue::Unknown), (50, Clue::Number(5))], PAIR).is_empty());
        }
        assert_eq!(marks(22, 3, &[], WALL), [(4, WHITE)]);
        assert_eq!(
            marks(22, 7, &[], WALL),
            [(3, WHITE), (4, WHITE), (5, WHITE), (13, BLACK)]
        );
        assert_eq!(marks(4, 3, &[], TURN), [(11, WHITE), (15, WHITE)]);
        assert!(marks(4, 4, &[], TURN).is_empty());
        assert_eq!(
            marks(0, 3, &[], TURN),
            [(10, BLACK), (11, WHITE), (19, WHITE)]
        );
        assert_eq!(marks(4, 3, &[(2, Clue::Unknown)], TURN), [(15, WHITE)]);
    }

    #[test]
    fn every_valid_four_by_four_colouring() {
        // Reconstruct all capes from a colouring. Hiding any number can
        // only disable these rules, since the cape itself remains present.
        let blank = Puzzle::new(4, 4, vec![Clue::None; 16]).unwrap();
        let grid = Geometry::new(&blank);
        let mut seen = [0; 3];
        for mask in 0..65536 {
            let black: Vec<_> = (0..16).map(|i| mask >> i & 1 != 0).collect();
            let mut clues = vec![Clue::None; 16];
            for i in 0..16 {
                if black[i] {
                    continue;
                }
                let mut exits =
                    (0..4).filter(|&d| grid.neighbours[i][d].is_some_and(|j| !black[j]));
                if let (Some(d), None) = (exits.next(), exits.next()) {
                    let mut j = i;
                    let mut n = 1;
                    while let Some(k) = grid.neighbours[j][d].filter(|&k| !black[k]) {
                        j = k;
                        n += 1;
                    }
                    clues[i] = Clue::Number(n);
                }
            }
            let p = Puzzle::new(4, 4, clues).unwrap();
            if check_solution(&p, &black).is_err() {
                continue;
            }
            let g = Geometry::new(&p);
            for (rule, marks, focus) in deductions(&g) {
                seen[rule - WALL] += 1;
                for (i, c) in marks {
                    assert_eq!(black[i], c == BLACK, "{mask:x} {rule} {focus:?} {i}");
                }
            }
        }
        assert!(seen.iter().all(|&c| c > 0), "{seen:?}");
    }
}
