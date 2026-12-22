use super::shape::Point;
use crate::board::Board;

pub(super) fn rectangle_board(
    cols: i32,
    rows: i32,
    (x0, y0): Point,
    (width, height): Point,
    n: i32,
) -> (Board, usize) {
    let inside = |x, y| (x0..x0 + width).contains(&x) && (y0..y0 + height).contains(&y);
    let vertical = (0..rows)
        .flat_map(|y| (0..cols - 1).map(move |x| inside(x, y) != inside(x + 1, y)))
        .collect();
    let horizontal = (0..rows - 1)
        .flat_map(|y| (0..cols).map(move |x| inside(x, y) != inside(x, y + 1)))
        .collect();
    let outer_rooms = if height == rows {
        usize::from(x0 > 0) + usize::from(x0 + width < cols)
    } else if width == cols {
        usize::from(y0 > 0) + usize::from(y0 + height < rows)
    } else {
        1
    };
    let room_id = usize::from(!inside(0, 0));
    let mut clues = vec![None; outer_rooms + 1];
    clues[room_id] = Some(n);
    let board = Board::new(cols, rows, vertical, horizontal, clues).unwrap();
    (board, room_id)
}
