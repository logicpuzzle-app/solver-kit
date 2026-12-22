//! 未確定マスと縮約済みの格子点を結ぶ森を使う。
use super::*;

const FILL: &str = "辺の充填（部屋の組）";
const CORNER: &str = "カドは黒（部屋の組）";
const WHITE_SQUARE: &str = "白の 2×2 を作らない";
const FREE_EDGE: &str = "自由縁は一間跳び";
const SHARED: &str = "共有格子点を使い切る";
const EARTH: &str = "アースしない黒を置かない";

pub(super) fn enabled(rule: &str) -> bool {
    !matches!(rule, WHITE_SQUARE | FREE_EDGE | FILL)
}

pub(super) struct Region {
    vertices: Vec<Vertex>,
    credit: i64,
}

struct Vertex {
    class: usize,
    supporters: Vec<usize>,
    rule: &'static str,
    point: Option<(i32, i32)>,
}

impl Region {
    pub(super) fn new(board: &Board, raw: &RoomLedger) -> Self {
        let classes = raw
            .corners
            .iter()
            .flatten()
            .max()
            .map_or(0, |&class| class + 1);
        let mut supports = vec![Vec::new(); classes];
        for (at, corners) in raw
            .corners
            .iter()
            .enumerate()
            .filter(|(at, _)| raw.available[*at])
        {
            for &class in corners {
                supports[class].push(at);
            }
        }
        let room = board.room(raw.room);
        let vertices = supports
            .into_iter()
            .enumerate()
            .filter(|(_, cells)| !cells.is_empty())
            .map(|(class, supporters)| {
                let (x, y) = board.position(raw.cells[supporters[0]]);
                // 四隅のクラス番号は順番を保って重複が消されるので、説明に使う
                // 座標は、通常の格子点と確認できる範囲に限る。
                let corners = &raw.corners[supporters[0]];
                let point = (corners.len() == 4).then(|| {
                    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                        [corners.iter().position(|&known| known == class).unwrap()]
                });
                let rule = point.map_or(SHARED, |(x, y)| {
                    let nearby = lattice_cells(board, x, y);
                    let inside = nearby
                        .iter()
                        .filter(|cell| room.cells.binary_search(cell).is_ok())
                        .count();
                    match inside {
                        4 if nearby.len() == 4 => WHITE_SQUARE,
                        1..=3 => FREE_EDGE,
                        _ => SHARED,
                    }
                });
                Vertex {
                    class,
                    supporters,
                    point,
                    rule,
                }
            })
            .collect();
        Self {
            vertices,
            credit: credit(raw, &raw.available),
        }
    }

    pub(super) fn rest(&self, raw: &RoomLedger) -> Option<i64> {
        (raw.available.iter().filter(|&&state| state).count() >= raw.needed)
            .then(|| self.vertices.len() as i64 - 1 + self.credit - 3 * raw.needed as i64)
    }

    fn ledger(&self, board: &Board, answer: &AnswerModel, raw: &RoomLedger) -> Ledger {
        let room = board.room(raw.room);
        // 生の格子点の位置に紐づけた、縮約前から分かっている消費。これらは既に
        // 残余勘定の母数へ折り込み済みなので、台帳から再度引かない。
        let mut charges = Vec::new();
        for y in room.bounds.min_y..=room.bounds.max_y + 1 {
            for x in room.bounds.min_x..=room.bounds.max_x + 1 {
                if x == 0 || y == 0 || x == board.cols || y == board.rows {
                    continue;
                }
                let inside: Vec<_> = lattice_cells(board, x, y)
                    .into_iter()
                    .filter(|&cell| board.room_id(cell) == raw.room)
                    .collect();
                if inside.is_empty() {
                    continue;
                }
                if inside.iter().all(|&cell| answer.is_white(cell)) {
                    let rule = if inside.len() == 4 {
                        "白の 2×2（既知）"
                    } else {
                        "自由縁の未使用格子点（既知）"
                    };
                    charges.push(Charge {
                        rule,
                        cells: inside,
                        point: Some((x, y)),
                        amount: 1,
                    });
                }
            }
        }
        let outside = room
            .cells
            .iter()
            .flat_map(|&cell| board.diagonals(cell).iter().copied())
            .filter(|&cell| board.room_id(cell) != raw.room && answer.is_black(cell))
            .collect::<std::collections::BTreeSet<_>>();
        for cell in outside {
            // 接触相手は表示する。同じ連なりに属する複数の黒を二重に引かない。
            charges.push(Charge::at(
                "外の確定黒との斜め接触（縮約済み）",
                vec![cell],
                0,
            ));
        }
        Ledger {
            region: Seed::Room(raw.room),
            points: self.vertices.len() as i64 - 1,
            edge: self.credit,
            black: raw.black as i64,
            needed: raw.needed as i64,
            tau: self.rest(raw).unwrap(),
            horizontal_share: None,
            initial_tau: None,
            charges,
        }
    }

    fn vertex_charge(&self, board: &Board, raw: &RoomLedger, vertex: &Vertex) -> Charge {
        let cells = if let Some((x, y)) = vertex.point {
            lattice_cells(board, x, y)
                .into_iter()
                .filter(|&cell| board.room_id(cell) == raw.room)
                .collect()
        } else {
            vertex.supporters.iter().map(|&at| raw.cells[at]).collect()
        };
        Charge {
            rule: vertex.rule,
            cells,
            point: vertex.point,
            amount: 1,
        }
    }

    fn zero(&self, board: &Board, raw: &RoomLedger, open: &[bool]) -> Vec<(usize, Charge)> {
        let mut forces = Vec::new();
        for vertex in &self.vertices {
            let mut supporters = vertex.supporters.iter().copied().filter(|&at| open[at]);
            if let (Some(at), None) = (supporters.next(), supporters.next()) {
                forces.push((at, self.vertex_charge(board, raw, vertex)));
            }
        }
        let group_max: Vec<_> = raw
            .groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .filter(|&&(at, _)| open[at])
                    .map(|&(_, saving)| saving)
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let mut at_least = [0; 4];
        for &saving in &group_max {
            for count in at_least.iter_mut().take(saving + 1).skip(1) {
                *count += 1;
            }
        }
        for (group, &maximum) in raw.groups.iter().zip(&group_max) {
            if maximum == 0 || at_least[maximum] > raw.needed {
                continue;
            }
            let mut best = group
                .iter()
                .filter(|&&(at, saving)| open[at] && saving == maximum);
            if let (Some(&(at, saving)), None) = (best.next(), best.next()) {
                let (x, y) = board.position(raw.cells[at]);
                let corner = (x == 0 || x + 1 == board.cols) && (y == 0 || y + 1 == board.rows);
                let rule = if corner && saving == 2 { CORNER } else { FILL };
                let cells = group.iter().map(|&(at, _)| raw.cells[at]).collect();
                forces.push((at, Charge::at(rule, cells, 1)));
            }
        }
        forces
    }

    // 残った候補が全て黒であると緩めても互いにつながらない場合、木が最低
    // 何本に分かれるかを数える。未使用の点はここでは数えない。
    fn disconnected(&self, raw: &RoomLedger, open: &[bool]) -> bool {
        fn root(parent: &[usize], mut i: usize) -> usize {
            while i != parent[i] {
                i = parent[i];
            }
            i
        }
        let count = raw
            .corners
            .iter()
            .flatten()
            .max()
            .map_or(0, |&class| class + 1);
        let mut parent: Vec<_> = (0..count).collect();
        for corners in raw
            .corners
            .iter()
            .enumerate()
            .filter(|(at, _)| open[*at])
            .map(|(_, c)| c)
        {
            for &other in &corners[1..] {
                let a = root(&parent, corners[0]);
                let b = root(&parent, other);
                parent[a] = b;
            }
        }
        let mut roots = self
            .vertices
            .iter()
            .filter(|v| v.supporters.iter().any(|&at| open[at]))
            .map(|v| root(&parent, v.class));
        roots.next().is_some_and(|first| roots.any(|r| r != first))
    }

    fn losses(&self, board: &Board, raw: &RoomLedger, open: &[bool]) -> Vec<Charge> {
        let mut spent: Vec<_> = self
            .vertices
            .iter()
            .filter(|vertex| !vertex.supporters.iter().any(|&at| open[at]))
            .map(|vertex| self.vertex_charge(board, raw, vertex))
            .collect();
        let loss = self.credit - credit(raw, open);
        if loss > 0 {
            let removed = raw
                .groups
                .iter()
                .flatten()
                .filter(|&&(at, _)| !open[at])
                .map(|&(at, _)| raw.cells[at])
                .collect();
            spent.push(Charge::at(FILL, removed, loss));
        }
        spent
    }

    pub(super) fn deductions(
        &self,
        board: &Board,
        answer: &AnswerModel,
        raw: &RoomLedger,
        out: &mut Vec<Candidate>,
    ) {
        let ledger = Rc::new(self.ledger(board, answer, raw));
        if ledger.tau == 0 {
            for (at, rule) in self.zero(board, raw, &raw.available) {
                out.push(candidate(
                    &ledger,
                    raw.cells[at],
                    CellState::White,
                    rule,
                    1,
                    "残した格子点または割引を使い切れない",
                    Vec::new(),
                ));
            }
        }
        for &cell in raw
            .cells
            .iter()
            .zip(&raw.available)
            .filter_map(|(cell, &usable)| usable.then_some(cell))
        {
            for assumed in [CellState::Black, CellState::White] {
                if ledger.tau == 0 && assumed == CellState::White {
                    continue;
                }
                let mut trial = answer.clone();
                trial.set(cell, assumed).unwrap();
                if assumed == CellState::Black {
                    for &near in board.neighbours(cell) {
                        if trial.set(near, CellState::White).is_err() {
                            break;
                        }
                    }
                }
                let open = |trial: &AnswerModel| {
                    raw.cells
                        .iter()
                        .zip(&raw.available)
                        .map(|(&cell, &usable)| usable && !trial.is_white(cell))
                        .collect::<Vec<_>>()
                };
                let mut allowed = open(&trial);
                let spent = self.losses(board, raw, &allowed);
                let cost: i64 = spent.iter().map(|entry| entry.amount).sum();
                if cost > ledger.tau {
                    let cause = spent[0].clone();
                    out.push(candidate(
                        &ledger,
                        cell,
                        assumed,
                        cause,
                        cost,
                        "未使用格子点と辺の損失が余りを超える",
                        spent.into_iter().map(|entry| (entry, Vec::new())).collect(),
                    ));
                    continue;
                }
                if cost != ledger.tau {
                    continue;
                }
                let mut continuation: Vec<_> =
                    spent.into_iter().map(|entry| (entry, Vec::new())).collect();
                let mut broken = None;
                let mut cause = None;
                for _ in 0..16 {
                    if self.disconnected(raw, &allowed) {
                        broken = Some("残せる黒を全てつないでも木が二つ以上に分かれる");
                        cause = Some(Charge::at(EARTH, vec![cell], 1));
                        break;
                    }
                    // 使用可能な格子点を全部使うために必要な黒だけを置く。
                    let next = self
                        .zero(board, raw, &allowed)
                        .into_iter()
                        .find(|(at, _)| trial.is_unknown(raw.cells[*at]));
                    let Some((required, rule)) = next else {
                        break;
                    };
                    let mut writes = vec![(raw.cells[required], CellState::Black)];
                    writes.extend(
                        board
                            .neighbours(raw.cells[required])
                            .iter()
                            .copied()
                            .map(|cell| (cell, CellState::White)),
                    );
                    continuation.push((rule.clone(), writes.clone()));
                    if writes
                        .into_iter()
                        .any(|(cell, colour)| trial.set(cell, colour).is_err())
                    {
                        broken = Some("余り 0 で必要になった黒が隣り合う");
                        cause = Some(rule);
                        break;
                    }
                    allowed = open(&trial);
                    if self
                        .losses(board, raw, &allowed)
                        .iter()
                        .map(|entry| entry.amount)
                        .sum::<i64>()
                        > ledger.tau
                    {
                        broken = Some("余り 0 の規則を適用すると追加のペナルティが生じる");
                        cause = Some(rule);
                        break;
                    }
                }
                if let (Some(broken), Some(cause)) = (broken, cause) {
                    let rule = continuation.first().map_or(cause, |(rule, _)| rule.clone());
                    out.push(candidate(
                        &ledger,
                        cell,
                        assumed,
                        rule,
                        cost,
                        broken,
                        continuation,
                    ));
                }
            }
        }
    }
}

fn credit(raw: &RoomLedger, open: &[bool]) -> i64 {
    let mut groups = [0; 4];
    for group in &raw.groups {
        if let Some(saving) = group
            .iter()
            .filter(|&&(at, _)| open[at])
            .map(|&(_, saving)| saving)
            .max()
        {
            groups[saving] += 1;
        }
    }
    let mut needed = raw.needed;
    let mut result = 0;
    for saving in (1..4).rev() {
        let take = needed.min(groups[saving]);
        needed -= take;
        result += take * saving;
    }
    result as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::shape_table::rectangle_board;

    fn check_rule(board: &Board, answer: &AnswerModel, room: usize, cell: usize, rule: &str) {
        let mut found = false;
        penalty_rooms(board, answer, |raw| {
            if raw.room == room {
                let region = Region::new(board, &raw);
                assert_eq!(region.rest(&raw), Some(0));
                found = region
                    .zero(board, &raw, &raw.available)
                    .iter()
                    .any(|(at, cause)| raw.cells[*at] == cell && cause.rule == rule);
            }
        })
        .unwrap();
        assert!(found, "{rule}");
    }

    #[test]
    fn a_zero_ledger_requires_a_corner_black() {
        let (board, room) = rectangle_board(3, 3, (0, 0), (3, 3), 4);
        check_rule(
            &board,
            &AnswerModel::new(&board),
            room,
            board.index(0, 0),
            CORNER,
        );
    }

    #[test]
    fn a_zero_ledger_fills_a_wall_group() {
        let (board, room) = rectangle_board(5, 5, (1, 0), (2, 4), 4);
        let mut answer = AnswerModel::new(&board);
        for (x, y) in [(1, 0), (2, 3)] {
            answer.set(board.index(x, y), CellState::White).unwrap();
        }
        check_rule(&board, &answer, room, board.index(2, 0), FILL);
    }

    #[test]
    fn the_fourth_cell_of_an_internal_square_is_black() {
        let (board, room) = rectangle_board(4, 4, (1, 1), (2, 2), 1);
        let mut answer = AnswerModel::new(&board);
        for (x, y) in [(2, 1), (1, 2), (2, 2)] {
            answer.set(board.index(x, y), CellState::White).unwrap();
        }
        check_rule(&board, &answer, room, board.index(1, 1), WHITE_SQUARE);
    }

    #[test]
    fn two_whites_cannot_share_a_free_edge_point_at_zero() {
        let (board, room) = rectangle_board(5, 5, (1, 1), (3, 3), 5);
        let mut answer = AnswerModel::new(&board);
        answer.set(board.index(2, 1), CellState::White).unwrap();
        check_rule(&board, &answer, room, board.index(1, 1), FREE_EDGE);
    }

    #[test]
    fn disconnected_candidate_woods_cannot_make_one_tree() {
        let (board, _) = rectangle_board(5, 3, (1, 1), (3, 1), 2);
        let answer = AnswerModel::new(&board);
        penalty_rooms(&board, &answer, |raw| {
            let region = Region::new(&board, &raw);
            assert!(!region.disconnected(&raw, &raw.available));
            assert!(region.disconnected(&raw, &[true, false, true]));
        })
        .unwrap();
    }

    #[test]
    fn one_unit_cannot_pay_for_black_in_the_middle_of_a_free_strip() {
        let (board, _) = rectangle_board(5, 3, (1, 1), (3, 1), 2);
        let answer = AnswerModel::new(&board);
        let mut candidates = Vec::new();
        penalty_rooms(&board, &answer, |raw| {
            Region::new(&board, &raw).deductions(&board, &answer, &raw, &mut candidates);
        })
        .unwrap();
        assert!(candidates.iter().any(|candidate| {
            candidate.cell == board.index(2, 1)
                && candidate.colour == CellState::White
                && candidate.proof.ledger.tau == 1
                && candidate.proof.spent > 1
        }));
    }
}
