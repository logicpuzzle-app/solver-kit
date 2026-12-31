//! Four capes at the vertices of a square with side vector (2,3).
use super::{read::Rule, Clue, Geometry, Pattern, BLACK, OPEN, WHITE};

pub(crate) const INDEX: usize = 29;
const PARTIAL: usize = 30;
const CAPES: [(usize, usize); 4] = [(3, 0), (5, 3), (2, 5), (0, 2)];
// Top 3 points down or left. '?' is unconstrained, even on a chosen side.
// Only the central 4x4 needs to be free of other capes.
const SIDES: [[&[u8; 6]; 6]; 2] = [
    [
        b"?.#O##", b"#...#.", b"O##...", b"...##O", b".#...#", b"##O#.?",
    ],
    [
        b"#..O#?", b"##.#..", b"O..#.#", b"#.#..O", b"..#.##", b"?#O..#",
    ],
];

pub(crate) struct Choice {
    pub capes: [usize; 4],
    pub sides: [Pattern; 2],
}

impl Choice {
    pub fn excluded(&self, cells: &[u8]) -> [Option<usize>; 2] {
        self.sides.each_ref().map(|side| {
            side.iter()
                .find_map(|&(i, c)| (cells[i] != OPEN && cells[i] != c).then_some(i))
        })
    }
}

pub(crate) fn install(g: &mut Geometry<'_>) -> Vec<(usize, Pattern, Vec<usize>)> {
    let mut initial = vec![];
    let (w, h) = (g.p.w(), g.p.h());
    if w < 6 || h < 6 || g.circles.len() < 4 {
        return initial;
    }
    let clues = g.p.clues();
    for &top in &g.circles {
        let y = top / w;
        if y + 5 >= h {
            continue;
        }
        for flip in [false, true] {
            let Some(x) = (top % w).checked_sub(if flip { 2 } else { 3 }) else {
                continue;
            };
            if x + 5 >= w {
                continue;
            }
            let at = |u: usize, v: usize| (y + v) * w + x + if flip { 5 - u } else { u };
            let capes = CAPES.map(|(u, v)| at(u, v));
            if capes.iter().any(|&i| clues[i] == Clue::None) {
                continue;
            }
            let threes = capes.map(|i| clues[i] == Clue::Number(3));
            if threes.iter().filter(|&&b| b).count() < 3
                || (1..5).any(|v| (1..5).any(|u| clues[at(u, v)] != Clue::None))
            {
                continue;
            }
            let outside = |d: usize| g.neighbours[capes[d]][if flip { (4 - d) % 4 } else { d }];
            // The fourth cape's length isn't used in this deduction.
            if let Some(d) = threes.iter().position(|&b| !b) {
                if let Some(i) = outside(d) {
                    initial.push((PARTIAL, vec![(i, BLACK)], capes.to_vec()));
                }
                continue;
            }
            let mut shared: Pattern = (0..4).filter_map(outside).map(|i| (i, BLACK)).collect();
            let mut choice = Choice {
                capes,
                sides: Default::default(),
            };
            for v in 0..6 {
                for u in 0..6 {
                    let i = at(u, v);
                    let colours = SIDES.map(|s| match s[v][u] {
                        b'.' => WHITE,
                        b'#' => BLACK,
                        _ => OPEN,
                    });
                    if colours[0] == colours[1] {
                        if colours[0] != OPEN {
                            shared.push((i, colours[0]));
                        }
                    } else {
                        g.read_rules[i].push(Rule::ThreeSquare(g.three_squares.len()));
                        for (side, c) in choice.sides.iter_mut().zip(colours) {
                            if c != OPEN {
                                side.push((i, c));
                            }
                        }
                    }
                }
            }
            initial.push((INDEX, shared, capes.to_vec()));
            g.three_squares.push(choice);
        }
    }
    initial
}

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut super::Context<'_>) -> super::Scan {
    for choice in &g.three_squares {
        let (side, i) = match choice.excluded(ctx.cells) {
            [None, None] => continue,
            [Some(_), Some(_)] => return Err(()),
            [Some(i), None] => (1, i),
            [None, Some(i)] => (0, i),
        };
        let mut focus = choice.capes.to_vec();
        focus.push(i);
        if ctx.emit(&choice.sides[side], &focus)? {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        puzzlink,
        techniques::{read::Reader, Context},
        Puzzle,
    };

    #[test]
    fn three_and_one_in_all_orientations() {
        for flip in [false, true] {
            let at = |u: usize, v: usize| (v + 2) * 11 + 2 + if flip { 5 - u } else { u };
            let capes = CAPES.map(|(u, v)| at(u, v));
            for d in 0..4 {
                let mut clues = vec![Clue::None; 110];
                for i in capes {
                    clues[i] = Clue::Number(3);
                }
                clues[capes[d]] = Clue::Unknown;
                let p = Puzzle::new(11, 10, clues).unwrap();
                let mut g = Geometry::new(&p);
                let outward = [capes[0] - 11, at(5, 3) + 1, capes[2] + 11, at(0, 2) - 1];
                let expected = match (flip, d) {
                    (true, 1) => capes[1] - 1,
                    (true, 3) => capes[3] + 1,
                    _ => outward[d],
                };
                assert_eq!(
                    install(&mut g),
                    [(PARTIAL, vec![(expected, BLACK)], capes.to_vec())]
                );
                assert!(g.three_squares.is_empty());
            }
        }
    }

    #[test]
    fn both_orientations_propagate_on_board_and_in_trials() {
        let p = puzzlink::parse("nurimisaki/9/9/zi3t3s3t3s").unwrap();
        let mut g = Geometry::new(&p);
        let initial = install(&mut g);
        assert_eq!(initial.len(), 1);
        let mut base = vec![OPEN; p.len()];
        for &i in &g.circles {
            base[i] = WHITE;
        }
        for &(i, c) in &initial[0].1 {
            base[i] = c;
        }
        assert_eq!(base.iter().filter(|&&c| c == BLACK).count(), 8);
        assert_eq!(base.iter().filter(|&&c| c == WHITE).count(), 12);
        let shape = &g.three_squares[0];
        assert_eq!(shape.excluded(&base), [None, None]);
        for (side, i) in [(0, 32), (1, 22)] {
            let reader = Reader::new(&g, &base);
            let mut cells = base.clone();
            cells[i] = WHITE;
            let mut forced = Vec::new();
            assert!(reader
                .scan(&cells, &g.read_rules[i], &mut forced, true)
                .is_ok());
            let mut ctx = Context::new(&mut cells, INDEX);
            apply(&g, &mut ctx).unwrap();
            assert_eq!(ctx.step.unwrap().technique, "three_square");
            for &(j, c) in &shape.sides[side] {
                assert_eq!(cells[j], c);
                assert!(i == j || forced.iter().any(|f| f.mark == (j, c)));
            }
            assert!(shape.sides[1 - side].iter().any(|&(j, _)| cells[j] == OPEN));
        }
    }

    #[test]
    fn grade_full_and_partial_separately() {
        use crate::{patterns, technique_stars, Limits, TechniqueDifficulty};
        for (fourth, id, stars) in [
            (Clue::Number(3), "three_square", 5),
            (Clue::Unknown, "three_partial", 4),
        ] {
            let mut cs = vec![Clue::None; 121];
            for (u, v) in CAPES {
                cs[2 + u + 11 * (2 + v)] = Clue::Number(3);
            }
            cs[27] = fourth;
            let p = Puzzle::new(11, 11, cs.clone()).unwrap();
            let result = patterns::solve(
                &p,
                &Limits {
                    max_tier: 2,
                    ..Default::default()
                },
            );
            let report = TechniqueDifficulty::from_trace(&result, technique_stars);
            assert_eq!(report.stars[id], stars);
            assert_eq!(report.peak, Some(stars));
            cs[4 + 11 * 4] = Clue::Unknown;
            let p = Puzzle::new(11, 11, cs).unwrap();
            assert!(install(&mut Geometry::new(&p)).is_empty());
        }
    }
}
