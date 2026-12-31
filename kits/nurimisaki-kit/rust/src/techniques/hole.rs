use super::*;

// First opt-in entry. The original 22 indices are unchanged.
pub(super) const INDEX: usize = 22;

pub(crate) struct Hole {
    pub other: usize,
    pub square: [usize; 4],
    blockers: [Option<usize>; 4],
}

pub(crate) fn build(g: &Geometry<'_>) -> Vec<Vec<Hole>> {
    let mut at: Vec<Vec<Hole>> = (0..g.p.len()).map(|_| Vec::new()).collect();
    for &square in &g.squares {
        let [a, b, c, d] = square;
        for (i, j) in [(a, b), (c, d), (a, c), (b, d)] {
            if g.p.clues()[i] != Clue::None || g.p.clues()[j] != Clue::None {
                continue;
            }
            // Each endpoint has two neighbours in the square. Of its other
            // two sides only on-board cells require black marks.
            let mut blockers = [None; 4];
            for (slot, k) in blockers.iter_mut().zip(
                [i, j]
                    .into_iter()
                    .flat_map(|x| g.neighbours[x].into_iter().flatten())
                    .filter(|k| !square.contains(k)),
            ) {
                *slot = Some(k);
            }
            // A blocker change wakes the dead-end rule at its own endpoint.
            // Either endpoint must therefore be able to fill the whole pair.
            for (x, other) in [(i, j), (j, i)] {
                at[x].push(Hole {
                    other,
                    square,
                    blockers,
                });
            }
        }
    }
    at
}

impl Hole {
    pub(super) fn sides(&self) -> impl Iterator<Item = usize> + '_ {
        self.blockers.iter().copied().flatten()
    }

    pub(super) fn closed(&self, cells: &[u8]) -> bool {
        cells[self.other] == OPEN && self.sides().all(|k| cells[k] == BLACK)
    }
}

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    if g.holes.is_empty() {
        return Ok(());
    }
    // Without a circle or a known white elsewhere, a singleton can be legal.
    let witness = if g.circles.is_empty() {
        let Some(j) = ctx.cells.iter().position(|&c| c == WHITE) else {
            return Ok(());
        };
        Some(j)
    } else {
        None
    };
    for (i, holes) in g.holes.iter().enumerate() {
        if ctx.cells[i] != OPEN {
            continue;
        }
        for hole in holes {
            if i < hole.other && hole.closed(ctx.cells) {
                let mut focus = hole.square.to_vec();
                focus.extend(hole.sides());
                focus.extend(witness);
                ctx.emit(&[(i, BLACK), (hole.other, BLACK)], &focus)?;
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Puzzle;

    fn first(w: usize, h: usize, blocks: &[usize], circles: &[usize]) -> Option<Step> {
        let mut clues = vec![Clue::None; w * h];
        let mut cells = vec![OPEN; w * h];
        for &i in blocks {
            cells[i] = BLACK;
        }
        for &i in circles {
            clues[i] = Clue::Unknown;
            cells[i] = WHITE;
        }
        let p = Puzzle::new(w, h, clues).unwrap();
        let g = Geometry::with_patterns(&p, true);
        let mut ctx = Context::new(&mut cells, INDEX);
        apply(&g, &mut ctx).unwrap();
        ctx.step
    }

    #[test]
    fn wall_and_corner() {
        let s = first(6, 5, &[1, 4], &[28]).unwrap();
        assert_eq!((s.technique, s.tier), ("hole_two", 1));
        assert_eq!(s.black, [2, 3]);
        assert_eq!(s.focus, [1, 2, 3, 4, 8, 9]);
        assert!(s.assumed.is_empty());
        assert_eq!(first(5, 5, &[10], &[23]).unwrap().black, [0, 5]);
    }

    #[test]
    fn interior_in_both_axes() {
        assert_eq!(
            first(8, 8, &[19, 20, 26, 29], &[63]).unwrap().black,
            [27, 28]
        );
        assert_eq!(
            first(8, 8, &[19, 26, 34, 43], &[63]).unwrap().black,
            [27, 35]
        );
    }

    #[test]
    fn width_three_through_path_cape_and_singleton() {
        assert!(first(7, 5, &[1, 5], &[33]).is_none());
        assert!(first(8, 8, &[26, 29], &[63]).is_none());
        assert!(first(6, 5, &[1, 4], &[2]).is_none());
        assert!(first(2, 2, &[], &[]).is_none());
    }
}
