//! Fixed corner patterns.
//! With D1, E3, C4, A5 as capes and A1, B1, A2, B2, C2 plain,
//! a white C3 and black D2 would seal the corner from the D4:E5 square.
use super::{Clue, Geometry, Pattern, BLACK, WHITE};

const INDEX: usize = 31;
const INSET: usize = 32;
const PAIR: usize = 33;
const WALL: usize = 34;
const NEAR: usize = 35;
const DIAGONAL: usize = 36;

pub(crate) fn deductions<'a>(
    g: &'a Geometry<'_>,
) -> impl Iterator<Item = (usize, Pattern, Vec<usize>)> + 'a {
    let (w, h) = (g.p.w(), g.p.h());
    let directions = if w >= 2 && h >= 2 && !g.circles.is_empty() {
        8
    } else {
        0
    };
    (0..directions).flat_map(move |dir| {
        let (cols, rows) = if dir & 1 == 0 { (w, h) } else { (h, w) };
        let mut steps = Vec::new();
        // Zero-based offsets along the two walls, reflected from the corner.
        let at = |x: usize, y: usize| {
            let (x, y) = if dir & 1 == 0 { (x, y) } else { (y, x) };
            let x = if dir & 2 == 0 { x } else { w - 1 - x };
            let y = if dir & 4 == 0 { y } else { h - 1 - y };
            x + w * y
        };
        let cape = |i: usize| g.p.clues()[i] != Clue::None;
        if cols >= 5 && rows >= 5 && g.circles.len() >= 4 {
            let required = [at(3, 0), at(4, 2), at(2, 3), at(0, 4)];
            let plain = [at(0, 0), at(1, 0), at(0, 1), at(1, 1), at(2, 1)];
            if required.into_iter().all(cape) && !plain.into_iter().any(cape) {
                steps.push((
                    INDEX,
                    vec![
                        (at(0, 0), BLACK),
                        (at(1, 0), BLACK),
                        (at(4, 0), BLACK),
                        (at(1, 1), WHITE),
                        (at(2, 1), WHITE),
                    ],
                    required.into_iter().chain(plain).collect(),
                ));
            }
        }
        if cols >= 4 && cape(at(2, 0)) {
            let plain = [at(0, 0), at(0, 1), at(1, 1)];
            if !plain.into_iter().any(cape) {
                steps.push((
                    WALL,
                    vec![(at(3, 0), BLACK)],
                    [at(2, 0)].into_iter().chain(plain).collect(),
                ));
            }
        }
        // The dotted cells in the wiki must be ordinary. A wall already
        // closes an outward exit, so emit only the on-board targets.
        let mut block_outward = |id, x, y, required: &[usize], plain: &[usize]| {
            if plain.iter().copied().any(cape) {
                return;
            }
            let mut marks = Vec::new();
            if x + 1 < cols {
                marks.push((at(x + 1, y), BLACK));
            }
            if y + 1 < rows {
                marks.push((at(x, y + 1), BLACK));
            }
            if !marks.is_empty() {
                steps.push((id, marks, required.iter().chain(plain).copied().collect()));
            }
        };
        if rows >= 3 && cape(at(1, 2)) {
            block_outward(NEAR, 1, 2, &[at(1, 2)], &[at(0, 0), at(1, 0), at(0, 1)]);
        }
        // Closing B3 and A4 forces A3 black, sealing a plain 2x2 pocket.
        if rows >= 4 && cape(at(1, 3)) {
            block_outward(
                INSET,
                1,
                3,
                &[at(1, 3)],
                &[at(0, 0), at(1, 0), at(0, 1), at(1, 1), at(0, 2)],
            );
        }
        // Reflection in the diagonal gives the same pair of marks.
        if dir & 1 == 0 && cols >= 3 && rows >= 3 && cape(at(0, 0)) && cape(at(2, 2)) {
            block_outward(
                DIAGONAL,
                2,
                2,
                &[at(0, 0), at(2, 2)],
                &[at(2, 0), at(1, 1), at(0, 2)],
            );
        }
        // B1 white seals the corner between B2 and D1. C2:D3 (or E1:F2
        // on a narrow board) guarantees a white cell outside this component.
        if cols >= 4 && (rows >= 3 || cols >= 6) && cape(at(3, 0)) && cape(at(1, 1)) {
            // D1+B2+A4 is symmetric. Emit both marks in just one orientation.
            if dir & 1 != 0 && rows >= 4 && cape(at(0, 3)) {
                return steps;
            }
            let mut sources = vec![at(3, 0), at(1, 1)];
            let mut marks = vec![(at(1, 0), BLACK)];
            // With B1 black, an exit at A2 closes B3 as well. The path
            // cannot escape through A1 or past a cape at A3 or A4.
            if let Some(y) = (2..rows.min(4)).find(|&y| cape(at(0, y))) {
                sources.push(at(0, y));
                marks.push((at(0, 1), BLACK));
            }
            steps.push((PAIR, marks, sources));
        }
        steps
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Puzzle;

    fn check_shape(w: usize, h: usize, clues: &[usize], id: usize) -> Vec<Pattern> {
        let mut cs = vec![Clue::None; w * h];
        for &i in clues {
            cs[i] = Clue::Unknown;
        }
        cs[clues[0]] = Clue::Number(3);
        let p = Puzzle::new(w, h, cs).unwrap();
        let g = Geometry::new(&p);
        let found = deductions(&g).filter(|s| s.0 == id).map(|s| s.1).collect();
        found
    }

    #[test]
    fn wiki_exclusions_and_edges() {
        for (id, required, plain) in [
            (WALL, vec![2], [0, 9, 10]),
            (NEAR, vec![19], [0, 1, 9]),
            (DIAGONAL, vec![0, 20], [2, 10, 18]),
        ] {
            for extra in plain {
                let mut cs = required.clone();
                cs.push(extra);
                assert!(check_shape(9, 11, &cs, id).is_empty());
            }
        }
        for single in [0, 20] {
            assert!(check_shape(9, 11, &[single], DIAGONAL).is_empty());
        }
        assert!(check_shape(3, 3, &[0, 8], DIAGONAL).is_empty());
        assert_eq!(check_shape(3, 6, &[0, 8], DIAGONAL), [vec![(11, BLACK)]]);
        assert_eq!(check_shape(6, 3, &[0, 14], DIAGONAL), [vec![(15, BLACK)]]);
    }

    #[test]
    fn inset_and_pair_guards() {
        for extra in [0, 1, 9, 10, 18] {
            assert!(check_shape(9, 11, &[28, extra], INSET).is_empty());
        }
        for single in [3, 10] {
            assert!(check_shape(9, 11, &[single], PAIR).is_empty());
        }
        assert!(check_shape(5, 2, &[3, 6], PAIR).is_empty());
        assert_eq!(check_shape(6, 2, &[3, 7], PAIR), [vec![(1, BLACK)]]);
        assert_eq!(check_shape(4, 3, &[3, 5], PAIR), [vec![(1, BLACK)]]);
    }

    #[test]
    fn all_orientations_and_exclusions() {
        let (w, h) = (9, 11);
        for (origin, dx, dy) in [(0, 1, 9), (8, -1, 9), (90, 1, -9), (98, -1, -9)] {
            for (u, v) in [(dx, dy), (dy, dx)] {
                let at = |x: i32, y: i32| (origin + x * u + y * v) as usize;
                assert_eq!(
                    check_shape(w, h, &[at(1, 3)], INSET),
                    [vec![(at(2, 3), BLACK), (at(1, 4), BLACK)]]
                );
                assert_eq!(
                    check_shape(w, h, &[at(2, 0)], WALL),
                    [vec![(at(3, 0), BLACK)]]
                );
                assert_eq!(
                    check_shape(w, h, &[at(1, 2)], NEAR),
                    [vec![(at(2, 2), BLACK), (at(1, 3), BLACK)]]
                );
                let mut diagonal = check_shape(w, h, &[at(0, 0), at(2, 2)], DIAGONAL);
                assert_eq!(diagonal.len(), 1);
                let mut expected = vec![(at(3, 2), BLACK), (at(2, 3), BLACK)];
                diagonal[0].sort_unstable();
                expected.sort_unstable();
                assert_eq!(diagonal[0], expected);
                let pair = [at(3, 0), at(1, 1)];
                assert_eq!(check_shape(w, h, &pair, PAIR), [vec![(at(1, 0), BLACK)]]);
                for y in [2, 3] {
                    let mut result = check_shape(w, h, &[pair[0], pair[1], at(0, y)], PAIR);
                    assert_eq!(result.len(), 1);
                    let mut expected = vec![(at(1, 0), BLACK), (at(0, 1), BLACK)];
                    result[0].sort_unstable();
                    expected.sort_unstable();
                    assert_eq!(result[0], expected);
                }
                let required = [at(3, 0), at(4, 2), at(2, 3), at(0, 4)];
                let mut clues = vec![Clue::None; w * h];
                for i in required {
                    clues[i] = Clue::Unknown;
                }
                clues[required[0]] = Clue::Number(3);
                let check = |cs: Vec<Clue>| {
                    let p = Puzzle::new(w, h, cs).unwrap();
                    let g = Geometry::new(&p);
                    let result = deductions(&g).filter(|s| s.0 == INDEX).collect::<Vec<_>>();
                    result
                };
                let steps = check(clues.clone());
                assert_eq!(steps.len(), 1);
                assert_eq!(
                    steps[0].1,
                    [
                        (at(0, 0), BLACK),
                        (at(1, 0), BLACK),
                        (at(4, 0), BLACK),
                        (at(1, 1), WHITE),
                        (at(2, 1), WHITE)
                    ]
                );
                for i in required {
                    let mut missing = clues.clone();
                    missing[i] = Clue::None;
                    assert!(check(missing).is_empty());
                }
                for i in [at(0, 0), at(1, 0), at(0, 1), at(1, 1), at(2, 1)] {
                    let mut extra = clues.clone();
                    extra[i] = Clue::Unknown;
                    assert!(check(extra).is_empty());
                }
            }
        }
    }
}
