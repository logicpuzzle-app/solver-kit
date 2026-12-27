//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! hashi-solver の星は手筋の難しさを表すが、パズルスクエアの作者が付ける ★1〜★5 とは
//! 区切りが合わない（星そのままだと一致は半分ほど）。そこで、判定の記録から取った量で
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解で完解した 178 問を使い、当てはめの手順と
//! 結果は `tools/README.md`、道具は `tools/fit_puzsq.py`。
use crate::rating::{History, Rating};
use std::collections::BTreeSet;

/// 区切りの点数の材料。順に、盤面の星（手筋優先と先読み優先の低いほう）、ln(手数)、
/// ln(手筋の種類の数)、仮定の手を除いた盤面の星、ln(1 + 仮定を除いた手の「星 − 3」の合計)。
/// 手数からあとは手筋優先の記録から取る。
type Features = [f64; 5];

/// ★1|2・★2|3・★3|4 の区切り: 星、ln(手数)、ln(手筋の種類の数) の係数と切片。
const LOW_CUTS: [[f64; 4]; 3] = [
    [1.6766, 1.0815, 0.2398, -5.7915],
    [1.7835, 1.9277, 0.6513, -12.3116],
    [1.3832, 1.6929, 1.6119, -16.2321],
];
/// ★4|5 の区切り: 仮定を除いた星、難しい手の量の係数と切片。
/// 仮定（先読み）で進む盤面は hashi-solver の星が高く出るが、申告は ★3 前後が多いので、
/// いちばん上の区切りだけは仮定の手を数えない。
const TOP_CUT: [f64; 3] = [1.1391, 1.4928, -8.2209];
/// ★1 と ★5 の中の小数を決める幅（区切りの点数の単位）。
const END_SPAN: f64 = 4.0;

/// 手筋優先・先読み優先の判定の結果から、パズルスクエアの申告難易度に合わせた難易度を返す。
/// 返す値は表示の目盛り（★n が n.00〜n.99）で、1.00〜5.99。どちらかに星の出ていない結果では `None`。
///
/// 盤面の星は 2 つの判定の低いほうを使う（解き手は楽なほうの解き方を選べるため）。
/// 1 手ごとの星は hashi-solver の値のままで、読み替えるのは盤面全体の難易度だけ。
pub fn puzsq_rating(technique: &Rating, lookahead: &Rating) -> Option<f64> {
    let stars = technique
        .rating
        .as_ref()?
        .stars
        .min(lookahead.rating.as_ref()?.stars);
    Some(shown(&features(stars, &technique.history)))
}

fn features(stars: f64, history: &[History]) -> Features {
    let codes: BTreeSet<_> = history.iter().map(|step| step.code).collect();
    let mut plain: Vec<f64> = history
        .iter()
        .filter(|step| step.branch.is_none())
        .filter_map(|step| step.stars)
        .collect();
    plain.sort_by(|a, b| b.total_cmp(a));
    let hard: f64 = plain.iter().map(|value| (value - 3.0).max(0.0)).sum();
    [
        stars,
        (history.len().max(1) as f64).ln(),
        (codes.len().max(1) as f64).ln(),
        board_stars(&plain),
        hard.ln_1p(),
    ]
}

/// hashi-solver の盤面の星（`rating.rs` の `puzzle_stars` と同じ式）。`stars` は高い順。
fn board_stars(stars: &[f64]) -> f64 {
    let Some(&first) = stars.first() else {
        return 1.0;
    };
    let second = stars.get(1).copied().unwrap_or(first);
    let third = stars.get(2).copied().unwrap_or(second);
    (first - 0.4).max(first * 0.6 + second * 0.25 + third * 0.15)
}

fn shown(f: &Features) -> f64 {
    let mut scores = [0.0; 4];
    for (score, cut) in scores.iter_mut().zip(LOW_CUTS) {
        *score = cut[0] * f[0] + cut[1] * f[1] + cut[2] * f[2] + cut[3];
    }
    scores[3] = TOP_CUT[0] * f[3] + TOP_CUT[1] * f[4] + TOP_CUT[2];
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

    #[test]
    fn reference_values() {
        // tools/fit_puzsq.py --vectors の出力（材料 5 つ => 難易度）。
        let cases: [(Features, f64); 20] = [
            ([1.216000, 2.484907, 1.609438, 1.216000, 0.000000], 1.8302),
            ([3.571757, 3.761200, 2.639057, 4.618903, 2.215579], 3.8187),
            ([2.400000, 3.295837, 1.609438, 2.400000, 0.000000], 2.7761),
            ([2.122942, 3.401197, 1.791759, 1.522000, 0.000000], 2.7005),
            ([2.523000, 2.833213, 1.386294, 4.258496, 1.297052], 2.5591),
            ([1.800000, 2.708050, 1.386294, 1.216000, 0.000000], 2.1407),
            ([1.000000, 1.945910, 1.098612, 1.000000, 0.000000], 1.5633),
            ([3.035000, 3.433987, 2.890372, 4.437910, 1.874381], 3.5066),
            ([1.000000, 1.791759, 0.000000, 1.000000, 0.000000], 1.4557),
            ([1.633985, 2.772589, 1.609438, 1.216000, 0.000000], 2.0997),
            ([1.400000, 3.367296, 2.079442, 1.216000, 0.000000], 2.2612),
            ([2.278000, 3.663562, 2.079442, 2.278000, 0.000000], 3.0454),
            ([1.216000, 2.564949, 1.386294, 1.216000, 0.000000], 1.8384),
            ([1.000000, 2.197225, 1.791759, 1.000000, 0.000000], 1.6728),
            ([1.000000, 2.397895, 0.000000, 1.000000, 0.000000], 1.6196),
            ([2.033985, 2.639057, 1.945910, 1.666000, 0.000000], 2.2874),
            ([2.328771, 3.332205, 2.197225, 2.026000, 0.000000], 2.8808),
            ([2.433985, 3.332205, 1.945910, 1.720000, 0.000000], 2.8940),
            ([2.995600, 2.995732, 1.945910, 2.995600, 0.182322], 3.0185),
            ([4.087744, 4.043051, 2.639057, 4.087744, 1.676394], 4.3289),
        ];
        for (input, expected) in cases {
            assert!((shown(&input) - expected).abs() < 2e-4, "{input:?}");
        }
    }

    #[test]
    fn never_goes_down_when_a_board_gets_harder() {
        let grid = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0];
        for stars in [1.0, 1.4, 2.0, 2.9, 3.6, 4.4, 4.8, 5.0] {
            for ln_steps in [0.0, 1.5, 2.5, 3.2, 4.0, 5.0] {
                for ln_codes in grid {
                    for hard in grid {
                        let base = [stars, ln_steps, ln_codes, stars, hard];
                        let value = shown(&base);
                        assert!((1.0..=5.99).contains(&value));
                        for at in 0..5 {
                            let mut more = base;
                            more[at] += 0.05;
                            assert!(shown(&more) >= value - 1e-12, "{base:?} {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn board_stars_follow_the_three_hardest_steps() {
        assert_eq!(board_stars(&[]), 1.0);
        assert_eq!(board_stars(&[2.0]), 2.0);
        assert!((board_stars(&[4.0, 2.0]) - 3.6).abs() < 1e-12);
        assert!((board_stars(&[4.0, 4.0, 4.0, 1.0]) - 4.0).abs() < 1e-12);
    }
}
