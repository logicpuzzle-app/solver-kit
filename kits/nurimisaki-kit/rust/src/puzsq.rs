//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! 空の盤から手筋で解いた記録のうち、次の 6 つを使う: 手筋で解ききれなかったか、マス数、
//! 段階 4（形の手筋）・段階 5（組み合わせ・短い読み）・段階 6（仮置き）・
//! 段階 7（入れ子の仮置き）の手数。
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解の 970 問を使い、当てはめの手順と結果は
//! `tools/README.md`、道具は `tools/fit_puzsq.py`。
use crate::{State, Summary};

/// 区切りごとの係数と切片。順に ★1|2・★2|3・★3|4・★4|5。
/// 列は、解ききれなかったか（0／1）・ln(マス数)・ln(1 + 段階 4 の手数)・
/// ln(1 + 段階 5 の手数)・ln(1 + 段階 6 の手数)・ln(1 + 段階 7 の手数)・切片。
const CUTS: [[f64; 7]; 4] = [
    [0.0000, 1.4944, 2.0534, 0.5189, 0.0000, 2.3658, -8.1609],
    [2.6285, 0.9872, 0.7249, 0.7325, 0.2969, 2.3280, -6.8523],
    [6.2378, 0.5331, 0.6825, 1.0466, 0.3595, 0.9966, -7.8208],
    [2.1532, 3.3403, 0.0000, 0.2609, 0.0000, 0.6650, -21.4159],
];
/// ★1 と ★5 の中の小数を決める幅（区切りの点数の単位）。
const END_SPAN: f64 = 4.0;

/// 解いた記録のまとめから、パズルスクエアの申告難易度に合わせた難易度を返す。
/// 返す値は表示の目盛り（★n が n.00〜n.99）で、1.00〜5.99。
/// 手筋で解ききれなかった盤面（`Stuck`）にも値を返す。解ききれないこと自体が材料になる。
pub fn puzsq_rating(summary: &Summary) -> f64 {
    shown(features(
        summary.state != State::Solved,
        summary.cells,
        [
            summary.tier_counts[3],
            summary.tier_counts[4],
            summary.tier_counts[5],
            summary.tier_counts[6],
        ],
    ))
}

fn features(stuck: bool, cells: usize, upper: [usize; 4]) -> [f64; 6] {
    let count = |n: usize| (n as f64).ln_1p();
    [
        if stuck { 1.0 } else { 0.0 },
        (cells.max(1) as f64).ln(),
        count(upper[0]),
        count(upper[1]),
        count(upper[2]),
        count(upper[3]),
    ]
}

fn shown(f: [f64; 6]) -> f64 {
    let scores = CUTS.map(|cut| cut[6] + (0..6).map(|i| cut[i] * f[i]).sum::<f64>());
    // 下の区切りから順に見て、最初に通らなかった区切りの手前の星になる。
    let grade = 1 + scores.iter().take_while(|&&score| score > 0.0).count();
    let part = match grade {
        1 => 1.0 + scores[0] / END_SPAN,
        5 => scores[3] / END_SPAN,
        _ => {
            let (above, below) = (scores[grade - 2], -scores[grade - 1]);
            if above + below > 0.0 {
                above / (above + below)
            } else {
                0.0
            }
        }
    };
    grade as f64 + part.clamp(0.0, 0.99)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(stuck: bool, cells: usize, upper: [usize; 4]) -> f64 {
        shown(features(stuck, cells, upper))
    }

    // `tools/fit_puzsq.py --vectors` が出した値。
    #[test]
    fn matches_the_fitting_tool() {
        let cases = [
            (false, 100, [4, 0, 0, 0], 2.6400),
            (false, 100, [12, 0, 0, 0], 2.8993),
            (false, 100, [7, 6, 0, 0], 3.2471),
            (false, 100, [9, 1, 0, 0], 2.9672),
            (false, 100, [14, 10, 10, 5], 4.2800),
            (false, 100, [17, 10, 0, 0], 3.6364),
            (false, 100, [14, 8, 3, 0], 3.6999),
            (false, 121, [5, 0, 0, 0], 2.7663),
            (false, 121, [0, 0, 0, 0], 1.7514),
            (false, 81, [12, 0, 3, 8], 3.8242),
            (false, 81, [10, 5, 1, 0], 3.3019),
            (false, 100, [15, 1, 0, 0], 3.0715),
            (false, 49, [6, 3, 0, 0], 2.8023),
            (true, 625, [0, 1, 0, 1], 5.7208),
            (false, 225, [28, 22, 10, 6], 4.7399),
            (false, 81, [4, 4, 0, 0], 2.9380),
            (false, 49, [4, 4, 0, 0], 2.7298),
        ];
        for (stuck, cells, upper, expected) in cases {
            let value = rate(stuck, cells, upper);
            assert!(
                (value - expected).abs() < 0.002,
                "{stuck} {cells} {upper:?}: {value} != {expected}"
            );
        }
    }

    #[test]
    fn stays_in_range_and_never_falls_with_harder_steps() {
        for cells in [1, 25, 100, 400, 2000] {
            for stuck in [false, true] {
                let mut last = 0.0;
                for n in 0..40 {
                    let value = rate(stuck, cells, [n, n / 2, n / 3, n / 4]);
                    assert!((1.0..6.0).contains(&value));
                    assert!(value >= last - 1e-9, "{cells} {stuck} {n}");
                    last = value;
                }
                assert!(rate(true, cells, [4, 3, 2, 1]) >= rate(false, cells, [4, 3, 2, 1]));
            }
        }
    }
}
