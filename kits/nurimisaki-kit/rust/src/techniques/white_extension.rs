use super::*;

pub(super) const INDEX: usize = 23;

// Only diagonally opposite cells have two common neighbours. A single
// shared exit is already handled by not_cape followed by cape_exit.
pub(crate) struct Corner {
    pub diagonal: usize,
    pub outside: [Option<usize>; 2],
    other: [Option<usize>; 2],
    square: [usize; 4],
    cape: bool,
}

pub(crate) fn build(g: &Geometry<'_>) -> Vec<Vec<Corner>> {
    let mut at: Vec<Vec<Corner>> = (0..g.p.len()).map(|_| Vec::new()).collect();
    for &square in &g.squares {
        let outside = |i: usize| {
            let mut it = g.neighbours[i]
                .into_iter()
                .flatten()
                .filter(|k| !square.contains(k));
            [it.next(), it.next()]
        };
        for (&i, &diagonal) in square.iter().zip(square.iter().rev()) {
            if g.p.clues()[i] == Clue::None {
                at[i].push(Corner {
                    diagonal,
                    outside: outside(i),
                    other: outside(diagonal),
                    square,
                    cape: g.p.clues()[diagonal] != Clue::None,
                });
            }
        }
    }
    at
}

impl Corner {
    // The diagonal itself witnesses that a white centre cannot be a singleton.
    // No assumption is needed about which of the two shared cells is white.
    pub(super) fn deduction(&self, cells: &[u8], i: usize) -> Option<(usize, [Option<usize>; 2])> {
        if cells[self.diagonal] != WHITE {
            return None;
        }
        let blocked = |k: Option<usize>| k.is_none_or(|j| cells[j] == BLACK);
        if cells[i] == OPEN && self.outside.into_iter().all(blocked) {
            return Some((INDEX + usize::from(self.cape), [Some(i), None]));
        }
        if cells[i] == WHITE && self.cape && self.outside.into_iter().any(blocked) {
            let marks = self.other.map(|k| k.filter(|&j| cells[j] == OPEN));
            if marks != [None, None] {
                return Some((INDEX + 2, marks));
            }
        }
        None
    }

    pub(super) fn reasons(&self, cells: &[u8], i: usize) -> Vec<usize> {
        let mut why = vec![self.diagonal];
        if cells[i] == WHITE {
            why.push(i);
        }
        why.extend(
            self.outside
                .into_iter()
                .flatten()
                .filter(|&k| cells[k] == BLACK),
        );
        why
    }
}

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    for (i, corners) in g.extensions.iter().enumerate() {
        if ctx.cells[i] == BLACK {
            continue;
        }
        for corner in corners {
            if let Some((index, marks)) = corner.deduction(ctx.cells, i) {
                ctx.index = index;
                let mut focus = corner.reasons(ctx.cells, i);
                focus.extend(corner.square);
                let marks: Vec<_> = marks.into_iter().flatten().map(|j| (j, BLACK)).collect();
                ctx.emit(&marks, &focus)?;
                return Ok(());
            }
        }
    }
    Ok(())
}

#[test]
fn diagonal_white_and_cape_contacts() {
    use crate::Puzzle;
    for clue in [Clue::None, Clue::Unknown] {
        let mut clues = vec![Clue::None; 25];
        clues[18] = clue;
        let p = Puzzle::new(5, 5, clues).unwrap();
        let g = Geometry::with_patterns(&p, true);
        let corner = g.extensions[12].iter().find(|c| c.diagonal == 18).unwrap();
        let mut cells = [OPEN; 25];
        cells[18] = WHITE;
        cells[7] = BLACK;
        assert_eq!(corner.deduction(&cells, 12), None);
        cells[11] = BLACK;
        let index = if clue == Clue::None { INDEX } else { INDEX + 1 };
        assert_eq!(
            corner.deduction(&cells, 12),
            Some((index, [Some(12), None]))
        );
        cells[12] = WHITE;
        cells[11] = OPEN;
        let expected = if clue == Clue::None {
            None
        } else {
            Some((INDEX + 2, [Some(19), Some(23)]))
        };
        assert_eq!(corner.deduction(&cells, 12), expected);
    }
}
