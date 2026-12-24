//! Check the two checkerboard placements of a full 2 × n rectangle after H4.
use crate::techniques::cut_white::white_cuts;

use super::{branches, difference, rooms::Rooms, window_wall};
use super::{AnswerModel, Board, CellState, Colours, Move, Options, Probe, Seed, ShapeKey, H2T};

pub(super) fn is_two_row(key: &ShapeKey) -> bool {
    key.cells.is_none() && two_row(key.a, key.b, key.n)
}

fn two_row(width: i32, height: i32, need: i32) -> bool {
    need >= 2 && ((width == 2 && height == need) || (height == 2 && width == need))
}

fn checkerboards(board: &Board, open: &[usize], need: i32) -> Option<[Colours; 2]> {
    if need < 2 || open.len() != 2 * need as usize {
        return None;
    }
    let (mut left, mut top) = board.position(open[0]);
    let (mut right, mut bottom) = (left, top);
    for &cell in &open[1..] {
        let (x, y) = board.position(cell);
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
    }
    if !two_row(right - left + 1, bottom - top + 1, need) {
        return None;
    }

    // Each short column contains exactly one black, and consecutive columns alternate.
    Some([0, 1].map(|parity| {
        open.iter()
            .map(|&cell| {
                let (x, y) = board.position(cell);
                let state = if (x + y) % 2 == parity {
                    CellState::Black
                } else {
                    CellState::White
                };
                (cell, state)
            })
            .collect()
    }))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Rejection {
    rule: &'static str,
    round: usize,
    hw: bool,
}

impl Rejection {
    fn immediate(rule: &'static str) -> Self {
        Self {
            rule,
            round: 0,
            hw: false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    n: i32,
    rejected: Rejection,
}

impl Proof {
    pub(super) fn immediate_without_hw(&self) -> bool {
        self.rejected.round == 0 && !self.rejected.hw
    }

    pub(super) fn json(&self) -> String {
        let Rejection { rule, round, hw } = self.rejected;
        format!(
            ",\"h2t\":{{\"n\":{},\"rejected\":{{\"rule\":\"{rule}\",\"round\":{round},\"hw\":{hw}}}}}",
            self.n
        )
    }
}

fn place(
    board: &Board,
    before: &AnswerModel,
    clues: &[(usize, i32)],
    placement: &Colours,
) -> Result<AnswerModel, Rejection> {
    let mut trial = before.clone();
    for &(cell, state) in placement {
        trial
            .set(cell, state)
            .expect("a placement only assigns unknown cells");
    }
    for &(cell, state) in placement {
        if state != CellState::Black {
            continue;
        }
        for &near in board.neighbours(cell) {
            if trial.is_black(near) {
                return Err(Rejection::immediate("黒の隣"));
            }
            trial.set(near, CellState::White).unwrap();
        }
    }
    if white_cuts(board, &trial).is_err() {
        return Err(Rejection::immediate("分断禁"));
    }
    if board
        .windows()
        .iter()
        .any(|window| window.iter().all(|&cell| trial.is_white(cell)))
    {
        return Err(Rejection::immediate("3 連続禁"));
    }
    for &(room, want) in clues {
        let cells = &board.room(room).cells;
        let black = cells.iter().filter(|&&cell| trial.is_black(cell)).count() as i32;
        let available = cells.iter().filter(|&&cell| !trial.is_white(cell)).count() as i32;
        if black > want || available < want {
            return Err(Rejection::immediate("数字"));
        }
    }
    if window_wall::disconnects(board, &trial) {
        return Err(Rejection {
            rule: "分断禁",
            round: 0,
            hw: true,
        });
    }
    Ok(trial)
}

pub(super) fn next(
    board: &Board,
    answer: &AnswerModel,
    rooms: &mut Rooms,
    options: Options,
) -> Probe {
    // Branch checks use their own caches and do not debit the normal branch budget.
    let clues = rooms.clues.clone();
    let mut best = None;
    for &(room, want) in &clues {
        let (open, need) = remaining(board, answer, room, want);
        let Some(choices) = checkerboards(board, &open, need) else {
            continue;
        };
        let [first, second] = choices.each_ref().map(|choice| {
            let trial = place(board, answer, &clues, choice)?;
            if let Some((rule, hw)) = branches::one_basic_round(board, rooms, &trial, options) {
                return Err(Rejection { rule, round: 1, hw });
            }
            Ok(trial)
        });
        let (trial, rejected, assumption) = match (first, second) {
            (Ok(trial), Err(failed)) => (trial, failed, 1),
            (Err(failed), Ok(trial)) => (trial, failed, 0),
            _ => continue,
        };
        let mut step = Move::new(
            H2T,
            open.len(),
            Seed::Room(room),
            difference(answer, &trial),
        );
        step.assumption.clone_from(&choices[assumption]);
        step.two_patterns = Some(Proof { n: need, rejected });
        step.offer(board, &mut best);
    }
    Ok(best)
}

fn remaining(board: &Board, answer: &AnswerModel, room: usize, want: i32) -> (Vec<usize>, i32) {
    let mut need = want;
    let mut open = Vec::new();
    for &cell in &board.room(room).cells {
        match answer.state(cell) {
            CellState::Unknown => open.push(cell),
            CellState::Black => need -= 1,
            CellState::White => {}
        }
    }
    (open, need)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(width: i32, height: i32, left: i32, top: i32, long: i32, wall: bool) -> Board {
        let in_room = |x, y| (left..left + 2).contains(&x) && (top..top + long).contains(&y);
        let mut vertical = Vec::new();
        let mut horizontal = Vec::new();
        for y in 0..height {
            for x in 0..width - 1 {
                vertical.push(in_room(x, y) != in_room(x + 1, y));
            }
        }
        for y in 0..height - 1 {
            for x in 0..width {
                horizontal.push(
                    in_room(x, y) != in_room(x, y + 1) || (wall && x == 3 && matches!(y, 2 | 3)),
                );
            }
        }
        let clues = if in_room(0, 0) {
            vec![Some(long), None]
        } else {
            vec![None, Some(long)]
        };
        Board::new(width, height, vertical, horizontal, clues).unwrap()
    }

    fn evaluate(board: &Board, answer: &AnswerModel) -> Option<Move> {
        next(board, answer, &mut Rooms::new(board), Options::default()).unwrap()
    }

    #[test]
    fn two_in_two_at_a_corner_has_one_survivor() {
        let board = rectangle(4, 4, 0, 0, 2, false);
        let step = evaluate(&board, &AnswerModel::new(&board)).unwrap();
        assert_eq!(step.stage(), "H2T");
        assert!(step.cells.contains(&(board.index(0, 0), CellState::Black)));
        let proof = step.two_patterns.unwrap();
        assert_eq!(proof.n, 2);
        assert_eq!(proof.rejected, Rejection::immediate("分断禁"));
    }

    #[test]
    fn uses_only_the_remaining_rectangle() {
        let board = Board::new(
            4,
            4,
            (0..4).flat_map(|y| [false, y < 3, false]).collect(),
            (0..3)
                .flat_map(|y| [y == 2, y == 2, false, false])
                .collect(),
            vec![Some(2), None],
        )
        .unwrap();
        let mut answer = AnswerModel::new(&board);
        for x in 0..2 {
            answer.set(board.index(x, 2), CellState::White).unwrap();
        }
        let step = evaluate(&board, &answer).unwrap();
        assert_eq!(step.two_patterns.unwrap().n, 2);
        assert_eq!(step.assumption.len(), 4);
        assert!(step.cells.contains(&(board.index(0, 0), CellState::Black)));
    }

    #[test]
    fn three_in_two_on_the_left_edge_has_one_survivor() {
        let board = rectangle(5, 5, 0, 1, 3, false);
        let step = evaluate(&board, &AnswerModel::new(&board)).unwrap();
        assert!(step.cells.contains(&(board.index(0, 2), CellState::Black)));
        let proof = step.two_patterns.unwrap();
        assert_eq!(proof.n, 3);
        assert_eq!(proof.rejected, Rejection::immediate("分断禁"));
    }

    #[test]
    fn no_move_when_both_placements_survive_or_both_fail() {
        let board = rectangle(4, 4, 1, 1, 2, false);
        assert!(evaluate(&board, &AnswerModel::new(&board)).is_none());
        let board = Board::new(2, 2, vec![false; 2], vec![false; 2], vec![Some(2)]).unwrap();
        assert!(evaluate(&board, &AnswerModel::new(&board)).is_none());
    }

    #[test]
    fn a_virtual_wall_can_be_necessary() {
        let board = rectangle(6, 6, 0, 1, 2, true);
        let mut answer = AnswerModel::new(&board);
        for (x, y) in [(2, 3), (4, 3), (5, 4)] {
            let cell = board.index(x, y);
            answer.set(cell, CellState::Black).unwrap();
            for &near in board.neighbours(cell) {
                answer.set(near, CellState::White).unwrap();
            }
        }
        let step = evaluate(&board, &answer).unwrap();
        assert!(step.cells.contains(&(board.index(0, 1), CellState::White)));
        let proof = step.two_patterns.unwrap();
        assert_eq!(
            proof.rejected,
            Rejection {
                rule: "分断禁",
                round: 0,
                hw: true
            }
        );

        let without = rectangle(6, 6, 0, 1, 2, false);
        assert!(evaluate(&without, &answer).is_none());
    }
}
