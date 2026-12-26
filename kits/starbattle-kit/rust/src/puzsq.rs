//! パズルスクエアの申告難易度に合わせた難易度。
//!
//! 空の盤から手筋で解いた記録のうち、手数と、手筋ごとの点の合計の 2 つを使う。
//! ★n と ★n+1 の区切りを 1 つずつ当てはめた。唯一解で完解した 270 問を使い、当てはめの手順と
//! 結果は `tools/README.md`、道具は `tools/fit_puzsq.py`。
use crate::Summary;
use serde_json::Value;

/// 区切りごとの、ln(手数)・ln(1 + 点の合計 / 100) の係数と切片。順に ★1|2・★2|3・★3|4・★4|5。
const CUTS: [[f64; 3]; 4] = [
    [2.7292, 1.5445, -12.2430],
    [2.6198, 1.5183, -13.6524],
    [1.8399, 1.1176, -12.2283],
    [4.2861, 1.1586, -24.4969],
];
/// ★1 と ★5 の中の小数を決める幅（区切りの点数の単位）。
const END_SPAN: f64 = 4.0;

/// 1 手の点。Puzsq Lite がスターバトルの経験値に使っている点と同じ。
/// 星のまわり・数がそろった列・残りのマスは 0 点。数え合わせ（`band`）は行・列 1 本なら 200 点、
/// 2 本以上なら 400 点。
pub fn step_points(hint: &Value) -> u32 {
    match hint["technique"].as_str().unwrap_or("") {
        "placements" => 150,
        "band" if hint["size"].as_u64().unwrap_or(1) <= 1 => 200,
        "band" => 400,
        "block" => 300,
        "tiling" | "reserve" => 400,
        "remainder" => 800,
        "enclose" => 1000,
        "count" => 1500,
        "bounds" | "overlap" | "trial" => 2000,
        _ => 0,
    }
}

/// 解いた記録のまとめから、パズルスクエアの申告難易度に合わせた難易度を返す。
/// 返す値は表示の目盛り（★n が n.00〜n.99）で、1.00〜5.99。
pub fn puzsq_rating(summary: &Summary) -> f64 {
    shown(features(summary.steps, summary.points))
}

fn features(steps: usize, points: u32) -> [f64; 2] {
    [
        (steps.max(1) as f64).ln(),
        (f64::from(points) / 100.0).ln_1p(),
    ]
}

fn shown(f: [f64; 2]) -> f64 {
    let scores = CUTS.map(|cut| cut[0] * f[0] + cut[1] * f[1] + cut[2]);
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
        // tools/fit_puzsq.py --vectors の出力（材料 2 つ => 難易度）。
        let cases: [([f64; 2], f64); 11] = [
            ([3.465736, 2.564949], 2.6344),
            ([3.850148, 3.663562], 3.6554),
            ([4.025352, 4.983607], 4.3372),
            ([4.276666, 4.564348], 4.4577),
            ([3.871201, 4.069027], 3.8270),
            ([3.496508, 4.197202], 3.6301),
            ([3.433987, 2.442347], 2.4875),
            ([3.218876, 3.218876], 2.8200),
            ([3.828641, 4.400603], 3.9201),
            ([4.043051, 5.153292], 4.4475),
            ([3.332205, 2.708050], 2.5604),
        ];
        for (f, expected) in cases {
            assert!((shown(f) - expected).abs() < 5e-4, "{f:?}");
        }
    }

    #[test]
    fn stays_in_range_and_never_drops() {
        let mut last_by_steps = 0.0;
        for steps in [1usize, 5, 20, 40, 80, 160, 400] {
            let mut last = 0.0;
            for points in [0u32, 150, 600, 2000, 8000, 40000, 200000] {
                let value = shown(features(steps, points));
                assert!((1.0..=5.99).contains(&value));
                assert!(value >= last);
                last = value;
            }
            assert!(last >= last_by_steps);
            last_by_steps = last;
        }
        assert_eq!(shown(features(1, 0)), 1.0);
        assert_eq!(shown(features(400, 200000)), 5.99);
    }

    #[test]
    fn points_follow_the_technique() {
        let points = |text: &str| step_points(&serde_json::from_str(text).unwrap());
        assert_eq!(points(r#"{"technique":"around"}"#), 0);
        assert_eq!(points(r#"{"technique":"placements"}"#), 150);
        assert_eq!(points(r#"{"technique":"band","size":1}"#), 200);
        assert_eq!(points(r#"{"technique":"band","size":3}"#), 400);
        assert_eq!(points(r#"{"technique":"enclose"}"#), 1000);
        assert_eq!(points(r#"{"technique":"trial"}"#), 2000);
    }
}
