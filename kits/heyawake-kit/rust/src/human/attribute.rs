//! Helpers for the human trace and its embedded shape reference.
use super::shape::{Point, ShapeKey};
use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::status::Status;
use crate::techniques::{
    black_adjacent::black_adjacent, clue::clue, cut_white::cut_white, three_in_line::three_in_line,
};

pub(super) mod reference;

pub fn prepare() -> Result<(), String> {
    reference::table().map(|_| ()).map_err(str::to_owned)
}

pub(crate) fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

pub(super) fn symbol(state: CellState) -> u8 {
    match state {
        CellState::Black => b'#',
        CellState::White => b'.',
        CellState::Unknown => b'?',
    }
}

pub(super) fn settle_four(
    board: &Board,
    answer: &mut AnswerModel,
    mut recorder: Option<&mut Recorder>,
) -> Status {
    loop {
        let mut methods = AnswerMethods::new(board, answer, recorder.as_deref_mut());
        let mut moved = false;
        for technique in [clue, black_adjacent, three_in_line, cut_white] {
            match technique(&mut methods) {
                Status::Stopped => {}
                Status::Advanced => moved = true,
                Status::Broken => return Status::Broken,
            }
        }
        if !moved {
            return Status::Stopped;
        }
    }
}

struct Geometry<'a> {
    board: &'a Board,
    key: ShapeKey,
    origin: Point,
    width: i32,
    height: i32,
}

pub(super) fn room_outside_label(
    board: &Board,
    room: usize,
    n: i32,
    cell: usize,
    state: CellState,
) -> &'static str {
    let bounds = board.room(room).bounds;
    let geometry = Geometry {
        board,
        key: ShapeKey::for_room(board, room, n),
        origin: (bounds.min_x, bounds.min_y),
        width: bounds.max_x - bounds.min_x + 1,
        height: bounds.max_y - bounds.min_y + 1,
    };
    outside_label(&geometry, cell, state).0
}

fn outside_label(
    geometry: &Geometry<'_>,
    cell: usize,
    state: CellState,
) -> (&'static str, Option<&'static str>) {
    let key = &geometry.key;
    if state == CellState::Black {
        return ("外の黒", None);
    }
    if key.cells.is_some() || key.a != 2 || key.b != key.n {
        return ("外の白", None);
    }
    let board = geometry.board;
    let (x, y) = board.position(cell);
    let (left, top) = geometry.origin;
    let right = left + geometry.width - 1;
    let bottom = top + geometry.height - 1;
    // 長手方向を横に揃え、短辺との接点から見た外側の白を調べる。
    let orientations = [
        (
            geometry.width,
            geometry.height,
            x,
            y,
            left,
            right,
            top,
            bottom,
            board.cols,
            board.rows,
        ),
        (
            geometry.height,
            geometry.width,
            y,
            x,
            top,
            bottom,
            left,
            right,
            board.rows,
            board.cols,
        ),
    ];
    let mut labels = Vec::new();
    for (width, height, x, y, left, right, top, bottom, cols, rows) in orientations {
        if width != key.b || height != 2 || (y != top - 1 && y != bottom + 1) {
            continue;
        }
        if left < x && x < right {
            labels.push("腹の白");
        }
        if (left == 0 && x == left) || (right == cols - 1 && x == right) {
            labels.push("足下の白");
        }
        let along_other_edge = (y == 0 && top == 1) || (y == rows - 1 && bottom == rows - 2);
        if along_other_edge
            && ((left == 0 && x == right && right != cols - 1)
                || (right == cols - 1 && x == left && left != 0))
        {
            labels.push("端の肩の白");
        }
    }
    labels.sort_unstable();
    labels.dedup();
    match labels.as_slice() {
        [label] => (label, None),
        [] => ("外の白", Some("市松形の位置が定義外")),
        _ => ("外の白", Some("位置ラベルが複数")),
    }
}
