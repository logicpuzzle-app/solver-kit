//! 黒のナナメ連なり(アース・ループ)の管理。
//!
//! 黒マスどうしをナナメ隣でつなぎ、外周に触れる黒は「外周」という 1 つの点につなぐ。
//! 黒がタテヨコに隣り合わないかぎり、**白が 1 つにつながれることと、このグラフに
//! 閉路がないことは同じ**(閉路 1 つごとに、黒でないマスの島が 1 つ増える)。
//! 外周に 2 か所で届く連なり(二重アース)も、外周の点を通る閉路として同じ形で出る。
//!
//! 部屋の置き方の探索では黒を足したり戻したりするので、経路圧縮なしの union-find に
//! 取り消しの記録を付けてある。

use crate::answer_model::AnswerModel;
use crate::board::Board;

pub struct Earth {
    parent: Vec<u32>,
    rank: Vec<u8>,
    /// 取り消し用。(子にした根, 親にした根, 親の rank を上げたか)
    log: Vec<(u32, u32, bool)>,
    border: usize,
}

impl Earth {
    pub(crate) fn empty(board: &Board) -> Self {
        let count = board.cell_count();
        Self {
            parent: (0..=count as u32).collect(),
            rank: vec![0; count + 1],
            log: Vec::new(),
            border: count,
        }
    }

    /// いまの確定黒で作る。すでに閉路があれば `None`(分断禁に違反している)。
    pub fn build(board: &Board, answer: &AnswerModel) -> Option<Self> {
        let mut earth = Self::empty(board);
        let count = board.cell_count();
        // 行優先で足すため、すでに置いた黒は添字の小さいものに限られる。
        for index in 0..count {
            if !answer.is_black(index) {
                continue;
            }
            if !earth.add_black(board, index, |other| {
                other < index && answer.is_black(other)
            }) {
                return None;
            }
        }
        earth.log.clear();
        Some(earth)
    }

    /// マス(黒)の属する連なりの代表。外周につながっていれば [`Earth::border_root`] と同じ。
    pub fn root(&self, index: usize) -> usize {
        self.find(index)
    }

    pub fn border_root(&self) -> usize {
        self.find(self.border)
    }

    fn find(&self, mut node: usize) -> usize {
        while self.parent[node] as usize != node {
            node = self.parent[node] as usize;
        }
        node
    }

    /// `index` を黒にしたときにつながる相手の根。閉路ができるなら `None`。
    fn joins(
        &self,
        board: &Board,
        index: usize,
        is_black: impl Fn(usize) -> bool,
    ) -> Option<([usize; 5], usize)> {
        let mut roots = [usize::MAX; 5];
        let mut len = 0;
        match board.border_arcs(index) {
            0 => {}
            1 => {
                roots[0] = self.find(self.border);
                len = 1;
            }
            _ => return None,
        }
        for &other in board.diagonals(index) {
            if !is_black(other) {
                continue;
            }
            let root = self.find(other);
            if roots[..len].contains(&root) {
                return None;
            }
            roots[len] = root;
            len += 1;
        }
        Some((roots, len))
    }

    /// `index` を黒にすると閉路(ループ・二重アース)ができるか。
    pub fn would_cycle(
        &self,
        board: &Board,
        index: usize,
        is_black: impl Fn(usize) -> bool,
    ) -> bool {
        self.joins(board, index, is_black).is_none()
    }

    /// `index` を黒として足す。閉路ができるなら何も変えずに偽を返す。
    /// `is_black` は `index` 以外の黒(確定黒と、探索で先に置いた黒)を答える。
    pub fn add_black(
        &mut self,
        board: &Board,
        index: usize,
        is_black: impl Fn(usize) -> bool,
    ) -> bool {
        let Some((roots, len)) = self.joins(board, index, is_black) else {
            return false;
        };
        for &root in &roots[..len] {
            let mine = self.find(index);
            self.union_roots(mine, root);
        }
        true
    }

    fn union_roots(&mut self, a: usize, b: usize) {
        let (child, parent) = if self.rank[a] < self.rank[b] {
            (a, b)
        } else {
            (b, a)
        };
        let bumped = self.rank[child] == self.rank[parent];
        if bumped {
            self.rank[parent] += 1;
        }
        self.parent[child] = parent as u32;
        self.log.push((child as u32, parent as u32, bumped));
    }

    pub fn mark(&self) -> usize {
        self.log.len()
    }

    pub fn undo_to(&mut self, mark: usize) {
        while self.log.len() > mark {
            let (child, parent, bumped) = self.log.pop().unwrap();
            self.parent[child as usize] = child;
            if bumped {
                self.rank[parent as usize] -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::CellState;

    fn open_board(cols: i32, rows: i32) -> Board {
        Board::new(
            cols,
            rows,
            vec![false; (rows * (cols - 1)) as usize],
            vec![false; ((rows - 1) * cols) as usize],
            vec![None],
        )
        .unwrap()
    }

    /// 角を切り取る 2 マス(どちらも外周に触れる)は二重アース。
    #[test]
    fn two_border_blacks_on_a_diagonal_close_a_cycle() {
        let board = open_board(3, 3);
        let mut answer = AnswerModel::new(&board);
        answer.set(board.index(1, 0), CellState::Black).unwrap();
        let earth = Earth::build(&board, &answer).unwrap();
        assert!(earth.would_cycle(&board, board.index(0, 1), |i| answer.is_black(i)));
        assert!(!earth.would_cycle(&board, board.index(1, 2), |i| answer.is_black(i)));
    }

    /// 中空のひし形(ループ)は最後の 1 マスで閉じる。
    #[test]
    fn a_diamond_closes_on_its_last_cell() {
        let board = open_board(5, 5);
        let mut answer = AnswerModel::new(&board);
        for (x, y) in [(2, 1), (1, 2), (3, 2)] {
            answer.set(board.index(x, y), CellState::Black).unwrap();
        }
        let mut earth = Earth::build(&board, &answer).unwrap();
        let last = board.index(2, 3);
        assert!(earth.would_cycle(&board, last, |i| answer.is_black(i)));
        // 足して戻しても元の判定に戻る。
        let mark = earth.mark();
        let free = board.index(0, 0);
        assert!(earth.add_black(&board, free, |i| answer.is_black(i)));
        earth.undo_to(mark);
        assert!(earth.would_cycle(&board, last, |i| answer.is_black(i)));
    }

    /// すでに閉路のある盤面は作れない。
    #[test]
    fn an_existing_cycle_is_rejected() {
        let board = open_board(3, 3);
        let mut answer = AnswerModel::new(&board);
        answer.set(board.index(1, 0), CellState::Black).unwrap();
        answer.set(board.index(0, 1), CellState::Black).unwrap();
        assert!(Earth::build(&board, &answer).is_none());
    }

    /// 幅 1 の盤面では、途中の黒 1 マスが両側を切り離す。
    #[test]
    fn a_black_inside_a_one_wide_board_splits_it() {
        let board = open_board(3, 1);
        let answer = AnswerModel::new(&board);
        let earth = Earth::build(&board, &answer).unwrap();
        assert!(earth.would_cycle(&board, 1, |_| false));
        assert!(!earth.would_cycle(&board, 0, |_| false));
    }
}
