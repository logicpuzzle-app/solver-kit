//! Model v1: four ordinal logistic cuts, calibrated by stratified
//! five-fold validation. Features and coefficients match tools/fit_puzsq.py.
use crate::Summary;

const CUTS: [[f64; 28]; 4] = [
    [
        0.7701821804663355,
        0.0,
        0.029820402118511488,
        0.22570793047826573,
        0.22327153932021185,
        1.238214630961437,
        0.4114637773653165,
        0.6100756857960984,
        0.0,
        0.6038504407907086,
        0.2108493373206418,
        0.5962382822812128,
        0.5293801357866837,
        0.4033746554871142,
        0.700646060533529,
        0.1940412109896838,
        0.0,
        0.0,
        0.41436916115109645,
        0.0,
        1.1256144286491503,
        0.8121887204357232,
        1.6263304135493837,
        1.0903768997872798,
        0.0,
        0.5171945874766921,
        0.034141113502911075,
        -6.66369888130057,
    ],
    [
        0.23052633069889084,
        0.0,
        0.0,
        0.14946573686644543,
        0.20764092812793017,
        2.1586377245387824,
        0.17580655164461512,
        0.6234980333001872,
        0.03850128899688266,
        0.23101637630513167,
        0.30277193268909885,
        0.16389266108402475,
        0.23667776945418045,
        0.5401677602963504,
        3.582817141094763,
        0.04013506388288931,
        0.0,
        0.0,
        0.40183533432425567,
        0.1532356378180241,
        2.1214733904217913,
        3.458502285687416,
        0.8195115984868047,
        0.5938385138791419,
        0.0,
        1.668574474358919,
        0.0,
        -7.257331876352884,
    ],
    [
        0.0,
        0.0,
        0.4403000343080058,
        0.03825762143873066,
        0.33857900088254955,
        4.441569787900703,
        0.11656460185564473,
        0.8087158985465374,
        0.4634931967641419,
        0.1639317190484793,
        0.5509685528303622,
        0.07044987611053095,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.08049611397717887,
        0.17859825645248784,
        0.3431164413015792,
        4.175807853795096,
        0.09496157692453246,
        2.0886337133000077,
        0.0,
        3.428492174245633,
        0.052251140855399336,
        -8.53507013518671,
    ],
    [
        0.09173072534237117,
        0.0,
        0.0,
        0.39784757293387624,
        0.2709974385199953,
        1.1055963694244055,
        0.0,
        0.4953047295256996,
        0.22068771364677972,
        0.0,
        0.32975989211468787,
        0.0,
        0.0,
        0.11495735839763856,
        0.0,
        0.3683734068291248,
        0.0,
        0.24005488256485535,
        0.0,
        0.027751036755378728,
        2.231201995247647,
        3.1146774122846637,
        0.5309628403303855,
        0.6156942405779766,
        0.0,
        0.0,
        0.19938559868578395,
        -9.803709158391014,
    ],
];
const FRACTION_MIX: f64 = 1.0;

pub fn puzsq_rating(s: &Summary) -> f64 {
    let edges = s.edges.max(1) as f64;
    let cells = s.cells.max(1) as f64;
    let steps = s.steps.max(1) as f64;
    let mut tier_edges = [0usize; 7];
    for (info, &n) in crate::techniques().iter().zip(&s.technique_edges) {
        tier_edges[info.tier as usize - 1] += n;
    }
    let features = [
        (s.cells as f64).ln(),
        s.edges.saturating_sub(s.technique_edges.iter().sum()) as f64 / edges,
        (s.max_shape_size as f64).ln_1p(),
        (s.paired_shape_steps as f64).ln_1p(),
        (s.leftover_shape_steps as f64).ln_1p(),
        s.tier_counts[3..].iter().sum::<usize>() as f64 / steps,
        (s.technique_counts[1] as f64).ln_1p(),
        (s.technique_counts[4] as f64).ln_1p(),
        (s.technique_counts[7] as f64).ln_1p(),
        (s.technique_counts[9] as f64).ln_1p(),
        (s.technique_counts[10] as f64).ln_1p(),
        (s.technique_counts[13] as f64).ln_1p(),
        (s.technique_counts[16] as f64).ln_1p(),
        (s.technique_counts[24] as f64).ln_1p(),
        (s.technique_counts[35] as f64).ln_1p(),
        (s.technique_counts[38] as f64).ln_1p(),
        (cells / s.color_groups.max(1) as f64).ln(),
        s.mean_number.ln_1p(),
        (s.multi_shape_steps as f64).ln_1p(),
        (s.large_shape_steps as f64).ln_1p(),
        1.0 - s.tier1_edges as f64 / edges,
        tier_edges[4..].iter().sum::<usize>() as f64 / edges,
        1.0 - s.tier2_prefix_edges as f64 / edges,
        1.0 - s.tier3_prefix_edges as f64 / edges,
        (s.partial_steps as f64).ln_1p(),
        s.partial_edges as f64 / edges,
        (s.long_read_nodes as f64).ln_1p(),
    ];

    let scores = CUTS.map(|cut| {
        cut[..features.len()]
            .iter()
            .zip(features)
            .fold(cut[features.len()], |sum, (a, b)| sum + a * b)
    });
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
    }
    .clamp(0.0, 0.99);
    let expected: f64 = scores
        .iter()
        .map(|&score| 1.0 / (1.0 + (-score).exp()))
        .sum();
    let ordinal = 1.0 / (1.0 + (-4.0 * (expected - (grade - 1) as f64)).exp());
    grade as f64 + ((1.0 - FRACTION_MIX) * part + FRACTION_MIX * ordinal).clamp(0.0, 0.99)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{puzzlink, solve, summary, Limits};

    #[test]
    fn fitted_vectors() {
        let listing = include_str!("../../testdata/own-extra.tsv");
        for (index, expected) in [
            (13, 2.2873752388716766),
            (32, 1.6413078166614443),
            (84, 1.8789772685695993),
            (108, 4.244555379733358),
        ] {
            let (_, url) = listing
                .lines()
                .nth(index)
                .unwrap()
                .split_once('\t')
                .unwrap();
            let p = puzzlink::parse(url).unwrap();
            let s = summary(&p, &solve(&p, &Limits::default()));
            assert!((puzsq_rating(&s) - expected).abs() < 1e-9);
        }
    }
}
