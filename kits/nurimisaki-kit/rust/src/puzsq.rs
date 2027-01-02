//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! 空の盤から手筋で解いた記録のうち、次の 7 つを使う: 手筋で解ききれなかったか、マス数、
//! 段階 3（つながり）・段階 4（形の手筋）・段階 5（組み合わせ・短い読み）・段階 6（仮置き）・
//! 段階 7（入れ子の仮置き）の手数。
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解の 970 問を使い、当てはめの手順と結果は
//! `tools/README.md`、道具は `tools/fit_puzsq.py`。
//!
//! 局所の手筋を入れた手順（`patterns::solve`）には、別に当てはめた式を使う（`puzsq_rating_patterns`）。
//! 局所の手筋は段階 1・2 に入るので、上の 7 つだけでは難しさが測れない。局所の手筋の手数を 4 組に分けて足す。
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
/// 局所の手筋を入れた手順のための区切り（モデル v3）。順に ★1|2・★2|3・★3|4・★4|5。
/// 列は `CUTS` の 7 つに、局所の手筋の手数（ln(1 + 手数)）を `PATTERN_GROUPS` の 4 組に分けて足した 11 と切片。
const PATTERN_CUTS: [[f64; 12]; 4] = [
    [
        6.0527, 0.3421, 0.4717, 2.0060, 0.1558, 0.0000, 0.0000, 1.1809, 0.2941, 0.8660, 0.5180,
        -4.6092,
    ],
    [
        6.2285, 0.2795, 0.5096, 1.0008, 0.8924, 0.6590, 0.0000, 0.4541, 0.0000, 0.3623, 0.3622,
        -4.5664,
    ],
    [
        6.8714, 0.0000, 0.6788, 0.8306, 0.9516, 0.5277, 1.3584, 0.3468, 0.0000, 0.5947, 0.3139,
        -6.0539,
    ],
    [
        6.7112, 0.9298, 0.2265, 0.7698, 0.5002, 0.7659, 0.7039, 0.4171, 0.0000, 1.3249, 0.0000,
        -13.5899,
    ],
];
/// 局所の手筋の 4 組。順に、段階 1 の局所の手筋・数字の配置・③の手筋・角の岬の配置。
const PATTERN_GROUPS: [&[&str]; 4] = [
    &["hole_two", "white_bend", "double_hit", "unavoidable_hit"],
    &["number_wall", "number_diagonal"],
    &["three_turn", "three_square", "three_partial"],
    &[
        "corner_capes",
        "corner_inset",
        "corner_pair",
        "corner_wall",
        "corner_near",
        "corner_diagonal",
    ],
];
/// ★1 と ★5 の中の小数を決める幅（区切りの点数の単位）。
const END_SPAN: f64 = 4.0;

/// 解いた記録のまとめから、パズルスクエアの申告難易度に合わせた難易度を返す。
/// 返す値は表示の目盛り（★n が n.00〜n.99）で、1.00〜5.99。
/// 手筋で解ききれなかった盤面（`Stuck`）にも値を返す。解ききれないこと自体が材料になる。
pub fn puzsq_rating(summary: &Summary) -> f64 {
    shown(&CUTS, &features(summary))
}

/// 局所の手筋を入れた手順（`patterns::solve` を `patterns::summary` でまとめたもの）の難易度。
/// 目盛りと、解ききれなかった盤面の扱いは `puzsq_rating` と同じ。
///
/// 手筋ごとの手数を `patterns::techniques()` の並びで読むので、幅の違うまとめ
/// （`gates::summary`、`gates::deep_summary`、追加の手筋が出てこなかった手順の標準の `summary`）には
/// `None` を返す。
/// 幅が同じでも、局所の手筋を入れずに解いた手順のまとめかどうかは見分けられない。
pub(crate) fn puzsq_rating_patterns(summary: &Summary) -> Option<f64> {
    let info = crate::patterns::techniques();
    if summary.technique_counts.len() != info.len() {
        return None;
    }
    let groups = PATTERN_GROUPS.map(|ids| {
        info.iter()
            .zip(&summary.technique_counts)
            .filter(|(technique, _)| ids.contains(&technique.id))
            .map(|(_, &count)| count)
            .sum::<usize>()
    });
    Some(shown(
        &PATTERN_CUTS,
        &pattern_features(features(summary), groups),
    ))
}

fn features(summary: &Summary) -> [f64; 7] {
    upper_features(
        summary.state != State::Solved,
        summary.cells,
        [
            summary.tier_counts[2],
            summary.tier_counts[3],
            summary.tier_counts[4],
            summary.tier_counts[5],
            summary.tier_counts[6],
        ],
    )
}

fn pattern_features(base: [f64; 7], groups: [usize; 4]) -> [f64; 11] {
    let mut all = [0.0; 11];
    all[..7].copy_from_slice(&base);
    for (slot, count) in all[7..].iter_mut().zip(groups) {
        *slot = (count as f64).ln_1p();
    }
    all
}

fn upper_features(stuck: bool, cells: usize, upper: [usize; 5]) -> [f64; 7] {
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

/// `cuts` の各行は、材料の係数（`f` と同じ数）のあとに切片が続く。
fn shown<const N: usize>(cuts: &[[f64; N]; 4], f: &[f64]) -> f64 {
    debug_assert_eq!(f.len() + 1, N);
    let scores = cuts.map(|cut| cut[N - 1] + cut.iter().zip(f).map(|(c, x)| c * x).sum::<f64>());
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
        shown(&CUTS, &upper_features(stuck, cells, upper))
    }

    fn rate_patterns(stuck: bool, cells: usize, upper: [usize; 5], groups: [usize; 4]) -> f64 {
        shown(
            &PATTERN_CUTS,
            &pattern_features(upper_features(stuck, cells, upper), groups),
        )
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

    // `tools/fit_puzsq.py --patterns --vectors` が出した値。
    #[test]
    fn patterns_match_the_fitting_tool() {
        let cases = [
            (false, 100, [2, 2, 0, 0, 0], [2, 2, 2, 0], 2.7577),
            (false, 100, [13, 5, 0, 0, 0], [5, 0, 1, 1], 3.4354),
            (false, 100, [9, 4, 0, 0, 0], [6, 2, 1, 0], 3.2363),
            (false, 100, [0, 4, 0, 0, 0], [3, 2, 0, 0], 2.6747),
            (false, 100, [8, 9, 1, 4, 0], [5, 0, 0, 2], 3.9456),
            (false, 100, [21, 0, 0, 0, 0], [7, 0, 0, 5], 2.9423),
            (false, 100, [21, 3, 0, 0, 0], [7, 0, 0, 2], 3.3711),
            (false, 121, [0, 4, 0, 0, 0], [5, 1, 0, 1], 2.8423),
            (false, 121, [2, 0, 0, 0, 0], [4, 2, 0, 0], 1.9434),
            (false, 81, [5, 2, 2, 9, 0], [10, 0, 0, 0], 3.7308),
            (false, 81, [9, 4, 2, 0, 0], [5, 1, 0, 2], 3.5891),
            (false, 100, [2, 2, 0, 0, 0], [2, 1, 1, 3], 2.8721),
            (false, 49, [5, 1, 0, 0, 0], [4, 0, 0, 4], 2.7520),
            (true, 625, [0, 2, 5, 0, 15], [0, 0, 0, 0], 5.7002),
            (false, 225, [19, 28, 10, 9, 0], [10, 2, 1, 0], 4.8975),
            (false, 81, [7, 3, 0, 0, 0], [1, 1, 1, 2], 3.0284),
            (false, 49, [6, 2, 0, 0, 0], [4, 0, 0, 2], 2.8995),
        ];
        for (stuck, cells, upper, groups, expected) in cases {
            let value = rate_patterns(stuck, cells, upper, groups);
            assert!(
                (value - expected).abs() < 0.002,
                "{stuck} {cells} {upper:?} {groups:?}: {value} != {expected}"
            );
        }
    }

    #[test]
    fn patterns_stay_in_range_and_never_fall_with_harder_steps() {
        for cells in [1, 25, 100, 400, 2000] {
            for stuck in [false, true] {
                let mut last = 0.0;
                for n in 0..40 {
                    let value = rate_patterns(
                        stuck,
                        cells,
                        [n, n, n / 2, n / 3, n / 4],
                        [n, n / 2, n / 3, n / 2],
                    );
                    assert!((1.0..6.0).contains(&value));
                    assert!(value >= last - 1e-9, "{cells} {stuck} {n}");
                    last = value;
                }
                assert!(
                    rate_patterns(true, cells, [5, 4, 3, 2, 1], [3, 2, 1, 1])
                        >= rate_patterns(false, cells, [5, 4, 3, 2, 1], [3, 2, 1, 1])
                );
            }
        }
    }

    // どの材料も、それだけを増やして難易度が下がらない（係数が 0 以上）。
    #[test]
    fn every_pattern_feature_alone_never_lowers_the_rating() {
        for cut in &PATTERN_CUTS {
            assert!(cut[..11].iter().all(|&c| c >= 0.0), "{cut:?}");
        }
        for cut in &CUTS {
            assert!(cut[..7].iter().all(|&c| c >= 0.0), "{cut:?}");
        }
        let bases = [
            (100, [0, 0, 0, 0, 0], [0, 0, 0, 0]),
            (100, [2, 2, 0, 0, 0], [2, 2, 2, 0]),
            (49, [5, 1, 0, 0, 0], [4, 0, 0, 4]),
            (225, [19, 28, 10, 9, 0], [10, 2, 1, 0]),
        ];
        for (cells, upper, groups) in bases {
            let base = rate_patterns(false, cells, upper, groups);
            for i in 0..5 {
                let mut more = upper;
                more[i] += 1;
                assert!(
                    rate_patterns(false, cells, more, groups) >= base,
                    "tier {i}"
                );
            }
            for i in 0..4 {
                let mut more = groups;
                more[i] += 1;
                assert!(
                    rate_patterns(false, cells, upper, more) >= base,
                    "group {i}"
                );
            }
            assert!(rate_patterns(true, cells, upper, groups) >= base);
        }
    }

    // 局所の手筋のまとめ（37 個）だけを受け付ける。
    #[test]
    fn patterns_rating_rejects_other_summaries() {
        let p = crate::puzzlink::parse("nurimisaki/9/9/zi3t3s3t3s").unwrap();
        let limits = crate::Limits::default();
        let local = crate::patterns::solve(&p, &limits);
        assert!(puzsq_rating_patterns(&crate::patterns::summary(&p, &local)).is_some());
        assert!(puzsq_rating_patterns(&crate::gates::summary(&p, &local)).is_none());
        assert!(puzsq_rating_patterns(&crate::gates::deep_summary(&p, &local)).is_none());
        let plain = crate::solve(&p, &limits);
        let narrow = crate::summary(&p, &plain);
        assert_eq!(narrow.technique_counts.len(), crate::techniques().len());
        assert!(puzsq_rating_patterns(&narrow).is_none());
        // 標準の手順でも、局所の手筋の幅でまとめれば受け付ける（長い上限で標準へ戻るときの形）。
        assert!(puzsq_rating_patterns(&crate::patterns::summary(&p, &plain)).is_some());
    }

    // 組の名前が手筋の一覧と合っていること、手順からの数え方が道具と同じであること。
    #[test]
    fn pattern_groups_count_the_steps_of_a_solved_board() {
        let info = crate::patterns::techniques();
        // 4 組を順につなぐと、一覧の局所の手筋（標準の 22 個のあと）と同じ並びになる。
        // 道具（`fit_puzsq.py --patterns`）は添字 22〜25・26〜27・28〜30・31〜36 で同じ分け方をする。
        let grouped: Vec<&str> = PATTERN_GROUPS
            .iter()
            .flat_map(|ids| ids.iter().copied())
            .collect();
        let local: Vec<&str> = info[crate::techniques().len()..]
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(grouped, local);
        assert_eq!(PATTERN_GROUPS.map(|ids| ids.len()), [4, 2, 3, 6]);
        assert_eq!(info.len(), 37);

        let p = crate::puzzlink::parse("nurimisaki/9/9/zi3t3s3t3s").unwrap();
        let solved = crate::patterns::solve(&p, &crate::Limits::default());
        let summary = crate::patterns::summary(&p, &solved);
        let used = |ids: &[&str]| {
            solved
                .steps
                .iter()
                .filter(|s| ids.contains(&s.technique))
                .count()
        };
        let groups = PATTERN_GROUPS.map(used);
        assert!(groups.iter().sum::<usize>() > 0);
        let expected = rate_patterns(
            summary.state != State::Solved,
            summary.cells,
            [2, 3, 4, 5, 6].map(|tier| summary.tier_counts[tier]),
            groups,
        );
        assert!((puzsq_rating_patterns(&summary).unwrap() - expected).abs() < 1e-12);
    }
}
