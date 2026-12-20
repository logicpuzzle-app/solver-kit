//! 手筋つきの探索。答えの数を数える(一意性の判定用)。
//!
//! `search.rs` の全探索は伝播が弱く、大部屋のある問題では 2,000 万ノードでも終わらない。
//! こちらは 1 マス決めるたびに基本手筋と部屋の置き方(大部屋・部屋の外まで)を回すので、
//! 枝がずっと少ない。見つけた答えは `solution.rs` で独立に検証する。
//!
//! **答えが 2 つ見つかれば、それは手筋の正しさに依らない証明になる。**
//! 「1 つしかない」「1 つもない」は手筋が健全であることに依る。

use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::search::SearchResult;
use crate::status::Status;
use crate::techniques::cases::settle_deep;

pub fn count_guided(board: &Board, limit: usize, max_nodes: u64) -> SearchResult {
    let mut result = SearchResult {
        solutions: Vec::new(),
        aborted: false,
        nodes: 0,
    };
    let mut answer = AnswerModel::new(board);
    descend(board, &mut answer, limit, max_nodes, &mut result);
    result
}

/// 決まっているマスにいちばん多く囲まれた未確定マス。伝播が進みやすい。
fn pick(board: &Board, answer: &AnswerModel) -> Option<usize> {
    (0..board.cell_count())
        .filter(|&index| answer.is_unknown(index))
        .max_by_key(|&index| {
            let near = board
                .neighbours(index)
                .iter()
                .filter(|&&next| !answer.is_unknown(next))
                .count();
            let edge = 4 - board.neighbours(index).len();
            (near + edge, std::cmp::Reverse(index))
        })
}

fn descend(
    board: &Board,
    answer: &mut AnswerModel,
    limit: usize,
    max_nodes: u64,
    result: &mut SearchResult,
) {
    result.nodes += 1;
    if result.nodes > max_nodes {
        result.aborted = true;
        return;
    }
    if settle_deep(board, answer) == Status::Broken {
        return;
    }
    let Some(index) = pick(board, answer) else {
        result.solutions.push(answer.clone());
        return;
    };
    for state in [CellState::Black, CellState::White] {
        let mut next = answer.clone_for_trial();
        if next.set(index, state).is_err() {
            continue;
        }
        descend(board, &mut next, limit, max_nodes, result);
        if result.solutions.len() >= limit || result.aborted {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cspuz_fixture_has_one_answer() {
        let board =
            crate::puzzlink::decode_url("https://puzz.link/p?heyawake/6/6/aa66aapv0fu0g2i3k")
                .unwrap();
        let found = count_guided(&board, 2, 10_000);
        assert_eq!(found.solutions.len(), 1);
        assert!(!found.aborted);
    }

    /// 数字のない 2×1 は、全部白・左だけ黒・右だけ黒の 3 通り。2 つで止める。
    #[test]
    fn an_empty_board_has_several_answers() {
        let board = Board::new(2, 1, vec![false], vec![], vec![None]).unwrap();
        let found = count_guided(&board, 2, 10_000);
        assert_eq!(found.solutions.len(), 2);
    }
}
