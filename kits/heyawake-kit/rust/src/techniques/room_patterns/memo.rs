//! 1 問を解く間だけ、部屋ごとの探索結果を共有する。
//! 部屋から離れた黒も、黒の連なりや細長い窓を通じて影響しうる。

use super::{AnswerModel, Board, CellState, Earth};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct CaseRooms {
    known: HashMap<Vec<u32>, Vec<(usize, CellState)>>,
    key: Vec<u32>,
    used: usize,
    seen: Vec<u32>,
    stamp: u32,
}

impl CaseRooms {
    pub(super) fn lookup(
        &mut self,
        board: &Board,
        answer: &AnswerModel,
        earth: &Earth,
        room: usize,
    ) -> Option<Vec<(usize, CellState)>> {
        let key = &mut self.key;
        key.clear();
        key.push(room as u32);
        // 大部屋を横断する長い窓でも、端まで調べるのは 1 回にする。
        self.seen.resize(board.windows().len(), 0);
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let border = earth.border_root();
        let component = |i| {
            let root = earth.root(i);
            if root == border {
                2
            } else {
                root as u32 + 3
            }
        };
        let in_room = |i| board.room_id(i) == room && answer.is_unknown(i);
        let mut describe = |key: &mut Vec<u32>, cell| {
            // ナナメ隣で接する黒が、外を回って同じ木に属しているかも必要。
            for &d in board.diagonals(cell) {
                key.push(if answer.is_black(d) { component(d) } else { 0 });
            }
            for &id in board.cell_windows(cell) {
                if self.seen[id] == self.stamp {
                    continue;
                }
                self.seen[id] = self.stamp;
                // 部屋とそのすぐ外の色は別に記録する。それより遠くに黒か未確定が
                // あれば、この窓はどの置き方でも詰まない。
                let free = board.windows()[id].iter().any(|&i| {
                    answer.is_black(i)
                        || (answer.is_unknown(i)
                            && !in_room(i)
                            && !board.neighbours(i).iter().any(|&n| in_room(n)))
                });
                key.push(free as u32);
            }
        };
        for &i in &board.room(room).cells {
            key.push(answer.state(i) as u32);
            if !answer.is_unknown(i) {
                continue;
            }
            describe(key, i);
            for &n in board.neighbours(i) {
                match answer.state(n) {
                    CellState::White => key.push(0),
                    CellState::Black => key.push(component(n)),
                    CellState::Unknown => {
                        key.push(1);
                        if board.room_id(n) != room {
                            describe(key, n);
                        }
                    }
                }
            }
        }
        self.known.get(key).cloned()
    }

    pub(super) fn remember(&mut self, found: &[(usize, CellState)]) {
        // 広い盤面で枝が多くても、キャッシュだけでメモリを使い切らないようにする。
        const LIMIT: usize = 1_000_000;
        let size = self.key.len() + 4 * found.len() + 16;
        if size > LIMIT {
            return;
        }
        if self.used + size > LIMIT {
            self.known.clear();
            self.used = 0;
        }
        self.used += size;
        self.known.insert(self.key.clone(), found.to_vec());
    }
}

/// 検証用(`--features shadow`)。使い回した結果を、その場で探索し直した結果と比べる。
/// 解く結果は変えない。食い違いは標準エラーに出し、回数を数える。
#[cfg(feature = "shadow")]
pub mod shadow {
    use super::CellState;
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub static HITS: AtomicUsize = AtomicUsize::new(0);
    pub static MISMATCHES: AtomicUsize = AtomicUsize::new(0);

    type Forced = Vec<(usize, CellState)>;

    pub(in crate::techniques) fn check(
        room: usize,
        cached: &Forced,
        fresh: Result<Option<Result<Forced, ()>>, ()>,
    ) {
        HITS.fetch_add(1, Ordering::Relaxed);
        let same = matches!(&fresh, Ok(Some(Ok(found))) if found == cached);
        if !same {
            MISMATCHES.fetch_add(1, Ordering::Relaxed);
            eprintln!("SHADOW-MISMATCH room {room} cached {cached:?} fresh {fresh:?}");
        }
    }

    pub fn counts() -> (usize, usize) {
        (HITS.load(Ordering::Relaxed), MISMATCHES.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_window_depends_on_its_last_distant_unknown() {
        let board = Board::new(
            7,
            2,
            [true, false, false, false, false, true].repeat(2),
            vec![false; 7],
            vec![Some(1), None, None],
        )
        .unwrap();
        let mut answer = AnswerModel::new(&board);
        for i in 2..6 {
            answer.set(i, CellState::White).unwrap();
        }
        let earth = Earth::build(&board, &answer).unwrap();
        let mut cache = CaseRooms::default();
        assert_eq!(cache.lookup(&board, &answer, &earth, 0), None);
        cache.remember(&[]);
        // 下の窓には空きが残る。上の窓の最後の 1 マスは、白になると条件が変わる。
        answer.set(13, CellState::White).unwrap();
        assert_eq!(cache.lookup(&board, &answer, &earth, 0), Some(vec![]));
        answer.set(6, CellState::White).unwrap();
        assert_eq!(cache.lookup(&board, &answer, &earth, 0), None);
    }

    #[test]
    fn remote_join_changes_the_room_even_when_neighbours_stay_the_same() {
        let mut vertical = vec![false; 9 * 8];
        let mut horizontal = vec![false; 8 * 9];
        for k in [3, 4] {
            vertical[4 * 8 + k] = true;
            horizontal[k * 9 + 4] = true;
        }
        let board = Board::new(9, 9, vertical, horizontal, vec![None, Some(1)]).unwrap();
        let mut answer = AnswerModel::new(&board);
        let center = board.index(4, 4);
        let id = board.room_id(center);
        for x in [3, 5] {
            answer.set(board.index(x, 3), CellState::Black).unwrap();
        }
        let mut cache = CaseRooms::default();
        let earth = Earth::build(&board, &answer).unwrap();
        assert!(!earth.would_cycle(&board, center, |i| answer.is_black(i)));
        assert_eq!(cache.lookup(&board, &answer, &earth, id), None);
        cache.remember(&[(center, CellState::Black)]);
        answer.set(board.index(4, 2), CellState::Black).unwrap();
        let earth = Earth::build(&board, &answer).unwrap();
        assert!(earth.would_cycle(&board, center, |i| answer.is_black(i)));
        assert_eq!(cache.lookup(&board, &answer, &earth, id), None);
    }
}
