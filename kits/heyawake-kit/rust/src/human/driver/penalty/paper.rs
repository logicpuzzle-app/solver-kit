//! 盤面の初期余裕と、壁沿い二列の Tobo 定理。
use super::*;

pub(super) struct BoardPaper {
    pub edge: i64,
    pub sides: Vec<Side>,
}

pub(super) struct Side {
    pub cells: Vec<usize>,
    pub strip: Vec<usize>,
    pub maximum: i64,
    pub tobo: i64,
}

impl BoardPaper {
    pub(super) fn new(board: &Board, answer: &AnswerModel) -> Option<Self> {
        if board.cols < 2
            || board.rows < 2
            || board
                .rooms
                .iter()
                .any(|room| room.clue.is_none_or(|n| n < 0))
        {
            return None;
        }
        let sides: Vec<_> = [board.row_lines(), board.col_lines()]
            .into_iter()
            .flat_map(|lines| {
                [
                    Side::new(board, answer, &lines[0].cells, &lines[1].cells),
                    Side::new(
                        board,
                        answer,
                        &lines[lines.len() - 1].cells,
                        &lines[lines.len() - 2].cells,
                    ),
                ]
            })
            .collect();
        let edge = sides.iter().map(|side| side.maximum).sum();
        Some(Self { edge, sides })
    }
}

impl Side {
    fn new(board: &Board, answer: &AnswerModel, edge: &[usize], next: &[usize]) -> Self {
        let mut strip: Vec<_> = edge.iter().chain(next).copied().collect();
        strip.sort_unstable();
        let length = edge.len() as i64;
        let maximum = edge.len().div_ceil(2) as i64;
        let mut black_lower = 0;
        for room in &board.rooms {
            let count = i64::from(room.clue.unwrap_or(0).max(0));
            let mut black = 0;
            let mut outside_available = 0;
            for &cell in &room.cells {
                if strip.binary_search(&cell).is_ok() {
                    black += i64::from(answer.is_black(cell));
                } else {
                    outside_available += i64::from(!answer.is_white(cell));
                }
            }
            black_lower += black.max(count - outside_available);
        }
        let tobo = (maximum - (length - black_lower + 1)).max(0);
        Self {
            cells: edge.to_vec(),
            strip,
            maximum,
            tobo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::shape_table::rectangle_board;

    #[test]
    fn tobo_counts_two_losses_at_the_left_side() {
        let (board, _) = rectangle_board(6, 11, (0, 0), (2, 11), 8);
        let answer = AnswerModel::new(&board);
        let left = Side::new(
            &board,
            &answer,
            &board.col_lines()[0].cells,
            &board.col_lines()[1].cells,
        );
        assert_eq!((left.maximum, left.tobo), (6, 2));
    }
}
