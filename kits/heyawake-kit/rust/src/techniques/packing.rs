//! 盤面全体の格子点の余りを、行と列に配る。
//!
//! 内点数を I、部屋の数字の合計を N、数字なしの部屋の黒数を F、各辺の黒数の
//! 合計を S (角は 2 回) とする。外周を 1 点とした黒と格子点の森から
//!   I - 3N = 3F - S + 使われない内点数 + 外周に届かない木の数。
//! 3F のうち kF を横、残りを縦に負担させ、上下の辺の割引は横、左右は縦で数える。
//! 各線の最小負担を別々に求めて足せば下界。1 マスの色を指定した下界も同時に出す。

use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::{Board, LineScan};
use crate::reasons::BOARD_PACKING;
use crate::status::Status;

mod penalty;
pub(crate) use penalty::{penalty_board, BoardLedger};

const INF: i64 = i64::MAX / 8;

pub(super) fn numbered(board: &Board, index: usize) -> bool {
    board
        .room(board.room_id(index))
        .clue
        .is_some_and(|n| n >= 0)
}

pub(super) fn allowance(board: &Board) -> i64 {
    let clues: i64 = board.clue_rooms().iter().map(|&(_, n)| i64::from(n)).sum();
    i64::from(board.cols - 1) * i64::from(board.rows - 1) - 3 * clues
}

fn available(board: &Board, model: &AnswerModel) -> i64 {
    let mut budget = allowance(board);
    // 四方が白なら、この格子点はもうどの黒にも使えない。
    for y in 1..board.rows {
        for x in 1..board.cols {
            if [x - 1, x].into_iter().all(|a| {
                [y - 1, y]
                    .into_iter()
                    .all(|b| model.is_white(board.index(a, b)))
            }) {
                budget -= 1;
            }
        }
    }
    budget
}

/// その局面で行と列の最小負担を引いた、格子点の余裕の上限。
pub(crate) fn slack(board: &Board, model: &AnswerModel) -> Option<i64> {
    let budget = available(board, model);
    let mut best = i64::MAX;
    for k in 0..=3 {
        let mut extra = vec![[0; 2]; board.cell_count()];
        let mut rest = budget;
        for (lines, share) in [(board.row_lines(), k), (board.col_lines(), 3 - k)] {
            for (i, line) in lines.iter().enumerate() {
                let edge = i == 0 || i + 1 == lines.len();
                rest -= line_cost(board, model, line, share, edge, &mut extra)?;
            }
        }
        best = best.min(rest);
    }
    Some(best)
}

// 直前が黒、白で境界をまだ越えていない、白で既に 1 本越えた、の 3 状態。
fn step(last: usize, black: bool, border: bool) -> Option<usize> {
    if black {
        return (last != 0).then_some(0);
    }
    if last == 0 {
        return Some(1);
    }
    let next = last + usize::from(border);
    (next <= 2).then_some(next)
}

/// 各マスを白・黒としたときの、線の最小負担の増分を加算する。
fn line_cost(
    board: &Board,
    model: &AnswerModel,
    line: &LineScan,
    share: i64,
    edge: bool,
    extra: &mut [[i64; 2]],
) -> Option<i64> {
    if !crate::work::spend((45 * line.cells.len() + 32) as u64) {
        return None;
    }
    let cost = |cell| if numbered(board, cell) { 0 } else { share } - i64::from(edge);
    let moves = |at: usize, cell: usize| {
        let border = at > 0 && line.boundaries[at - 1];
        (0..3).flat_map(move |last| {
            [false, true].into_iter().filter_map(move |black| {
                if (black && model.is_white(cell)) || (!black && model.is_black(cell)) {
                    return None;
                }
                Some((
                    last,
                    step(last, black, border)?,
                    black as usize,
                    if black { cost(cell) } else { 0 },
                ))
            })
        })
    };
    let mut forward = Vec::with_capacity(line.cells.len() + 1);
    forward.push([INF, 0, INF]);
    for (at, &cell) in line.cells.iter().enumerate() {
        let mut next = [INF; 3];
        for (from, to, _, value) in moves(at, cell) {
            if forward[at][from] != INF {
                next[to] = next[to].min(forward[at][from] + value);
            }
        }
        forward.push(next);
    }
    let best = *forward.last()?.iter().min()?;
    if best == INF {
        return None;
    }
    let mut after = [0; 3];
    for (at, &cell) in line.cells.iter().enumerate().rev() {
        let mut before = [INF; 3];
        let mut with = [INF; 2];
        for (from, to, black, value) in moves(at, cell) {
            if after[to] == INF {
                continue;
            }
            before[from] = before[from].min(value + after[to]);
            if forward[at][from] != INF {
                with[black] = with[black].min(forward[at][from] + value + after[to]);
            }
        }
        for colour in 0..2 {
            extra[cell][colour] += with[colour] - best;
        }
        after = before;
    }
    Some(best)
}

pub fn board_packing(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    if crate::tuning::packing() == 0 || board.cols < 2 || board.rows < 2 {
        return Status::Stopped;
    }
    let budget = available(board, answer.answer);
    let mut result = Status::Stopped;
    for k in 0..=3 {
        let mut extra = vec![[0; 2]; board.cell_count()];
        let mut rest = budget;
        for (lines, share) in [(board.row_lines(), k), (board.col_lines(), 3 - k)] {
            for (i, line) in lines.iter().enumerate() {
                let edge = i == 0 || i + 1 == lines.len();
                let Some(min) = line_cost(board, answer.answer, line, share, edge, &mut extra)
                else {
                    return Status::Broken;
                };
                rest -= min;
            }
        }
        if rest < 0 {
            return Status::Broken;
        }
        for (cell, [white, black]) in extra.into_iter().enumerate() {
            let state = match (white > rest, black > rest) {
                (true, true) => return Status::Broken,
                (true, false) => CellState::Black,
                (false, true) => CellState::White,
                (false, false) => continue,
            };
            result = merge_status(result, answer.set(cell, state, BOARD_PACKING));
            if result == Status::Broken {
                return result;
            }
        }
    }
    result
}
