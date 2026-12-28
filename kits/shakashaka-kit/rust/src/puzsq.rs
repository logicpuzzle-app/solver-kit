//! Ordinal difficulty fitted to independently confirmed unique puzzles.
//! See tools/README.md for calibration and feature selection.
use crate::Summary;

// Four successive star boundaries. Final column is the intercept.
const CUTS: [[f64; 7]; 4] = [
    [
        0.0143662251,
        0.0000000000,
        0.0000000000,
        1.6447761056,
        1.2463804032,
        2.8493149940,
        -8.3100965854,
    ],
    [
        0.9101887182,
        0.0000000000,
        0.3394828869,
        0.5376168268,
        0.8865754514,
        2.7243628481,
        -10.0127485104,
    ],
    [
        4.6137590788,
        0.0000000000,
        0.0000000000,
        0.0713352538,
        0.6413994996,
        4.8393835319,
        -10.8792844062,
    ],
    [
        2.0578681111,
        0.0000000000,
        0.6645126227,
        0.6080143280,
        0.8243408889,
        1.8137912920,
        -17.1145251904,
    ],
];

pub fn puzsq_rating(s: &Summary) -> f64 {
    shown([
        u8::from(s.state != crate::State::Solved) as f64,
        (s.cells.max(1) as f64).ln(),
        (s.tier_counts[0] as f64).ln_1p(),
        (s.tier_counts[2] as f64).ln_1p(),
        (s.work as f64).ln_1p(),
        1.0 - s.initial_tier1 as f64 / s.white.max(1) as f64,
    ])
}

fn shown(features: [f64; 6]) -> f64 {
    let scores = CUTS.map(|cut| cut[6] + cut.iter().zip(features).map(|(c, f)| c * f).sum::<f64>());
    let grade = 1 + scores.iter().take_while(|&&score| score > 0.0).count();
    let part = match grade {
        1 => 1.0 + scores[0] / 4.0,
        5 => scores[3] / 4.0,
        _ => {
            let above = scores[grade - 2];
            let below = -scores[grade - 1];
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
    fn range_and_monotonicity() {
        let a = shown([0.0, 25f64.ln(), 0.0, 0.0, 5.0, 0.0]);
        let b = shown([0.0, 100f64.ln(), 1.0, 1.0, 8.0, 0.5]);
        let c = shown([1.0, 400f64.ln(), 3.0, 3.0, 12.0, 1.0]);
        assert!((1.0..=5.99).contains(&a));
        assert!(a <= b && b <= c && c <= 5.99);
    }
}
