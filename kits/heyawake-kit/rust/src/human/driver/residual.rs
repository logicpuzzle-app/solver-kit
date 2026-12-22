//! H3・H4 の確定直前の部屋を分類する。手の選択には使わない。
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;

use super::super::attribute::{json_string, reference, symbol};
use super::super::shape::{Margin, Point, ShapeKey};
use super::Colours;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Side {
    Far,
    Near,
    White,
    Black,
    Edge,
}

impl Side {
    fn code(self) -> char {
        match self {
            Self::Edge => '0',
            Self::White => 'w',
            Self::Black => 'k',
            Self::Near => '1',
            Self::Far => '2',
        }
    }

    // 内部の境界は仮想の部屋の外周。盤面の端や、端から 1 マスの部屋境界ではない。
    fn table_margin(self) -> i32 {
        match self {
            Self::Edge => 0,
            Self::Near => 1,
            _ => 2,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Comparison {
    label: &'static str,
    expected: Vec<(Point, CellState)>,
    extra: usize,
    missing: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Residual {
    pub(super) key: ShapeKey,
    name: String,
    sides: Option<[Side; 4]>,
    standard: bool,
    comparison: Option<Comparison>,
}

fn side(
    board: &Board,
    answer: &AnswerModel,
    room: usize,
    distance: i32,
    cells: impl Iterator<Item = Point>,
) -> Side {
    if distance == 0 {
        return Side::Edge;
    }
    cells
        .map(|(x, y)| {
            let cell = board.index(x, y);
            if board.room_id(cell) == room {
                match answer.state(cell) {
                    CellState::Black => Side::Black,
                    CellState::White => Side::White,
                    CellState::Unknown => Side::Far,
                }
            } else if distance == 1 {
                Side::Near
            } else {
                Side::Far
            }
        })
        .max()
        .unwrap()
}

impl Residual {
    pub(super) fn new(board: &Board, answer: &AnswerModel, room: usize, writes: &Colours) -> Self {
        let data = board.room(room);
        let n = data.clue.unwrap()
            - data
                .cells
                .iter()
                .filter(|&&cell| answer.is_black(cell))
                .count() as i32;
        let open: Vec<_> = data
            .cells
            .iter()
            .filter(|&&cell| answer.is_unknown(cell))
            .map(|&cell| board.position(cell))
            .collect();
        let x = open.iter().map(|&(x, _)| x).min().unwrap();
        let y = open.iter().map(|&(_, y)| y).min().unwrap();
        let right = open.iter().map(|&(x, _)| x).max().unwrap();
        let bottom = open.iter().map(|&(_, y)| y).max().unwrap();
        let size = (right - x + 1, bottom - y + 1);
        if open.len() != (size.0 * size.1) as usize {
            let offsets: Vec<_> = open.iter().map(|&(px, py)| (px - x, py - y)).collect();
            return Self {
                key: ShapeKey::footprint(size, n, &offsets),
                name: format!("残り形: {} マスに黒 {n}", open.len()),
                sides: None,
                standard: false,
                comparison: None,
            };
        }

        // 1 は辺に直交する距離で判定。辺の一部が同室の白に接するときも w にする。
        let sides = [
            side(board, answer, room, y, (x..=right).map(|px| (px, y - 1))),
            side(
                board,
                answer,
                room,
                board.rows - 1 - bottom,
                (x..=right).map(|px| (px, bottom + 1)),
            ),
            side(board, answer, room, x, (y..=bottom).map(|py| (x - 1, py))),
            side(
                board,
                answer,
                room,
                board.cols - 1 - right,
                (y..=bottom).map(|py| (right + 1, py)),
            ),
        ];
        let (key, orientations) =
            ShapeKey::rectangle(size, n, Margin(sides.map(Side::table_margin)));
        let canonical = orientations
            .iter()
            .map(|symmetry| symmetry.sides(sides))
            .max()
            .unwrap();
        let place: String = canonical.iter().map(|side| side.code()).collect();
        let name = format!("残り形: {n}in{}×{}（{place}）", key.a, key.b);
        let row = reference::lookup(&key);
        let standard = row.is_some_and(|row| row.tier.as_deref() == Some("定石"));
        let comparison = if let Some(row) = row {
            let mut expected = Vec::new();
            // U1 の対称性で実盤面の未確定マスへ戻す。すでに書かれた色は比較から外す。
            for py in (y - 1).max(0)..=(bottom + 1).min(board.rows - 1) {
                for px in (x - 1).max(0)..=(right + 1).min(board.cols - 1) {
                    if !answer.is_unknown(board.index(px, py)) {
                        continue;
                    }
                    if let Some(state) = orientations.iter().find_map(|symmetry| {
                        row.forced
                            .get(&symmetry.point((px - x, py - y), size.0, size.1))
                    }) {
                        expected.push(((px, py), *state));
                    }
                }
            }
            let actual: Vec<_> = writes
                .iter()
                .map(|&(cell, state)| (board.position(cell), state))
                .collect();
            let extra = actual
                .iter()
                .filter(|claim| !expected.contains(claim))
                .count();
            let missing = expected
                .iter()
                .filter(|claim| !actual.contains(claim))
                .count();
            let label = match (extra, missing) {
                (0, 0) => "同じ",
                (extra, missing) if extra > missing => "表より多い",
                _ => "表より少ない",
            };
            Comparison {
                label,
                expected,
                extra,
                missing,
            }
        } else {
            Comparison {
                label: "表にない",
                expected: Vec::new(),
                extra: 0,
                missing: 0,
            }
        };
        Self {
            key,
            name,
            sides: Some(canonical),
            standard,
            comparison: Some(comparison),
        }
    }

    pub(super) fn shape_rank(&self) -> Option<usize> {
        if self.comparison.as_ref()?.label != "同じ" {
            return None;
        }
        let row = reference::lookup(&self.key)?;
        Some(super::rooms::shape_stage(row.tier.as_deref()))
    }

    pub(super) fn json(&self) -> String {
        let sides = self.sides.map_or_else(
            || "null".to_owned(),
            |sides| json_string(&sides.map(Side::code).into_iter().collect::<String>()),
        );
        let comparison = self.comparison.as_ref().map_or_else(
            || "null".to_owned(),
            |data| {
                let expected = data
                    .expected
                    .iter()
                    .map(|&((x, y), state)| {
                        format!(
                            "{{\"x\":{x},\"y\":{y},\"state\":\"{}\"}}",
                            symbol(state) as char
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"label\":{},\"expected\":[{expected}],\"extra\":{},\"missing\":{}}}",
                    json_string(data.label),
                    data.extra,
                    data.missing
                )
            },
        );
        let diagram = self.key.cells.as_ref().map_or_else(
            || "null".to_owned(),
            |cells| {
                let rows = cells
                    .chunks(self.key.b as usize)
                    .map(|row| {
                        let line: String = row
                            .iter()
                            .map(|&cell| if cell { '?' } else { ' ' })
                            .collect();
                        json_string(&line)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!("[{rows}]")
            },
        );
        format!("{{\"key\":{},\"name\":{},\"sides\":{sides},\"standard\":{},\"comparison\":{comparison},\"diagram\":{diagram}}}",
            self.key.json(), json_string(&self.name), self.standard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::shape_table::rectangle_board;

    #[test]
    fn two_whites_reduce_2in2x3_to_2in2x2() {
        rectangle_with_two_whites(2, 3, "残り形: 2in2×2");
    }

    #[test]
    fn two_whites_reduce_3in2x4_to_3in2x3() {
        rectangle_with_two_whites(3, 4, "残り形: 3in2×3");
    }

    fn rectangle_with_two_whites(n: i32, width: i32, name: &str) {
        let (board, room) = rectangle_board(8, 6, (2, 2), (width, 2), n);
        let mut answer = AnswerModel::new(&board);
        for y in 2..4 {
            answer.set(board.index(2, y), CellState::White).unwrap();
        }
        let residual = Residual::new(&board, &answer, room, &vec![]);
        assert!(residual.name.starts_with(name));
        assert_eq!(
            (residual.key.n, residual.key.a, residual.key.b),
            (n, 2, width - 1)
        );
        assert!(residual.sides.unwrap().contains(&Side::White));
    }

    #[test]
    fn irregular_residual_has_the_same_key_in_all_eight_symmetries() {
        let shape = [(0, 0), (1, 0), (2, 0), (2, 1), (3, 1)];
        let mut keys = Vec::new();
        for transpose in [false, true] {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let size = if transpose { (2, 4) } else { (4, 2) };
                    let (board, room) = rectangle_board(8, 8, (2, 2), size, 2);
                    let mut answer = AnswerModel::new(&board);
                    let open: Vec<_> = shape
                        .iter()
                        .map(|&(x, y)| {
                            let x = if flip_x { 3 - x } else { x };
                            let y = if flip_y { 1 - y } else { y };
                            if transpose {
                                (y + 2, x + 2)
                            } else {
                                (x + 2, y + 2)
                            }
                        })
                        .collect();
                    for &cell in &board.room(room).cells {
                        if !open.contains(&board.position(cell)) {
                            answer.set(cell, CellState::White).unwrap();
                        }
                    }
                    let residual = Residual::new(&board, &answer, room, &vec![]);
                    assert_eq!(residual.name, "残り形: 5 マスに黒 2");
                    keys.push(residual.key);
                }
            }
        }
        assert!(keys.iter().all(|key| key == &keys[0]));
    }
}
