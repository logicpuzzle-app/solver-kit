//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! hashi-solver の星は手筋の難しさを表すが、パズルスクエアの作者が付ける ★1〜★5 とは
//! 区切りが合わない（星そのままだと一致は半分に届かない）。そこで、判定の記録から取った量で
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解で完解した 178 問を使い、当てはめの手順と
//! 結果は `tools/README.md`、道具は `tools/fit_puzsq.py`。
use crate::rating::{History, Rating};
use std::collections::BTreeSet;

/// 区切りの点数の材料。順に、hashi-solver の盤面の星、ln(手数)、ln(手筋の種類の数)、
/// 仮定の手を除いた盤面の星、ln(1 + 仮定を除いた手の「星 − 3」の合計)。
type Features = [f64; 5];

/// ★1|2・★2|3・★3|4 の区切り: 星、ln(手数)、ln(手筋の種類の数) の係数と切片。
const LOW_CUTS: [[f64; 4]; 3] = [
    [0.9599, 0.9778, 0.9048, -5.2936],
    [1.2177, 1.7520, 0.9578, -11.0389],
    [1.0209, 1.8124, 1.7707, -16.1812],
];
/// ★4|5 の区切り: 仮定を除いた星、難しい手の量の係数と切片。
/// 仮定（先読み）で進む盤面は hashi-solver の星が高く出るが、申告は ★3 前後が多いので、
/// いちばん上の区切りだけは仮定の手を数えない。
const TOP_CUT: [f64; 3] = [1.3348, 1.3449, -8.7082];
/// ★1 と ★5 の中の小数を決める幅（区切りの点数の単位）。
const END_SPAN: f64 = 4.0;

/// 判定の結果から、パズルスクエアの申告難易度に合わせた難易度を返す。
/// 返す値は表示の目盛り（★n が n.00〜n.99）で、1.00〜5.99。星の出ていない結果では `None`。
///
/// 1 手ごとの星は hashi-solver の値のままで、読み替えるのは盤面全体の難易度だけ。
pub fn puzsq_rating(rating: &Rating) -> Option<f64> {
    Some(shown(&features(rating.rating.as_ref()?.stars, &rating.history)))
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
            ([1.306000, 2.484907, 1.609438, 1.306000, 0.000000], 1.9615),
            ([4.518903, 3.688879, 2.564949, 4.518903, 1.912016], 3.9086),
            ([1.792000, 3.295837, 1.609438, 1.792000, 0.000000], 2.4177),
            ([2.080000, 3.401197, 1.791759, 2.080000, 0.000000], 2.6650),
            ([4.066297, 2.833213, 1.386294, 4.066297, 0.980690], 3.0440),
            ([1.360000, 2.708050, 1.386294, 1.360000, 0.000000], 1.9785),
            ([1.306000, 1.945910, 1.098612, 1.306000, 0.000000], 1.7142),
            ([4.257910, 3.295837, 2.772589, 4.257910, 1.390482], 3.7302),
            ([1.000000, 1.791759, 0.000000, 1.000000, 0.000000], 1.3546),
            ([1.216000, 2.772589, 1.609438, 1.216000, 0.000000], 2.0128),
            ([1.216000, 3.332205, 1.945910, 1.216000, 0.000000], 2.3247),
            ([2.872000, 3.637586, 2.197225, 2.872000, 0.095310], 3.2528),
            ([2.400000, 2.564949, 1.386294, 2.400000, 0.000000], 2.2518),
            ([1.000000, 1.945910, 1.609438, 1.000000, 0.000000], 1.7563),
            ([1.000000, 2.397895, 0.000000, 1.000000, 0.000000], 1.5027),
            ([1.792000, 2.639057, 2.079442, 1.792000, 0.000000], 2.2839),
            ([1.792000, 3.135494, 1.609438, 1.792000, 0.000000], 2.3424),
            ([2.080000, 3.332205, 1.945910, 2.080000, 0.000000], 2.6816),
            ([1.828000, 2.833213, 1.791759, 1.828000, 0.000000], 2.2856),
            ([4.381379, 3.951244, 2.708050, 4.381379, 1.557998], 4.2449),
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
