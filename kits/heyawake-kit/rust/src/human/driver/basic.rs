//! H1 の段ごとの候補。一つの種から直接出た色だけをまとめる。
use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::status::Status;
use crate::techniques::cases::BASIC;

use super::{Move, Probe, Seed};

pub(super) fn next(board: &Board, answer: &AnswerModel, stop: usize) -> Probe {
    let mut best = None;
    if stop > 0 {
        for (room, data) in board.rooms.iter().enumerate() {
            let Some(want) = data.clue.filter(|&want| want >= 0) else {
                continue;
            };
            let black = data
                .cells
                .iter()
                .filter(|&&cell| answer.is_black(cell))
                .count() as i32;
            let open = data
                .cells
                .iter()
                .filter(|&&cell| answer.is_unknown(cell))
                .count();
            if black > want || black + (open as i32) < want {
                return Err(());
            }
            if open == 0 {
                continue;
            }
            let state = if black == want {
                CellState::White
            } else if black + open as i32 == want {
                CellState::Black
            } else {
                continue;
            };
            let cells = data
                .cells
                .iter()
                .copied()
                .filter(|&cell| answer.is_unknown(cell))
                .map(|cell| (cell, state))
                .collect();
            Move::new(0, data.cells.len(), Seed::Room(room), cells).offer(board, &mut best);
        }
        if best.is_some() {
            return Ok(best);
        }
    }
    if stop > 1 {
        for cell in 0..board.cell_count() {
            if !answer.is_black(cell) {
                continue;
            }
            if board
                .neighbours(cell)
                .iter()
                .any(|&other| answer.is_black(other))
            {
                return Err(());
            }
            let whites: Vec<_> = board
                .neighbours(cell)
                .iter()
                .copied()
                .filter(|&other| answer.is_unknown(other))
                .map(|other| (other, CellState::White))
                .collect();
            Move::new(1, whites.len(), Seed::Cell(cell), whites).offer(board, &mut best);
        }
        if best.is_some() {
            return Ok(best);
        }
    }
    if stop > 2 {
        for (id, window) in board.windows().iter().enumerate() {
            if window.iter().any(|&cell| answer.is_black(cell)) {
                continue;
            }
            let mut open = window
                .iter()
                .copied()
                .filter(|&cell| answer.is_unknown(cell));
            match (open.next(), open.next()) {
                (None, _) => return Err(()),
                (Some(cell), None) => Move::new(
                    2,
                    window.len(),
                    Seed::Window(id),
                    vec![(cell, CellState::Black)],
                )
                .offer(board, &mut best),
                _ => {}
            }
        }
        if best.is_some() {
            return Ok(best);
        }
    }
    if stop > 3 {
        let mut trial = answer.clone();
        let mut recorder = Recorder::default();
        let mut methods = AnswerMethods::new(board, &mut trial, Some(&mut recorder));
        if BASIC[3](&mut methods) == Status::Broken {
            return Err(());
        }
        if let Some(entry) = recorder.entries.first() {
            return Ok(Some(Move::new(
                3,
                1,
                Seed::Cell(entry.index),
                vec![(entry.index, entry.state)],
            )));
        }
    }
    Ok(None)
}
