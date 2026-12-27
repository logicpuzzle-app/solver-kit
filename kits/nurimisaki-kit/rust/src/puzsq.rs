//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! 空の盤から手筋で解いた記録のうち、次の 7 つを使う: 手筋で解ききれなかったか、マス数、
//! 段階 3（つながり）・段階 4（形の手筋）・段階 5（組み合わせ・短い読み）・段階 6（仮置き）・
//! 段階 7（入れ子の仮置き）の手数。
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解の 970 問を使い、当てはめの手順と結果は
//! `tools/README.md`、道具は `tools/fit_puzsq.py`。
use crate::{State, Summary};

/// 区切りごとの係数と切片。順に ★1|2・★2|3・★3|4・★4|5。
/// 列は、解ききれなかったか（0／1）・ln(マス数)・ln(1 + 段階 3 の手数)・ln(1 + 段階 4 の手数)・
/// ln(1 + 段階 5 の手数)・ln(1 + 段階 6 の手数)・ln(1 + 段階 7 の手数)・切片。
const CUTS: [[f64; 8]; 4] = [
    [
        3.8802, 1.0768, 0.5603, 1.8588, 0.5554, 0.0000, 0.0000, -6.6954,
    ],
    [
        3.4975, 0.7194, 0.4640, 0.6940, 0.7886, 0.6301, 0.9396, -6.0713,
    ],
    [
        6.9825, 0.1159, 0.6254, 0.5720, 1.0704, 0.4550, 1.0717, -6.4635,
    ],
    [
        3.0177, 2.3239, 0.0000, 0.1029, 1.0072, 0.2784, 0.8633, -18.5741,
    ],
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
            summary.tier_counts[2],
            summary.tier_counts[3],
            summary.tier_counts[4],
            summary.tier_counts[5],
            summary.tier_counts[6],
        ],
    ))
}

fn features(stuck: bool, cells: usize, upper: [usize; 5]) -> [f64; 7] {
    let count = |n: usize| (n as f64).ln_1p();
    [
        if stuck { 1.0 } else { 0.0 },
        (cells.max(1) as f64).ln(),
        count(upper[0]),
        count(upper[1]),
        count(upper[2]),
        count(upper[3]),
        count(upper[4]),
    ]
}

fn shown(f: [f64; 7]) -> f64 {
    let scores = CUTS.map(|cut| cut[7] + (0..7).map(|i| cut[i] * f[i]).sum::<f64>());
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

    fn rate(stuck: bool, cells: usize, upper: [usize; 5]) -> f64 {
        shown(features(stuck, cells, upper))
    }

    // `tools/fit_puzsq.py --vectors` が出した値。
    #[test]
    fn matches_the_fitting_tool() {
        let cases = [
            (false, 100, [2, 2, 0, 0, 0], 2.3827),
            (false, 100, [13, 8, 0, 0, 0], 2.9900),
            (false, 100, [10, 7, 3, 0, 0], 3.3364),
            (false, 100, [0, 9, 1, 0, 0], 2.8267),
            (false, 100, [5, 8, 7, 5, 4], 4.2489),
            (false, 100, [18, 3, 5, 0, 0], 3.4164),
            (false, 100, [20, 7, 1, 0, 0], 3.2352),
            (false, 121, [0, 5, 0, 0, 0], 2.5663),
            (false, 121, [2, 0, 0, 0, 0], 1.7711),
            (false, 81, [13, 10, 1, 3, 1], 3.7152),
            (false, 81, [8, 8, 5, 0, 0], 3.4270),
            (false, 100, [4, 12, 1, 0, 0], 3.1040),
            (false, 49, [2, 6, 3, 0, 0], 2.8870),
            (true, 625, [0, 1, 7, 0, 14], 5.9769),
            (false, 225, [18, 26, 25, 5, 6], 4.9578),
            (false, 81, [5, 3, 4, 0, 0], 3.0618),
            (false, 49, [7, 4, 2, 0, 0], 2.8749),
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
                    let value = rate(stuck, cells, [n, n, n / 2, n / 3, n / 4]);
                    assert!((1.0..6.0).contains(&value));
                    assert!(value >= last - 1e-9, "{cells} {stuck} {n}");
                    last = value;
                }
                assert!(rate(true, cells, [5, 4, 3, 2, 1]) >= rate(false, cells, [5, 4, 3, 2, 1]));
            }
        }
    }
}
