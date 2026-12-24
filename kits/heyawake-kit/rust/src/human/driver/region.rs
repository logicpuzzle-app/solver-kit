//! Lower bounds from active windows and upper bounds from clues or adjacency.
mod required;
mod strips;

use crate::work;

use super::{AnswerModel, Board, Move, Probe};

pub(super) const NEEDED_STAGE: usize = super::HX + 2;
pub(super) const STRIP_STAGE: usize = super::HX + 3;
const NEEDED_WORK: u64 = 220_000;
const STRIP_WORK: u64 = 440_000;

const NEEDED_CELLS: usize = 10;

pub(super) fn needed(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    measure("HN1+2", NEEDED_WORK, || {
        required::next(board, answer, clues, NEEDED_CELLS, false)
    })
}

pub(super) fn simple(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    measure("HNs", NEEDED_WORK, || {
        required::next(board, answer, clues, NEEDED_CELLS, true)
    })
}

pub(super) fn strip(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    measure("HN3", STRIP_WORK, || strips::next(board, answer, clues))
}

fn measure(name: &'static str, limit: u64, run: impl FnOnce() -> Probe) -> Probe {
    let (step, _, cut) = crate::profile::measure(name, || work::measure(Some(limit), run));
    if cut {
        return Ok(None);
    }
    step
}

pub(super) fn coords(board: &Board, cells: &[usize]) -> String {
    let cells: Vec<_> = cells
        .iter()
        .map(|&cell| {
            let (x, y) = board.position(cell);
            format!("[{x},{y}]")
        })
        .collect();
    format!("[{}]", cells.join(","))
}

pub(super) fn windows_json(board: &Board, ids: &[usize]) -> String {
    ids.iter()
        .map(|&id| {
            format!(
                "{{\"id\":{id},\"cells\":{}}}",
                coords(board, &board.windows()[id])
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

impl Move {
    pub(super) fn region_json(&self, board: &Board) -> Option<String> {
        if let Some(proof) = &self.needed_proof {
            return Some(proof.json(board));
        }
        self.strip_proof.as_ref().map(|proof| proof.json(board))
    }
}

pub(super) use required::Proof as NeededProof;
pub(super) use strips::Proof as StripProof;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::CellState;

    #[test]
    fn counts_two_disjoint_windows_in_one_room_with_stray_borders() {
        let board = Board::new(
            7,
            2,
            vec![
                true, true, false, false, true, true, false, false, false, false, false, false,
            ],
            vec![false; 7],
            vec![Some(2)],
        )
        .unwrap();
        let answer = AnswerModel::new(&board);
        let step = required::next(&board, &answer, &board.clue_rooms(), 9, false)
            .unwrap()
            .unwrap();
        assert_eq!(step.stage(), "HN1+2");
        assert_eq!(
            step.cells
                .iter()
                .filter(|&&(c, s)| c >= 7 && s == CellState::White)
                .count(),
            7
        );
        assert!(step.cells.contains(&(3, CellState::White)));
        let (interrupted, _, cut) = work::measure(Some(1), || {
            required::next(&board, &answer, &board.clue_rooms(), 9, false)
        });
        assert!(cut && interrupted.unwrap().is_none());
    }

    #[test]
    fn two_windows_spend_the_last_black_in_one_room() {
        // C B A A
        // C B A A
        // D D D D
        let board = Board::new(
            4,
            3,
            vec![true, true, false, true, true, false, false, false, false],
            vec![false, false, false, false, true, true, true, true],
            vec![None, None, Some(1), None],
        )
        .unwrap();
        let mut answer = AnswerModel::new(&board);
        answer.set(0, CellState::White).unwrap();
        answer.set(4, CellState::White).unwrap();
        let step = simple(&board, &answer, &board.clue_rooms())
            .unwrap()
            .unwrap();
        assert_eq!(step.stage(), "HNs");
        assert_eq!(step.cells, [(3, CellState::White), (7, CellState::White)]);
    }

    #[test]
    fn transfers_unfilled_rows_to_neighbouring_rooms() {
        let board = Board::new(
            4,
            4,
            vec![true; 12],
            vec![false; 12],
            vec![None, Some(1), Some(1), None],
        )
        .unwrap();
        let mut answer = AnswerModel::new(&board);
        for x in 1..=2 {
            answer.set(board.index(x, 0), CellState::White).unwrap();
        }
        let step = strips::next(&board, &answer, &board.clue_rooms())
            .unwrap()
            .unwrap();
        assert_eq!(step.stage(), "HN3");
        assert!(step.cells.contains(&(board.index(0, 0), CellState::Black)));
        assert!(step.cells.contains(&(board.index(3, 0), CellState::Black)));
    }

    #[test]
    fn hn_has_a_rated_level_and_features() {
        let board = Board::new(3, 1, vec![false; 2], vec![], vec![Some(1)]).unwrap();
        let mut outcome = super::super::run(&board).unwrap();
        for (stage, level) in [(NEEDED_STAGE, 5), (STRIP_STAGE, 6)] {
            let step = Move::new(
                stage,
                1,
                super::super::Seed::Room(0),
                vec![(0, CellState::White)],
            );
            assert_eq!(
                step.rated_technique(&board),
                (level, 0, "領域の勘定".into(), "region_count")
            );
            outcome.moves.push(step);
        }
        assert_eq!(
            outcome.rating_features(&board, &["cells", "n_HN1", "n_HN3"]),
            vec![3.0, 1.0, 1.0]
        );
    }
}
