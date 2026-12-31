//! 格子点の勘定(大域)。解き手のあいだで「格子点理論」と呼ばれる数え方。
//!
//! マスの角の点(格子点。外周を含む)を、まわりの白マスで数える。盤面の外はかべとみなす。
//!
//! - かべの 2x2 は禁止なので、内側の格子点はどれも少なくとも 1 つのシマに触れる
//! - n マスのシマが触れる格子点は 2n+2 個。白の 2x2 を 1 つ含むごとに 1 個減る
//!   (かべは 1 つながりなので、シマに穴は開かない)
//! - 別々のシマが 1 つの格子点を分け合うのは、斜めに接するときだけ
//!
//! シマごとの格子点の数を足し合わせると、次の等式になる。
//!
//! ```text
//! (白の 2x2 の数) + (外周の格子点のうち白マスに触れる点の数) + (別々のシマが斜めに接する点の数)
//!     = 2 x (数字の和) + 2 x (数字の個数) - (横 - 1) x (縦 - 1)
//! ```
//!
//! 右辺は問題から決まる定数(余裕)。左辺の 3 つはどれも 1 つの格子点のまわり(最大 4 マス)
//! だけで決まる「損」で、**損の合計がちょうど余裕に等しい**。
//!
//! いま確定しているマスから各格子点の損の下限・上限を出し、あるマスを片方の色にすると
//! 下限の合計が余裕を超える(または上限の合計が余裕に届かなくなる)なら、そのマスは逆の色。
//! 余裕が残っていなければ、外周のマスはかべ、白の 2x2 は作れない、斜めに接する形も作れない。
//!
//! 等式が成り立たないのは、1 つのシマが外周のマスを全部含んでかべを囲む場合だけ
//! (数字が外周のマスの数以上のとき)。その盤面と、数字が伏せられた盤面(`?`)では使わない。

use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::{Board, NO_CLUE, UNKNOWN_CLUE};
use crate::reasons::{LATTICE_SHORT, LATTICE_TIGHT};
use crate::status::Status;

/// 格子点のまわりのマスの状態。盤面の外はかべ。
const BLACK: u8 = 0;
const WHITE: u8 = 1;
const UNKNOWN: u8 = 2;

/// 問題から決まる損の合計(余裕)。この数え方が使えない盤面では `None`。
pub fn slack(board: &Board) -> Option<i32> {
    let mut sum = 0i64;
    let mut count = 0i64;
    let mut largest = 0i64;
    for &clue in &board.clues {
        if clue == UNKNOWN_CLUE {
            return None;
        }
        if clue != NO_CLUE {
            sum += i64::from(clue);
            count += 1;
            largest = largest.max(i64::from(clue));
        }
    }
    let (cols, rows) = (i64::from(board.cols), i64::from(board.rows));
    // 外周のマスを全部含むシマは、かべを囲んで穴を持てる。そのときだけ等式が崩れる。
    if cols >= 3 && rows >= 3 && largest >= 2 * (cols + rows) - 4 {
        return None;
    }
    i32::try_from(2 * sum + 2 * count - (cols - 1) * (rows - 1)).ok()
}

/// 格子点 (px, py) のまわりの 4 マス。左上・右上・左下・右下の順で、盤面の外は `None`。
fn window(board: &Board, px: i32, py: i32) -> [Option<usize>; 4] {
    let cell = |x: i32, y: i32| board.in_board(x, y).then(|| board.index(x, y));
    [
        cell(px - 1, py - 1),
        cell(px, py - 1),
        cell(px - 1, py),
        cell(px, py),
    ]
}

fn code(answer: &AnswerModel, cell: Option<usize>) -> u8 {
    match cell.map(|index| answer.get(index)) {
        None | Some(CellState::Black) => BLACK,
        Some(CellState::White) => WHITE,
        Some(CellState::Unknown) => UNKNOWN,
    }
}

/// 4 マスが決まったときの損(0 か 1)。内側の格子点で 4 マスともかべなら `None`(2x2 禁止)。
fn loss(white: [bool; 4], interior: bool) -> Option<u8> {
    let whites = white.iter().filter(|&&w| w).count();
    if !interior {
        // 外周の格子点。白マスに触れれば損。
        return Some(u8::from(whites > 0));
    }
    match whites {
        0 => None,
        // 白の 2x2
        4 => Some(1),
        // 斜めに接する(同じシマが斜めに接することはない。かべが分断される)
        2 if (white[0] && white[3]) || (white[1] && white[2]) => Some(1),
        _ => Some(0),
    }
}

/// 未確定マスの置き方をすべて試したときの、損の下限と上限。置き方が 1 つも無ければ `None`。
fn bounds(states: [u8; 4], interior: bool) -> Option<(u8, u8)> {
    let unknown: Vec<usize> = (0..4).filter(|&i| states[i] == UNKNOWN).collect();
    let mut best: Option<(u8, u8)> = None;
    for mask in 0..(1u32 << unknown.len()) {
        let mut white = [false; 4];
        for i in 0..4 {
            white[i] = states[i] == WHITE;
        }
        for (bit, &i) in unknown.iter().enumerate() {
            white[i] = mask & (1 << bit) != 0;
        }
        if let Some(value) = loss(white, interior) {
            best = Some(match best {
                None => (value, value),
                Some((lo, hi)) => (lo.min(value), hi.max(value)),
            });
        }
    }
    best
}

/// 盤面全体の損の下限・上限の合計と、格子点ごとの内訳。
struct Tally {
    /// (W+1) x (H+1) 個。格子点ごとの (下限, 上限)。
    points: Vec<(u8, u8)>,
    low: i32,
    high: i32,
}

fn point_index(board: &Board, px: i32, py: i32) -> usize {
    (py * (board.cols + 1) + px) as usize
}

fn is_interior(board: &Board, px: i32, py: i32) -> bool {
    px > 0 && px < board.cols && py > 0 && py < board.rows
}

/// かべの 2x2 がすでにあれば `None`。
fn tally(board: &Board, answer: &AnswerModel) -> Option<Tally> {
    let mut points = Vec::with_capacity(((board.cols + 1) * (board.rows + 1)) as usize);
    let (mut low, mut high) = (0i32, 0i32);
    for py in 0..=board.rows {
        for px in 0..=board.cols {
            let cells = window(board, px, py);
            let states = cells.map(|cell| code(answer, cell));
            let (lo, hi) = bounds(states, is_interior(board, px, py))?;
            low += i32::from(lo);
            high += i32::from(hi);
            points.push((lo, hi));
        }
    }
    Some(Tally { points, low, high })
}

/// 損の下限の合計と上限の合計。確定した盤面では両方が余裕に等しい。検算用。
pub fn loss_range(board: &Board, answer: &AnswerModel) -> Option<(i32, i32)> {
    tally(board, answer).map(|t| (t.low, t.high))
}

/// マス `index` を `state` にしたとき、損の下限の合計がいくつ増え、上限の合計がいくつ減るか。
/// かべの 2x2 ができる置き方は `None`(それは `pool` の仕事)。
fn change(
    board: &Board,
    answer: &AnswerModel,
    tally: &Tally,
    index: usize,
    state: u8,
) -> Option<(i32, i32)> {
    let (x, y) = board.position(index);
    let (mut up, mut down) = (0i32, 0i32);
    for (px, py) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
        let cells = window(board, px, py);
        let states = cells.map(|cell| {
            if cell == Some(index) {
                state
            } else {
                code(answer, cell)
            }
        });
        let (lo, hi) = bounds(states, is_interior(board, px, py))?;
        let (old_lo, old_hi) = tally.points[point_index(board, px, py)];
        up += i32::from(lo) - i32::from(old_lo);
        down += i32::from(old_hi) - i32::from(hi);
    }
    Some((up, down))
}

/// いまの盤面での損の勘定。シマの形を仮に置いたとき、余裕を超えるかを調べるのに使う。
pub struct LossBudget {
    tally: Tally,
    /// 損をあといくつ増やせるか。
    room: i32,
    /// 調べた格子点の印(呼び出しごとに番号を変えて使い回す)。
    stamp: Vec<u32>,
    round: u32,
}

impl LossBudget {
    /// この数え方が使えない盤面と、すでに破綻している盤面では `None`。
    pub fn new(board: &Board, answer: &AnswerModel) -> Option<Self> {
        let total = slack(board)?;
        let tally = tally(board, answer)?;
        if tally.low > total {
            return None;
        }
        let room = total - tally.low;
        let stamp = vec![0; tally.points.len()];
        Some(Self {
            tally,
            room,
            stamp,
            round: 0,
        })
    }

    /// `cells` のマスを `overlay` の色に置いたとき、損の下限の合計が余裕を超えるか。
    /// `overlay` は置くマスには `Some(白か)` を、ほかのマスには `None` を返す。
    pub fn overflows(
        &mut self,
        board: &Board,
        answer: &AnswerModel,
        cells: &[usize],
        overlay: impl Fn(usize) -> Option<bool>,
    ) -> bool {
        self.round += 1;
        let mut up = 0i32;
        for &index in cells {
            let (x, y) = board.position(index);
            for (px, py) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                let point = point_index(board, px, py);
                if self.stamp[point] == self.round {
                    continue;
                }
                self.stamp[point] = self.round;
                let states = window(board, px, py).map(|cell| match cell.and_then(&overlay) {
                    Some(true) => WHITE,
                    Some(false) => BLACK,
                    None => code(answer, cell),
                });
                let Some((lo, _)) = bounds(states, is_interior(board, px, py)) else {
                    return true; // かべの 2x2 ができる
                };
                up += i32::from(lo) - i32::from(self.tally.points[point].0);
                if up > self.room {
                    return true;
                }
            }
        }
        false
    }
}

/// 1 マスを決めて動く損は、まわりの格子点 4 個ぶんまで。
const MAX_CHANGE: i32 = 4;

pub fn lattice(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    let Some(total) = slack(board) else {
        return Status::Stopped;
    };
    let Some(tally) = tally(board, answer.answer) else {
        return Status::Broken;
    };
    if tally.low > total || tally.high < total {
        return Status::Broken;
    }
    // 損をあといくつ増やせるか / いくつ減らせるか
    let room = total - tally.low;
    let spare = tally.high - total;
    if room >= MAX_CHANGE && spare >= MAX_CHANGE {
        return Status::Stopped;
    }

    let mut decided: Vec<(usize, CellState, &'static str)> = Vec::new();
    for index in 0..board.cell_count() {
        if !answer.answer.is_unknown(index) {
            continue;
        }
        // (その色にできない理由) を色ごとに出す
        let mut ruled_out: [Option<&'static str>; 2] = [None, None];
        for (slot, state) in [BLACK, WHITE].into_iter().enumerate() {
            if let Some((up, down)) = change(board, answer.answer, &tally, index, state) {
                if up > room {
                    ruled_out[slot] = Some(LATTICE_TIGHT);
                } else if down > spare {
                    ruled_out[slot] = Some(LATTICE_SHORT);
                }
            }
        }
        match ruled_out {
            [Some(_), Some(_)] => return Status::Broken,
            [Some(reason), None] => decided.push((index, CellState::White, reason)),
            [None, Some(reason)] => decided.push((index, CellState::Black, reason)),
            [None, None] => {}
        }
    }

    // どの確定も同じ盤面から導いたものなので、まとめて置いてよい。
    let mut result = Status::Stopped;
    for (index, state, reason) in decided {
        result = merge_status(result, answer.set(index, state, reason));
        if result == Status::Broken {
            return result;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solution::validate_solution;

    fn board_with(cols: i32, rows: i32, clues: &[(i32, i32, i32)]) -> Board {
        let mut cells = vec![NO_CLUE; (cols * rows) as usize];
        for &(x, y, clue) in clues {
            cells[(y * cols + x) as usize] = clue;
        }
        Board::new(cols, rows, cells).unwrap()
    }

    #[test]
    fn slack_counts_clues_against_inner_points() {
        // 3x3 の中央に 1: 2*1 + 2*1 - 2*2 = 0
        assert_eq!(slack(&board_with(3, 3, &[(1, 1, 1)])), Some(0));
        // 5x5 に 3 が 2 つ: 2*6 + 2*2 - 16 = 0
        assert_eq!(slack(&board_with(5, 5, &[(1, 1, 3), (3, 3, 3)])), Some(0));
    }

    #[test]
    fn not_used_when_a_clue_is_hidden_or_can_ring_the_board() {
        assert_eq!(slack(&board_with(3, 3, &[(1, 1, UNKNOWN_CLUE)])), None);
        // 3x3 の外周は 8 マス。8 のシマは中央のかべを囲める。
        assert_eq!(slack(&board_with(3, 3, &[(0, 0, 8)])), None);
        assert!(slack(&board_with(3, 3, &[(0, 0, 7)])).is_some());
    }

    #[test]
    fn a_window_knows_its_loss() {
        // 白の 2x2
        assert_eq!(loss([true; 4], true), Some(1));
        // 斜めに接する
        assert_eq!(loss([true, false, false, true], true), Some(1));
        assert_eq!(loss([false, true, true, false], true), Some(1));
        // 並んだ 2 マス、L 字の 3 マスは損なし
        assert_eq!(loss([true, true, false, false], true), Some(0));
        assert_eq!(loss([true, true, true, false], true), Some(0));
        // かべの 2x2 は置けない
        assert_eq!(loss([false; 4], true), None);
        // 外周の点は白マスに触れれば損
        assert_eq!(loss([false, false, true, false], false), Some(1));
        assert_eq!(loss([false; 4], false), Some(0));
    }

    #[test]
    fn no_slack_keeps_the_rim_wall() {
        // 余裕 0。外周のマスを白にすると外周の格子点に触れるので、8 マスともかべ。
        let board = board_with(3, 3, &[(1, 1, 1)]);
        let mut answer = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(lattice(&mut methods), Status::Advanced);
        for index in 0..9 {
            assert_eq!(answer.is_black(index), index != 4, "マス {index}");
        }
    }

    #[test]
    fn no_slack_forbids_a_white_square() {
        // 5x5 に 3 が 2 つで余裕 0。左上の 3 を L 字に置く。
        let board = board_with(5, 5, &[(1, 1, 3), (3, 3, 3)]);
        let mut answer = AnswerModel::new(&board);
        answer.set(board.index(2, 1), CellState::White).unwrap();
        answer.set(board.index(1, 2), CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(lattice(&mut methods), Status::Advanced);
        // (1,1) (2,1) (1,2) が白なので、(2,2) は白の 2x2 になる → かべ
        assert!(answer.is_black(board.index(2, 2)));
        // 外周はすべてかべ
        for x in 0..5 {
            assert!(answer.is_black(board.index(x, 0)));
            assert!(answer.is_black(board.index(x, 4)));
        }
    }

    #[test]
    fn too_much_loss_is_a_contradiction() {
        // 余裕 0 なのに、外周に白がある。
        let board = board_with(3, 3, &[(1, 1, 1)]);
        let mut answer = AnswerModel::new(&board);
        answer.set(0, CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(lattice(&mut methods), Status::Broken);
    }

    /// 乱数で作った正しい盤面すべてで、損の合計が余裕に等しいことを確かめる。
    #[test]
    fn the_identity_holds_on_random_valid_boards() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut checked = 0;
        for round in 0..60_000 {
            let cols = 3 + (round % 4) as i32;
            let rows = 3 + ((round / 4) % 3) as i32;
            let n = (cols * rows) as usize;
            let bits = next();
            let white: Vec<bool> = (0..n).map(|i| bits >> i & 1 == 1).collect();
            // 白のまとまりごとに、最初のマスへ大きさを書く
            let mut clues = vec![NO_CLUE; n];
            let mut seen = vec![false; n];
            let shape = Board::new(cols, rows, vec![NO_CLUE; n]).unwrap();
            for start in 0..n {
                if !white[start] || seen[start] {
                    continue;
                }
                let mut stack = vec![start];
                seen[start] = true;
                let mut size = 0;
                while let Some(cell) = stack.pop() {
                    size += 1;
                    for next_cell in shape.neighbours(cell) {
                        if white[next_cell] && !seen[next_cell] {
                            seen[next_cell] = true;
                            stack.push(next_cell);
                        }
                    }
                }
                clues[start] = size;
            }
            let board = Board::new(cols, rows, clues).unwrap();
            let mut answer = AnswerModel::new(&board);
            for (index, &is_white) in white.iter().enumerate() {
                let state = if is_white {
                    CellState::White
                } else {
                    CellState::Black
                };
                answer.set(index, state).unwrap();
            }
            if !validate_solution(&board, &answer).is_empty() {
                continue;
            }
            let Some(total) = slack(&board) else {
                continue;
            };
            assert_eq!(
                loss_range(&board, &answer),
                Some((total, total)),
                "{cols}x{rows} {white:?}"
            );
            checked += 1;
        }
        assert!(checked > 200, "正しい盤面が {checked} 個しか作れなかった");
    }
}
