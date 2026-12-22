//! 部屋・窓の置き方を一度だけ置き、分断禁の共通部分を取る。
use std::collections::VecDeque;

use crate::techniques::cut_white::white_cuts;
use crate::techniques::room_patterns::Listing;
use crate::work;

use super::{
    colours_json, rooms::LOCAL_REACH, AnswerModel, Board, CellState, Colours, Move, Probe, Seed, HC,
};

const PLACEMENT_LIMIT: usize = 8;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    rejected: usize,
    cases: Vec<Case>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Case {
    placement: Colours,
    chains: Vec<Option<Vec<usize>>>,
}

impl Proof {
    pub(super) fn json(&self, board: &Board) -> String {
        let coords = |cell| {
            let (x, y) = board.position(cell);
            format!("[{x},{y}]")
        };
        let cases = self
            .cases
            .iter()
            .map(|case| {
                let chains = case
                    .chains
                    .iter()
                    .map(|chain| {
                        chain.as_ref().map_or_else(
                            || "null".into(),
                            |chain| {
                                format!(
                                    "[{}]",
                                    chain
                                        .iter()
                                        .copied()
                                        .map(coords)
                                        .collect::<Vec<_>>()
                                        .join(",")
                                )
                            },
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"placement\":[{}],\"chains\":[{chains}]}}",
                    colours_json(board, &case.placement)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            ",\"hc\":{{\"rejected\":{},\"cases\":[{cases}]}}",
            self.rejected,
        )
    }
}

struct Candidate {
    seed: Seed,
    amount: usize,
    survivors: Vec<Colours>,
    cells: Colours,
}

impl Candidate {
    fn test(
        board: &Board,
        answer: &AnswerModel,
        seed: Seed,
        placements: impl ExactSizeIterator<Item = Colours>,
    ) -> Result<Option<Self>, ()> {
        let amount = placements.len();
        let mut survivors = Vec::new();
        let mut common: Option<Vec<usize>> = None;
        for placement in placements {
            if !work::spend((8 * board.cell_count()) as u64) {
                return Ok(None);
            }
            let Some(trial) = place(board, answer, &placement) else {
                continue;
            };
            let Ok(cuts) = white_cuts(board, &trial) else {
                continue;
            };

            let cuts = |cell: usize| {
                cuts.get(cell).copied().unwrap_or(false)
                    && answer.is_unknown(cell)
                    && !placement.iter().any(|&(placed, _)| placed == cell)
            };
            match &mut common {
                Some(common) => common.retain(|&cell| cuts(cell)),
                None => common = Some((0..board.cell_count()).filter(|&cell| cuts(cell)).collect()),
            }
            if common.as_ref().unwrap().is_empty() {
                return Ok(None);
            }
            survivors.push(placement);
        }
        let cells = common
            .ok_or(())?
            .into_iter()
            .map(|cell| (cell, CellState::White))
            .collect();
        Ok(Some(Self {
            seed,
            amount,
            survivors,
            cells,
        }))
    }

    fn order(&self, board: &Board) -> (usize, usize, usize) {
        (self.amount, self.seed.origin(board), self.cells[0].0)
    }

    fn into_move(self, board: &Board, answer: &AnswerModel) -> Move {
        let mut step = Move::new(HC, self.amount, self.seed, self.cells);
        let cases = self
            .survivors
            .into_iter()
            .map(|placement| {
                let trial = place(board, answer, &placement).unwrap();
                let chains = step
                    .cells
                    .iter()
                    .map(|&(cell, _)| chain(board, &trial, cell))
                    .collect();
                Case { placement, chains }
            })
            .collect::<Vec<_>>();
        step.reserved_cut = Some(Proof {
            rejected: self.amount - cases.len(),
            cases,
        });
        step
    }
}

pub(super) fn next(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    let mut listing = Listing::new_local(board, answer)?;
    let mut best: Option<Candidate> = None;
    let mut offer = |candidate: Option<Candidate>| {
        if let Some(candidate) = candidate {
            if best
                .as_ref()
                .is_none_or(|old| candidate.order(board) < old.order(board))
            {
                best = Some(candidate);
            }
        }
    };
    for &(room, want) in clues {
        if !board
            .room(room)
            .cells
            .iter()
            .any(|&cell| answer.is_unknown(cell))
        {
            continue;
        }
        let Some(placements) =
            listing.local_patterns(room, want, PLACEMENT_LIMIT, LOCAL_REACH.per_room)?
        else {
            if work::cut() {
                return Ok(None);
            }
            continue;
        };
        offer(Candidate::test(
            board,
            answer,
            Seed::Room(room),
            placements.into_iter(),
        )?);
    }
    for (id, window) in board.windows().iter().enumerate() {
        if window.iter().any(|&cell| answer.is_black(cell)) {
            continue;
        }
        let open = window
            .iter()
            .copied()
            .filter(|&cell| answer.is_unknown(cell))
            .collect::<Vec<_>>();
        if !(2..=3).contains(&open.len()) {
            continue;
        }
        // At least one black. Cases can overlap when two nonadjacent cells are black.
        let placements = open.into_iter().map(|cell| vec![(cell, CellState::Black)]);
        offer(Candidate::test(
            board,
            answer,
            Seed::Window(id),
            placements,
        )?);
    }
    Ok(best.map(|candidate| candidate.into_move(board, answer)))
}

fn place(board: &Board, answer: &AnswerModel, placement: &Colours) -> Option<AnswerModel> {
    let mut trial = answer.clone();
    for &(cell, colour) in placement {
        trial.set(cell, colour).ok()?;
    }
    for &(cell, colour) in placement {
        if colour != CellState::Black {
            continue;
        }
        for &other in board.neighbours(cell) {
            if trial.is_black(other) {
                return None;
            }
        }
    }
    Some(trial)
}

/// A black loop, or an edge-to-edge chain, through the target. Verify that
/// the chain on its own still separates the two sides before recording it.
fn chain(board: &Board, trial: &AnswerModel, target: usize) -> Option<Vec<usize>> {
    let edge = board.cell_count();
    let on_edge = |cell| board.border_arcs(cell) != 0;
    let neighbours = |cell| {
        if cell == edge {
            return (0..edge)
                .filter(|&other| trial.is_black(other) && on_edge(other))
                .collect::<Vec<_>>();
        }
        let mut result = board
            .neighbours(cell)
            .iter()
            .chain(board.diagonals(cell))
            .copied()
            .filter(|&other| trial.is_black(other))
            .collect::<Vec<_>>();
        if on_edge(cell) {
            result.push(edge);
        }
        result
    };
    let arms = neighbours(target);
    for (at, &start) in arms.iter().enumerate() {
        let mut prev = vec![None; edge + 1];
        prev[start] = Some(start);
        let mut queue = VecDeque::from([start]);
        while let Some(cell) = queue.pop_front() {
            for other in neighbours(cell) {
                if other != target && prev[other].is_none() {
                    prev[other] = Some(cell);
                    queue.push_back(other);
                }
            }
        }
        for &end in &arms[at + 1..] {
            if prev[end].is_none() {
                continue;
            }
            let mut path = vec![end];
            while *path.last().unwrap() != start {
                path.push(prev[*path.last().unwrap()].unwrap());
            }
            path.push(target);
            let mut witness = AnswerModel::new(board);
            for cell in 0..edge {
                if trial.is_white(cell) && cell != target {
                    witness.set(cell, CellState::White).unwrap();
                }
            }
            for &cell in &path {
                if cell != edge {
                    witness.set(cell, CellState::Black).unwrap();
                }
            }
            if white_cuts(board, &witness).is_err() {
                if let Some(at) = path.iter().position(|&cell| cell == edge) {
                    path.rotate_left(at + 1);
                    path.pop();
                } else {
                    path.push(end);
                }
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Board, AnswerModel) {
        // A + B on the top edge is one room with clue 1.
        // Either A or B links P to the top. Turning c black links P to Q.
        // .A+B.
        // ..P.W
        // W..c.
        // ....Q
        let mut vertical = vec![false; 16];
        vertical[0] = true;
        vertical[3] = true;
        let mut horizontal = vec![false; 15];
        horizontal[1..4].fill(true);
        let board = Board::new(5, 4, vertical, horizontal, vec![None, Some(1)]).unwrap();
        let mut answer = AnswerModel::new(&board);
        for (x, y, colour) in [
            (2, 0, CellState::White),
            (2, 1, CellState::Black),
            (4, 3, CellState::Black),
            (4, 1, CellState::White),
            (0, 2, CellState::White),
        ] {
            answer.set(board.index(x, y), colour).unwrap();
        }
        (board, answer)
    }

    #[test]
    fn both_room_placements_make_the_same_cut() {
        let (board, answer) = fixture();
        let target = board.index(3, 2);
        assert!(!white_cuts(&board, &answer).unwrap()[target]);
        let step = next(&board, &answer, &[(1, 1)]).unwrap().unwrap();
        assert_eq!(step.stage(), "HC");
        assert_eq!(step.rated_technique(&board).0, 3);
        assert_eq!(step.seed, Seed::Room(1));
        assert_eq!(step.amount, 2);
        assert!(step.cells.contains(&(target, CellState::White)));
        let at = step
            .cells
            .iter()
            .position(|&(cell, _)| cell == target)
            .unwrap();
        let mut rated = super::super::run(&board).unwrap();
        rated.moves = vec![step.clone()];
        assert_eq!(rated.level_summary(&board).max_level, 3);
        assert_eq!(
            rated.rating_features(&board, &["n_HC", "n_read"]),
            vec![1.0, 0.0]
        );
        let proof = step.reserved_cut.unwrap();
        assert_eq!(proof.rejected, 0);
        assert_eq!(proof.cases.len(), 2);
        assert!(proof
            .cases
            .iter()
            .all(|case| case.chains[at].as_ref().unwrap().contains(&target)));
    }

    #[test]
    fn treats_k_as_an_inclusive_limit() {
        let board = Board::new(3, 1, vec![false; 2], vec![], vec![Some(1)]).unwrap();
        let answer = AnswerModel::new(&board);
        let mut listing = Listing::new_local(&board, &answer).unwrap();
        assert!(listing.local_patterns(0, 1, 2, 100).unwrap().is_none());
        assert_eq!(
            listing.local_patterns(0, 1, 3, 100).unwrap().unwrap().len(),
            3
        );
    }

    #[test]
    fn rejects_a_seed_when_every_placement_cuts_white() {
        let (board, mut answer) = fixture();
        answer.set(board.index(3, 2), CellState::Black).unwrap();
        let result = next(&board, &answer, &[(1, 1)]);
        assert_eq!(result, Err(()));
    }
}
