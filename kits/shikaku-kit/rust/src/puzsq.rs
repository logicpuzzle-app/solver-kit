use crate::Summary;

// Nonnegative cumulative logistic fits for the four star boundaries.
// Features and normalization match tools/fit_puzsq.py.
const CUTS: [[f64; 5]; 4] = [
    [
        0.6803393283644239,
        1.687119162879877,
        3.085122236612739,
        3.354064407034288,
        -6.719958676720816,
    ],
    [
        0.020905104780926047,
        1.7779542944094355,
        2.6321197013331266,
        2.6454948898239534,
        -8.489963749182888,
    ],
    [
        0.0,
        2.538482780918374,
        4.870100850414008,
        1.6883727918418538,
        -11.508902712950544,
    ],
    [
        0.0,
        0.5432253122547493,
        7.647875798933123,
        2.034282853873782,
        -12.531047761918035,
    ],
];

pub fn puzsq_rating(s: &Summary) -> f64 {
    let x = [
        (s.ones as f64).ln_1p(),
        s.mean_numbered_candidates.ln_1p(),
        1.0 - (s.tier1_cells + s.clues) as f64 / s.cells as f64,
        s.obvious_scarcity,
    ];
    let scores = CUTS.map(|cut| cut[..4].iter().zip(x).map(|(a, b)| a * b).sum::<f64>() + cut[4]);
    let grade = 1 + scores.iter().take_while(|&&score| score > 0.0).count();
    let part = match grade {
        1 => 1.0 + scores[0] / 4.0,
        5 => scores[3] / 4.0,
        _ => {
            let above = scores[grade - 2];
            let below = -scores[grade - 1];
            above / (above + below)
        }
    };
    grade as f64 + part.clamp(0.0, 0.99)
}
