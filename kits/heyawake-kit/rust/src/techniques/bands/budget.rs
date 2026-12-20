//! 数字のある部屋の和集合でも、黒と格子点の図は森になる。
//!
//! その集合に接する内点と各辺で使える割引の合計から、数字の合計の 3 倍を引く。
//! 余りは「黒が触れなかった内点」「取れなかった辺の割引」「外周に付かない木」
//! にしか使えない。全盤を数えるほうがよければ、数字なしの黒も 3 ずつで含める。

use super::{Board, CellState, Step};

pub(super) struct Budget {
    pub limit: i64,
    pub all: bool,
    // 格子点や辺の組に接する候補のうち、最後の 1 マスを処理する時点で
    // それより前の候補が境界のどの位置に残っているか。各位置が 4 ビット。
    pub tests: Vec<Vec<u128>>,
}

impl Budget {
    pub(super) fn new(board: &Board, steps: &[Step], all: bool) -> Self {
        let w = steps[0].w;
        let h = steps.len() / w;
        let eligible = |i: usize| (all || !steps[i].free) && steps[i].colour != CellState::White;
        let mut tests = vec![Vec::new(); steps.len()];
        let mut limit = -3
            * board
                .clue_rooms()
                .iter()
                .map(|&(_, n)| i64::from(n))
                .sum::<i64>();
        // 2×2 の最後の候補から見て、ほかの候補は幅+1 マス以内にある。
        for y in 1..h {
            for x in 1..w {
                let end = y * w + x;
                let mut last = None;
                let mut mask = 0;
                for i in [end, end - 1, end - w, end - w - 1] {
                    if eligible(i) {
                        if let Some(at) = last {
                            mask |= 15u128 << (4 * (at - i - 1));
                        } else {
                            last = Some(i);
                        }
                    }
                }
                if let Some(i) = last {
                    tests[i].push(mask);
                    limit += 1;
                }
            }
        }
        // 連続する候補を辺ごとに二つずつまとめ、片方には黒を置けたとして数える。
        for (first, len, stride) in [(0, w, 1), ((h - 1) * w, w, 1), (0, h, w), (w - 1, h, w)] {
            let mut j = 0;
            while j < len {
                let i = first + j * stride;
                j += 1;
                if !eligible(i) {
                    continue;
                }
                if j < len && eligible(i + stride) {
                    tests[i + stride].push(15u128 << (4 * (stride - 1)));
                    j += 1;
                } else {
                    tests[i].push(0);
                }
                limit += 1;
            }
        }
        Self { limit, all, tests }
    }
}
