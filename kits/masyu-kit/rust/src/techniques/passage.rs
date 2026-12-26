//! 通路。
//!
//! ループは 1 本の輪なので、丸と線のあるマスはぜんぶ「行って戻れる」場所に
//! なければならない。× と盤面のふちを壁とみて、通れる辺のつながりを調べる。
//!
//! - **1 マス幅の出入り口**: あるマスを通らないと行けない場所には、線は入れない
//!   (入ったら同じマスを通って戻るしかない)。丸と線がぜんぶ乗る
//!   「輪になれるかたまり」の外の辺は ×。丸や線がそのかたまりに収まらなければ矛盾。
//! - **2 本だけの通り道**: 壁と壁のあいだを抜ける辺が 2 本(以上)しかなく、
//!   その両側に丸か線があるなら、ループは行きと帰りでそこを通る。ぜんぶ線。
//!   片側にしか丸や線がなくても、通り道の辺は「ぜんぶ線」か「ぜんぶ ×」で
//!   そろうので、1 本が線ならほかも線、1 本が × ならほかも ×。
use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::EdgeState;
use crate::board::NO_EDGE;
use crate::reasons::PASSAGE;
use crate::status::Status;
use crate::techniques::inout::{edge_corners, join_border};

/// 素朴な Union-Find(壁でつながる格子点)。
pub(crate) struct Uf(Vec<u32>);

impl Uf {
    pub(crate) fn find(&mut self, node: usize) -> usize {
        let mut root = node;
        while self.0[root] as usize != root {
            root = self.0[root] as usize;
        }
        let mut cur = node;
        while self.0[cur] as usize != cur {
            let next = self.0[cur] as usize;
            self.0[cur] = root as u32;
            cur = next;
        }
        root
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[ra] = rb as u32;
        }
    }
}

pub fn passage(answer: &mut AnswerMethods<'_>) -> Status {
    if answer.answer.loop_closed {
        return Status::Stopped;
    }
    let first = blocks(answer);
    if first != Status::Stopped {
        return first;
    }
    two_way(answer)
}

/// × と盤面のふちを壁とみて、壁でつながる格子点をまとめる。
pub(crate) fn walls(answer: &AnswerMethods<'_>) -> Uf {
    let board = answer.board;
    let mut walls = Uf((0..((board.cols + 1) * (board.rows + 1)) as u32).collect());
    join_border(board, |a, b| walls.union(a, b));
    for edge in 0..board.edge_count() {
        if answer.answer.is_bar(edge) {
            let (p, q) = edge_corners(board, edge);
            walls.union(p, q);
        }
    }
    walls
}

/// 丸と線のあるマス。
pub(crate) fn required_cells(answer: &AnswerMethods<'_>) -> Vec<bool> {
    let board = answer.board;
    (0..board.cell_count())
        .map(|cell| board.is_pearl(cell) || answer.answer.line_count(cell) > 0)
        .collect()
}

/// 輪になれるかたまり(2 連結成分)。丸と線がぜんぶ乗るかたまりの外は ×。
fn blocks(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    let cell_count = board.cell_count();
    let required = required_cells(answer);
    let total = required.iter().filter(|&&r| r).count();
    let Some(start) = required.iter().position(|&r| r) else {
        return Status::Stopped;
    };

    const NONE: u32 = u32::MAX;
    let mut disc = vec![NONE; cell_count];
    let mut low = vec![0u32; cell_count];
    let mut timer = 0u32;
    // (マス, 入ってきた辺, 次に見る向き)
    let mut stack: Vec<(usize, usize, usize)> = vec![(start, NO_EDGE, 0)];
    let mut edge_stack: Vec<usize> = Vec::new();
    disc[start] = timer;
    low[start] = timer;
    timer += 1;

    // かたまりごとの辺。丸と線をぜんぶ含むものだけ残す。
    let mut stamp = vec![usize::MAX; cell_count];
    let mut block_id = 0usize;
    let mut keep: Option<Vec<usize>> = None;
    let mut full_blocks = 0;

    while let Some(&mut (cell, from, ref mut dir)) = stack.last_mut() {
        if *dir < 4 {
            let d = *dir;
            *dir += 1;
            let edge = board.incident(cell)[d];
            if edge == NO_EDGE || edge == from || answer.answer.is_bar(edge) {
                continue;
            }
            let next = board.neighbour(cell, d);
            if disc[next] == NONE {
                edge_stack.push(edge);
                disc[next] = timer;
                low[next] = timer;
                timer += 1;
                stack.push((next, edge, 0));
            } else if disc[next] < disc[cell] {
                edge_stack.push(edge);
                low[cell] = low[cell].min(disc[next]);
            }
            continue;
        }
        stack.pop();
        let Some(&(parent, _, _)) = stack.last() else {
            break;
        };
        low[parent] = low[parent].min(low[cell]);
        if low[cell] >= disc[parent] {
            // parent を切り口とするかたまりが 1 つ確定した。
            let mut edges = Vec::new();
            let mut count = 0;
            while let Some(edge) = edge_stack.pop() {
                edges.push(edge);
                for c in board.edge_cells(edge) {
                    if stamp[c] != block_id {
                        stamp[c] = block_id;
                        if required[c] {
                            count += 1;
                        }
                    }
                }
                if edge == from {
                    break;
                }
            }
            block_id += 1;
            if count == total {
                full_blocks += 1;
                keep = Some(edges);
            }
        }
    }

    // 届かない丸や線がある。
    if (0..cell_count).any(|c| required[c] && disc[c] == NONE) {
        return Status::Broken;
    }
    let Some(keep) = keep else {
        return Status::Broken;
    };
    if full_blocks > 1 {
        // 丸が 1 つだけで、それが切り口のとき。どちらのかたまりとも言えない。
        return Status::Stopped;
    }
    if keep.len() < 4 {
        return Status::Broken; // 輪になれない。
    }
    let mut inside = vec![false; board.edge_count()];
    for edge in keep {
        inside[edge] = true;
    }
    let mut result = Status::Stopped;
    for (edge, &keep) in inside.iter().enumerate() {
        if !keep && !answer.answer.is_bar(edge) {
            result = merge_status(result, answer.set(edge, EdgeState::Bar, PASSAGE));
            if result == Status::Broken {
                return result;
            }
        }
    }
    result
}

/// 壁と壁のあいだを抜ける辺の組。
fn two_way(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    let mut walls = walls(answer);
    // (壁の組, 辺)。同じ壁の組をまたぐ辺どうしが 1 つの通り道になる。
    let mut keyed: Vec<((usize, usize), usize)> = Vec::new();
    for edge in 0..board.edge_count() {
        if answer.answer.is_bar(edge) {
            continue;
        }
        let (p, q) = edge_corners(board, edge);
        let (a, b) = (walls.find(p), walls.find(q));
        if a != b {
            keyed.push(((a.min(b), a.max(b)), edge));
        }
    }
    keyed.sort_unstable();

    let required = required_cells(answer);
    let mut forced: Vec<(usize, EdgeState)> = Vec::new();
    let mut i = 0;
    while i < keyed.len() {
        let mut j = i + 1;
        while j < keyed.len() && keyed[j].0 == keyed[i].0 {
            j += 1;
        }
        let group: Vec<usize> = keyed[i..j].iter().map(|&(_, e)| e).collect();
        i = j;
        if group.len() < 2 || group.iter().all(|&e| !answer.answer.is_unknown(e)) {
            continue;
        }
        let any_line = group.iter().any(|&e| answer.answer.is_line(e));
        if any_line || separates(answer, &group, &required) {
            for &edge in &group {
                if answer.answer.is_unknown(edge) {
                    forced.push((edge, EdgeState::Line));
                }
            }
        }
    }

    let mut result = Status::Stopped;
    for (edge, state) in forced {
        result = merge_status(result, answer.set(edge, state, PASSAGE));
        if result == Status::Broken {
            return result;
        }
    }
    result
}

/// 通り道の辺を除くと、丸や線が 2 つ以上のかたまりに分かれるか。
fn separates(answer: &AnswerMethods<'_>, group: &[usize], required: &[bool]) -> bool {
    let board = answer.board;
    let Some(start) = required.iter().position(|&r| r) else {
        return false;
    };
    let mut seen = vec![false; board.cell_count()];
    let mut stack = vec![start];
    seen[start] = true;
    while let Some(cell) = stack.pop() {
        for dir in 0..4 {
            let edge = board.incident(cell)[dir];
            if edge == NO_EDGE || answer.answer.is_bar(edge) || group.contains(&edge) {
                continue;
            }
            let next = board.neighbour(cell, dir);
            if !seen[next] {
                seen[next] = true;
                stack.push(next);
            }
        }
    }
    (0..board.cell_count()).any(|c| required[c] && !seen[c])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::AnswerModel;
    use crate::board::{Board, DOWN, RIGHT, WHITE};

    fn bar(board: &Board, model: &mut AnswerModel, cell: usize, dir: usize) {
        model
            .set(board, board.incident(cell)[dir], EdgeState::Bar)
            .unwrap();
    }

    #[test]
    fn a_one_cell_wide_neck_cannot_be_entered() {
        // 5x3。右の 2 列(x=3,4)へは、まんなかの行のマス (2,1) を通らないと行けない。
        // 丸は左にしかないので、右の 2 列には入れない。
        let mut cells = vec![0; 15];
        cells[5] = WHITE; // (0,1)
        let board = Board::new(5, 3, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        bar(&board, &mut model, 2, RIGHT); // (2,0)-(3,0)
        bar(&board, &mut model, 12, RIGHT); // (2,2)-(3,2)
        bar(&board, &mut model, 2, DOWN); // (2,0)-(2,1)
        bar(&board, &mut model, 7, DOWN); // (2,1)-(2,2)
        bar(&board, &mut model, 6, RIGHT); // (1,1)-(2,1)
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(passage(&mut answer), Status::Advanced);
        assert!(model.is_bar(board.incident(7)[RIGHT]));
        assert!(model.is_bar(board.incident(3)[RIGHT]));
    }

    #[test]
    fn two_openings_between_pearls_are_both_used() {
        // 4x4 を x=1 と x=2 のあいだで仕切り、上下の 2 本だけ開けておく。
        // 丸が両側にあるので、開いている 2 本はどちらも線。
        let mut cells = vec![0; 16];
        cells[4] = WHITE; // (0,1)
        cells[7] = WHITE; // (3,1)
        let board = Board::new(4, 4, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        bar(&board, &mut model, 5, RIGHT);
        bar(&board, &mut model, 9, RIGHT);
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(passage(&mut answer), Status::Advanced);
        assert!(model.is_line_at(&board, 1, RIGHT));
        assert!(model.is_line_at(&board, 13, RIGHT));
    }

    #[test]
    fn pearls_on_both_sides_of_a_neck_are_broken() {
        // 1 マス幅の出入り口の両側に丸がある。輪にできない。
        let mut cells = vec![0; 15];
        cells[5] = WHITE;
        cells[9] = WHITE; // (4,1)
        let board = Board::new(5, 3, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        bar(&board, &mut model, 2, RIGHT);
        bar(&board, &mut model, 12, RIGHT);
        bar(&board, &mut model, 2, DOWN);
        bar(&board, &mut model, 7, DOWN);
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(passage(&mut answer), Status::Broken);
    }
}
