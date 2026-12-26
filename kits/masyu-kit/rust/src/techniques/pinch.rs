//! くびれ。
//!
//! 2 つのマスを取り除くと丸や線が 2 つのかたまりに分かれるなら、ループは
//! 行きと帰りでその 2 マスを 1 回ずつ通る。それぞれのマスでは、片方のかたまりへ
//! 線が 1 本、もう片方のかたまりへ線が 1 本。ほかの向き(相手のマスや、
//! 丸も線もない行き止まり)へは線が出ない。
//!
//! 「通路」の 2 本だけの通り道を、辺ではなくマスで見たもの。出入り口が
//! 2 マス分しかない部屋に丸があれば、その 2 マスはどちらも使う。
//!
//! 候補は壁(× と盤面のふち)のつながりから探す。2 マスを通って壁から壁へ
//! 抜ける閉じた線が引けるときだけ、そこで分かれる可能性がある。
use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::EdgeState;
use crate::board::NO_EDGE;
use crate::reasons::PINCH;
use crate::status::Status;
use crate::techniques::inout::cell_corners;
use crate::techniques::passage::{required_cells, walls};

/// 1 つの壁の組について調べるマスの上限。長い廊下で組み合わせが増えすぎないようにする。
const GROUP_LIMIT: usize = 12;

struct Link {
    key: (usize, usize),
    cell: usize,
    /// 抜けるときに使う 2 つの格子点(壁の番号の小さい側、大きい側)。
    points: (usize, usize),
}

pub fn pinch(answer: &mut AnswerMethods<'_>) -> Status {
    if answer.answer.loop_closed {
        return Status::Stopped;
    }
    let board = answer.board;
    let required = required_cells(answer);
    let total = required.iter().filter(|&&r| r).count();
    if total < 2 {
        return Status::Stopped;
    }

    let mut walls = walls(answer);
    let mut links: Vec<Link> = Vec::new();
    for cell in 0..board.cell_count() {
        let open = board
            .incident(cell)
            .iter()
            .filter(|&&e| e != NO_EDGE && !answer.answer.is_bar(e))
            .count();
        if open < 2 {
            continue;
        }
        let corners = cell_corners(board, cell);
        let comps = corners.map(|c| walls.find(c));
        for i in 0..4 {
            for j in i + 1..4 {
                if comps[i] == comps[j] {
                    continue;
                }
                let (key, points) = if comps[i] < comps[j] {
                    ((comps[i], comps[j]), (corners[i], corners[j]))
                } else {
                    ((comps[j], comps[i]), (corners[j], corners[i]))
                };
                links.push(Link { key, cell, points });
            }
        }
    }
    links.sort_unstable_by_key(|l| (l.key, l.cell));

    let mut tested: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    let mut label = vec![u32::MAX; board.cell_count()];
    let mut removed = vec![false; board.cell_count()];
    let mut start = 0;
    while start < links.len() {
        let mut end = start + 1;
        while end < links.len() && links[end].key == links[start].key {
            end += 1;
        }
        let whole = &links[start..end];
        start = end;
        if whole.first().map(|l| l.cell) == whole.last().map(|l| l.cell) {
            continue; // マスが 1 つだけ。
        }
        // この壁の組を抜けるマスをぜんぶ除いても丸と線が分かれないなら、どの 2 マスでも分かれない。
        for link in whole {
            removed[link.cell] = true;
        }
        let worth = may_split(answer, &required, &removed, &mut label);
        for link in whole {
            removed[link.cell] = false;
        }
        if !worth {
            continue;
        }
        let group = &whole[..whole.len().min(GROUP_LIMIT)];
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                // 同じマス、または同じ 2 点を通る組(隣どうしのマスが境目をまたぐだけ)は何も囲まない。
                if a.cell == b.cell || a.points == b.points {
                    continue;
                }
                let pair = (a.cell, b.cell);
                if !tested.insert(pair) {
                    continue;
                }
                let status = split(answer, &required, total, pair.0, pair.1, &mut label);
                if status != Status::Stopped {
                    return status;
                }
            }
        }
    }
    Status::Stopped
}

/// removed のマスをぜんぶ除いたとき、丸と線が 2 か所以上に分かれるか
/// (除いたマスそのものにある丸や線も 1 か所と数える)。
fn may_split(
    answer: &AnswerMethods<'_>,
    required: &[bool],
    removed: &[bool],
    label: &mut [u32],
) -> bool {
    let board = answer.board;
    let n = board.cell_count();
    let mut places = (0..n).filter(|&c| removed[c] && required[c]).count();
    if places >= 2 {
        return true;
    }
    label.fill(u32::MAX);
    let mut stack: Vec<usize> = Vec::new();
    for from in 0..n {
        if !required[from] || removed[from] || label[from] != u32::MAX {
            continue;
        }
        places += 1;
        if places >= 2 {
            return true;
        }
        label[from] = 0;
        stack.push(from);
        while let Some(cell) = stack.pop() {
            for dir in 0..4 {
                let edge = board.incident(cell)[dir];
                if edge == NO_EDGE || answer.answer.is_bar(edge) {
                    continue;
                }
                let next = board.neighbour(cell, dir);
                if removed[next] || label[next] != u32::MAX {
                    continue;
                }
                label[next] = 0;
                stack.push(next);
            }
        }
    }
    false
}

/// u と v を取り除いて分かれるなら、両方のマスの通り方を決める。
fn split(
    answer: &mut AnswerMethods<'_>,
    required: &[bool],
    total: usize,
    u: usize,
    v: usize,
    label: &mut [u32],
) -> Status {
    let board = answer.board;
    let n = board.cell_count();
    let rest = total - usize::from(required[u]) - usize::from(required[v]);
    if rest < 2 {
        return Status::Stopped;
    }
    let Some(first) = (0..n).find(|&c| required[c] && c != u && c != v) else {
        return Status::Stopped;
    };
    label.fill(u32::MAX);
    let mut stack: Vec<usize> = Vec::new();
    let mut flood = |from: usize, id: u32, label: &mut [u32]| -> usize {
        let mut count = 0;
        label[from] = id;
        stack.push(from);
        while let Some(cell) = stack.pop() {
            if required[cell] {
                count += 1;
            }
            for dir in 0..4 {
                let edge = board.incident(cell)[dir];
                if edge == NO_EDGE || answer.answer.is_bar(edge) {
                    continue;
                }
                let next = board.neighbour(cell, dir);
                if next == u || next == v || label[next] != u32::MAX {
                    continue;
                }
                label[next] = id;
                stack.push(next);
            }
        }
        count
    };
    if flood(first, 0, label) == rest {
        return Status::Stopped;
    }
    // 分かれた。丸と線のあるかたまりは 2 つちょうどでなければならない。
    let mut groups = 1;
    for c in 0..n {
        if required[c] && c != u && c != v && label[c] == u32::MAX {
            flood(c, groups, label);
            groups += 1;
        }
    }
    if groups > 2 {
        return Status::Broken;
    }

    let mut forced: Vec<(usize, EdgeState)> = Vec::new();
    for w in [u, v] {
        let mut sides: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for dir in 0..4 {
            let edge = board.incident(w)[dir];
            if edge == NO_EDGE || answer.answer.is_bar(edge) {
                continue;
            }
            let next = board.neighbour(w, dir);
            match label[next] {
                0 if next != u && next != v => sides[0].push(edge),
                1 if next != u && next != v => sides[1].push(edge),
                _ => forced.push((edge, EdgeState::Bar)),
            }
        }
        for side in &sides {
            let lines = side.iter().filter(|&&e| answer.answer.is_line(e)).count();
            match (lines, side.len()) {
                (0, 0) => return Status::Broken,
                (0, 1) => forced.push((side[0], EdgeState::Line)),
                (0, _) => {}
                (1, _) => {
                    for &e in side {
                        if answer.answer.is_unknown(e) {
                            forced.push((e, EdgeState::Bar));
                        }
                    }
                }
                _ => return Status::Broken,
            }
        }
    }
    let mut result = Status::Stopped;
    for (edge, state) in forced {
        result = merge_status(result, answer.set(edge, state, PINCH));
        if result == Status::Broken {
            return result;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::AnswerModel;
    use crate::board::{Board, DOWN, RIGHT, UP, WHITE};

    fn bar(board: &Board, model: &mut AnswerModel, cell: usize, dir: usize) {
        model
            .set(board, board.incident(cell)[dir], EdgeState::Bar)
            .unwrap();
    }

    /// 何も決まらなくなるまで回す。
    fn settle(board: &Board, model: &mut AnswerModel) -> Status {
        loop {
            let mut answer = AnswerMethods::new(board, model, None);
            match pinch(&mut answer) {
                Status::Advanced => continue,
                other => return other,
            }
        }
    }

    #[test]
    fn a_room_with_two_door_cells_uses_both() {
        // 6x4。x=2 と x=3 のあいだの壁は、いちばん上と下の行だけ開いている。
        // (2,0) と (2,3) を除くと左右の丸が分かれるので、どちらのマスも通る。
        // それぞれ右へ出る辺は 1 本だけなので線。
        let mut cells = vec![0; 24];
        cells[6] = WHITE; // (0,1)
        cells[11] = WHITE; // (5,1)
        let board = Board::new(6, 4, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        bar(&board, &mut model, 8, RIGHT); // (2,1)-(3,1)
        bar(&board, &mut model, 14, RIGHT); // (2,2)-(3,2)
        assert_eq!(settle(&board, &mut model), Status::Stopped);
        assert!(model.is_line_at(&board, 2, RIGHT));
        assert!(model.is_line_at(&board, 20, RIGHT));
    }

    #[test]
    fn a_door_cell_takes_one_line_from_each_side() {
        // 5x5。まんなかの行 y=2 を、(1,2) と (3,2) だけ上下に通れる壁にする。
        // 上にも下にも丸があるので、ループは (1,2) と (3,2) を上から下へ抜ける。
        // どちらも上下の辺が線、左右の辺(行き止まりの (0,2)・相手側の (2,2))は ×。
        let mut cells = vec![0; 25];
        cells[2] = WHITE; // (2,0)
        cells[22] = WHITE; // (2,4)
        let board = Board::new(5, 5, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        for x in [0, 2, 4] {
            bar(&board, &mut model, 10 + x, UP);
            bar(&board, &mut model, 10 + x, DOWN);
        }
        assert_eq!(settle(&board, &mut model), Status::Stopped);
        for cell in [11, 13] {
            assert!(model.is_line_at(&board, cell, UP));
            assert!(model.is_line_at(&board, cell, DOWN));
            assert!(model.is_bar(board.incident(cell)[RIGHT]));
        }
    }

    #[test]
    fn three_separated_groups_are_broken() {
        // 3x5。まんなかの列の (1,0) (1,2) (1,4) は左右に出られず、左右をつなぐのは
        // (1,1) と (1,3) だけ。その 2 マスを除くと、左の丸・右の丸・(1,2) の丸の
        // 3 つに分かれる。2 本の線では 3 つを回れないので矛盾。
        let mut cells = vec![0; 15];
        cells[3] = WHITE; // (0,1)
        cells[5] = WHITE; // (2,1)
        cells[7] = WHITE; // (1,2)
        let board = Board::new(3, 5, cells).unwrap();
        let mut model = AnswerModel::new(&board);
        for cell in [1, 7, 13] {
            bar(&board, &mut model, cell, RIGHT);
            bar(&board, &mut model, cell - 1, RIGHT);
        }
        let mut answer = AnswerMethods::new(&board, &mut model, None);
        let required = required_cells(&answer);
        let mut label = vec![u32::MAX; board.cell_count()];
        assert_eq!(
            split(&mut answer, &required, 3, 4, 10, &mut label),
            Status::Broken
        );
    }
}
