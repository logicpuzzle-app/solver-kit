//! 説明用に、盤面勘定の行・列の負担を記録する。
use super::{line_cost, numbered, AnswerModel, Board};

pub(crate) struct BoardLedger {
    pub points: i64,
    pub black: i64,
    pub voids: Vec<(i32, i32)>,
    pub shares: Vec<Share>,
}

pub(crate) struct Share {
    pub horizontal: i64,
    // 上下の辺を横、左右の辺を縦でそれぞれ 1 回数える。
    pub rows: Vec<i64>,
    pub cols: Vec<i64>,
    pub rest: i64,
    pub row_extra: Vec<[i64; 2]>,
    pub col_extra: Vec<[i64; 2]>,
}

pub(crate) fn penalty_board(board: &Board, model: &AnswerModel) -> Option<BoardLedger> {
    let points = i64::from(board.cols - 1) * i64::from(board.rows - 1);
    let black = board
        .clue_rooms()
        .into_iter()
        .map(|(_, n)| i64::from(n))
        .sum::<i64>();
    let mut voids = Vec::new();
    for y in 1..board.rows {
        for x in 1..board.cols {
            if [(x - 1, y - 1), (x - 1, y), (x, y - 1), (x, y)]
                .iter()
                .all(|&(a, b)| model.is_white(board.index(a, b)))
            {
                voids.push((x, y));
            }
        }
    }
    let mut shares = Vec::new();
    // 全部屋に数字がある場合は、負担を分け直しても同じ。
    let numbered_board = (0..board.cell_count()).all(|cell| numbered(board, cell));
    for horizontal in 0..=if numbered_board { 0 } else { 3 } {
        let mut row_extra = vec![[0; 2]; board.cell_count()];
        let mut col_extra = vec![[0; 2]; board.cell_count()];
        let scan = |lines: &[crate::board::LineScan], share, extra: &mut [_]| {
            lines
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    line_cost(
                        board,
                        model,
                        line,
                        share,
                        i == 0 || i + 1 == lines.len(),
                        extra,
                    )
                })
                .collect::<Option<Vec<_>>>()
        };
        let rows = scan(board.row_lines(), horizontal, &mut row_extra)?;
        let cols = scan(board.col_lines(), 3 - horizontal, &mut col_extra)?;
        let rest = points - 3 * black - voids.len() as i64 - rows.iter().chain(&cols).sum::<i64>();
        shares.push(Share {
            horizontal,
            rows,
            cols,
            rest,
            row_extra,
            col_extra,
        });
    }
    Some(BoardLedger {
        points,
        black,
        voids,
        shares,
    })
}
