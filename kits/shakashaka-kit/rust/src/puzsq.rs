//! Ordinal difficulty fitted to independently confirmed unique puzzles.
//! See tools/README.md for calibration and feature selection.
use crate::Summary;

// Four successive star boundaries. Final column is the intercept.
const CUTS: [[f64; 6]; 4] = [
    [
        0.0000000000,
        1.2897092959,
        3.6091510955,
        0.8097525138,
        0.4970912449,
        -12.4774971497,
    ],
    [
        0.0000000000,
        1.2262630458,
        3.7456399996,
        0.1932090767,
        0.0000000000,
        -13.8143614355,
    ],
    [
        0.0000000000,
        0.7289335213,
        5.5312478848,
        0.2283263033,
        0.0000000000,
        -14.1512825341,
    ],
    [
        1.8145718243,
        0.0379813996,
        4.1335530363,
        0.0000000000,
        1.9881923249,
        -18.5269259218,
    ],
];

pub fn puzsq_rating(s: &Summary) -> f64 {
    shown([
        (s.cells.max(1) as f64).ln(),
        (s.work as f64).ln_1p(),
        1.0 - s.initial_tier1 as f64 / s.white.max(1) as f64,
        s.tier as f64,
        (s.tier_counts[4] as f64).ln_1p(),
    ])
}

fn shown(features: [f64; 5]) -> f64 {
    let scores = CUTS.map(|cut| cut[5] + cut.iter().zip(features).map(|(c, f)| c * f).sum::<f64>());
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
        let a = shown([25f64.ln(), 5.0, 0.0, 1.0, 0.0]);
        let b = shown([100f64.ln(), 8.0, 0.5, 3.0, 0.0]);
        let c = shown([400f64.ln(), 12.0, 1.0, 5.0, 3.0]);
        assert!((1.0..=5.99).contains(&a));
        assert!(a <= b && b <= c && c <= 5.99);
    }
}
