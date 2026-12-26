//! 内と外。
//!
//! ループは盤面を内と外に分ける。マスの角(格子点)はどれも内か外かの
//! どちらかにあり、盤面のふちの格子点はぜんぶ外。線が通る辺は、その線が
//! またぐマスの境目の両端の格子点を内と外に分け、× の辺の両端は同じ側になる。
//!
//! 丸からも関係が出る。白丸は直進するので、白丸のマスの対角の格子点は
//! 2 組とも内外が逆。黒丸は曲がるので、対角の 2 組のうちちょうど 1 組だけが逆。
//!
//! 格子点どうしの「同じ側 / 逆の側」を偶奇つきの Union-Find でつないでいき、
//! 未定の辺の両端がすでにつながっていれば、その辺は線か × に決まる。
//! 直線のカット偶奇と袋小路の封鎖は、この手筋の特別な場合にあたる。
use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::EdgeState;
use crate::board::{Board, BLACK, WHITE};
use crate::reasons::INOUT;
use crate::status::Status;

/// 偶奇つきの Union-Find。`parity[i]` は親との内外の違い(0 = 同じ側)。
pub(crate) struct ParityUf {
    parent: Vec<u32>,
    parity: Vec<u8>,
}

impl ParityUf {
    pub(crate) fn new(n: usize) -> Self {
        ParityUf {
            parent: (0..n as u32).collect(),
            parity: vec![0; n],
        }
    }

    /// (根, 根との違い)。
    pub(crate) fn find(&mut self, node: usize) -> (usize, u8) {
        let mut root = node;
        let mut total = 0u8;
        while self.parent[root] as usize != root {
            total ^= self.parity[root];
            root = self.parent[root] as usize;
        }
        // 経路を縮める。
        let mut cur = node;
        let mut rest = total;
        while self.parent[cur] as usize != cur {
            let next = self.parent[cur] as usize;
            let step = self.parity[cur];
            self.parent[cur] = root as u32;
            self.parity[cur] = rest;
            rest ^= step;
            cur = next;
        }
        (root, total)
    }

    /// a と b の違いを diff(0 = 同じ側、1 = 逆)とする。
    /// Ok(true) = 新しくつないだ / Ok(false) = すでに同じ関係 / Err = 食い違い。
    pub(crate) fn union(&mut self, a: usize, b: usize, diff: u8) -> Result<bool, ()> {
        let (ra, pa) = self.find(a);
        let (rb, pb) = self.find(b);
        if ra == rb {
            return if pa ^ pb == diff { Ok(false) } else { Err(()) };
        }
        self.parent[ra] = rb as u32;
        self.parity[ra] = pa ^ pb ^ diff;
        Ok(true)
    }

    /// すでにつながっていれば、その違い。
    pub(crate) fn relation(&mut self, a: usize, b: usize) -> Option<u8> {
        let (ra, pa) = self.find(a);
        let (rb, pb) = self.find(b);
        (ra == rb).then_some(pa ^ pb)
    }
}

/// 辺がまたぐ境目の両端の格子点。格子点は (cols+1)×(rows+1) 個。
pub(crate) fn edge_corners(board: &Board, edge: usize) -> (usize, usize) {
    let w = board.cols + 1;
    let [a, _] = board.edge_cells(edge);
    let (x, y) = board.position(a);
    if board.edge_is_horizontal(edge) {
        (y * w + x + 1, (y + 1) * w + x + 1)
    } else {
        ((y + 1) * w + x, (y + 1) * w + x + 1)
    }
}

/// マスの 4 つの角: 左上・右上・右下・左下。
pub(crate) fn cell_corners(board: &Board, cell: usize) -> [usize; 4] {
    let w = board.cols + 1;
    let (x, y) = board.position(cell);
    [
        y * w + x,
        y * w + x + 1,
        (y + 1) * w + x + 1,
        (y + 1) * w + x,
    ]
}

/// ふちの格子点をぜんぶ同じ側(外)につなぐ。
pub(crate) fn join_border(board: &Board, mut join: impl FnMut(usize, usize)) {
    let w = board.cols + 1;
    let h = board.rows + 1;
    for x in 0..w {
        join(0, x);
        join(0, (h - 1) * w + x);
    }
    for y in 0..h {
        join(0, y * w);
        join(0, y * w + w - 1);
    }
}

pub fn inout(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    let mut uf = ParityUf::new((board.cols + 1) * (board.rows + 1));
    join_border(board, |a, b| {
        let _ = uf.union(a, b, 0);
    });

    for edge in 0..board.edge_count() {
        let diff = match answer.answer.edge(edge) {
            EdgeState::Unknown => continue,
            EdgeState::Line => 1,
            EdgeState::Bar => 0,
        };
        let (p, q) = edge_corners(board, edge);
        if uf.union(p, q, diff).is_err() {
            return Status::Broken;
        }
    }

    for &(cell, pearl) in board.pearls() {
        if pearl == WHITE {
            let [nw, ne, se, sw] = cell_corners(board, cell);
            if uf.union(nw, se, 1).is_err() || uf.union(ne, sw, 1).is_err() {
                return Status::Broken;
            }
        }
    }
    // 黒丸: 対角の片方の関係が分かれば、もう片方はその逆。
    loop {
        let mut changed = false;
        for &(cell, pearl) in board.pearls() {
            if pearl != BLACK {
                continue;
            }
            let [nw, ne, se, sw] = cell_corners(board, cell);
            for (known, other) in [((nw, se), (ne, sw)), ((ne, sw), (nw, se))] {
                if let Some(diff) = uf.relation(known.0, known.1) {
                    match uf.union(other.0, other.1, 1 - diff) {
                        Ok(true) => changed = true,
                        Ok(false) => {}
                        Err(()) => return Status::Broken,
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut result = Status::Stopped;
    for edge in 0..board.edge_count() {
        if !answer.answer.is_unknown(edge) {
            continue;
        }
        let (p, q) = edge_corners(board, edge);
        if let Some(diff) = uf.relation(p, q) {
            let state = if diff == 1 {
                EdgeState::Line
            } else {
                EdgeState::Bar
            };
            result = merge_status(result, answer.set(edge, state, INOUT));
            if result == Status::Broken {
                return result;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::AnswerModel;
    use crate::board::{DOWN, RIGHT};

    #[test]
    fn a_pocket_with_one_opening_is_sealed() {
        // 左上のマスの下を × にすると、右の辺はふちと × に囲まれた出入り口 1 本になる。
        let board = Board::new(4, 4, vec![0; 16]).unwrap();
        let mut model = AnswerModel::new(&board);
        model
            .set(&board, board.incident(0)[DOWN], EdgeState::Bar)
            .unwrap();
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(inout(&mut answer), Status::Advanced);
        assert!(model.is_bar(board.incident(0)[RIGHT]));
    }

    #[test]
    fn two_whites_on_a_diagonal_tie_distant_corners() {
        // 斜めに並ぶ白丸 2 つ。(1,1) と (2,2) の白丸は、格子点 (1,1)-(2,2)-(3,3) を
        // 逆・逆でつなぐので、(1,1) と (3,3) は同じ側になる。これだけでは辺は
        // 決まらないが、矛盾もしない。
        let mut cells = vec![0; 25];
        cells[6] = WHITE;
        cells[12] = WHITE;
        let board = Board::new(5, 5, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(inout(&mut answer), Status::Stopped);
    }

    #[test]
    fn a_white_on_the_border_goes_along_it() {
        // 上のふちの白丸: 左上と右上の角は外。対角が逆なので下の 2 つの角は内。
        // 下の辺は内どうしの境目なので ×、左右の辺は外と内の境目なので線。
        let mut cells = vec![0; 16];
        cells[1] = WHITE;
        let board = Board::new(4, 4, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(inout(&mut answer), Status::Advanced);
        assert!(model.is_bar(board.incident(1)[DOWN]));
        assert!(model.is_line_at(&board, 1, RIGHT));
    }

    #[test]
    fn a_wrong_parity_is_broken() {
        // 上のふちの白丸の下に線を引くと、内外が食い違う。
        let mut cells = vec![0; 16];
        cells[1] = WHITE;
        let board = Board::new(4, 4, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        model
            .set(&board, board.incident(1)[DOWN], EdgeState::Line)
            .unwrap();
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(inout(&mut answer), Status::Broken);
    }
}
