use crate::{solver::*, State, Summary};

// Feature order retained from the fitted model.
const FIT_ORDER: [usize; 19] = [
    ROOM_FULL,
    ROOM_EXACT,
    SQUARE,
    ROOM_COMMON,
    SAME_SHAPE,
    NEIGHBOUR,
    BLACK_CUT,
    READ_ROOM,
    READ_SQUARE,
    READ_CONNECT,
    ROOM_PAIR,
    TRIAL,
    NESTED_TRIAL,
    REACH,
    ROOM_PARTITION,
    SHORT_READ,
    READ_SHAPE,
    SHAPE_EXIT,
    SQUARE_PAIR,
];

// Coefficients fitted by tools/fit_puzsq.py, in the selected feature order.
const FEATURES: [usize; 14] = [0, 2, 4, 6, 9, 10, 12, 17, 19, 22, 29, 30, 32, 34];
const CUTS: [[f64; 15]; 4] = [
    [
        5.924824595344,
        0.474070389139,
        0.938223743507,
        1.111038220639,
        1.171538361366,
        0.405310216864,
        4.262691301982,
        2.660291693021,
        0.000000000000,
        1.505991383006,
        1.979413753934,
        0.146255219297,
        1.797271811955,
        0.704341600087,
        -10.213064901540,
    ],
    [
        3.558574094453,
        0.081361975009,
        0.786298095025,
        1.053378532504,
        1.256784803171,
        0.000000000000,
        0.000000000000,
        0.214492605184,
        0.000000000000,
        1.869506451914,
        0.376036963229,
        6.790795675368,
        0.814509722200,
        0.499397512187,
        -8.802733281109,
    ],
    [
        3.035378751333,
        0.000000000000,
        0.486824053147,
        0.941513473275,
        1.540726306811,
        0.000000000000,
        2.122885300185,
        0.763327629200,
        0.000000000000,
        0.509713108646,
        0.668345784540,
        1.888806167255,
        0.429593646021,
        0.717645045452,
        -10.671556105893,
    ],
    [
        0.000000000000,
        0.489654217174,
        0.000000000000,
        0.293805957505,
        0.000000000000,
        0.000000000000,
        10.288803664613,
        0.430021725644,
        0.814776878791,
        0.000000000000,
        0.832246986916,
        0.711948926691,
        0.000000000000,
        0.000000000000,
        -19.750825989073,
    ],
];

pub fn puzsq_rating(s: &Summary) -> f64 {
    let mut all = [0.0; 37];
    all[0] = if s.state == State::Solved { 0.0 } else { 1.0 };
    all[1] = (s.cells.max(1) as f64).ln();
    for (i, &n) in s.tier_counts.iter().enumerate() {
        all[i + 2] = (n as f64).ln_1p();
    }
    all[9] = (s.rooms.max(1) as f64).ln();
    all[10] = (s.max_room.max(1) as f64).ln();
    all[11] = s.mean_room.max(1.0).ln();
    all[12] = 1.0 - s.tier1_cells as f64 / s.cells.max(1) as f64;
    all[13] = (s.rooms4 as f64).ln_1p();
    all[14] = (s.rooms5_6 as f64).ln_1p();
    for (i, &n) in s.read_rounds.iter().enumerate() {
        all[15 + i] = (n as f64).ln_1p();
    }
    for (i, &rank) in FIT_ORDER.iter().enumerate() {
        let n = s.technique_counts[rank];
        all[18 + i] = (n as f64).ln_1p();
    }
    let scores = CUTS.map(|cut| {
        FEATURES
            .iter()
            .enumerate()
            .fold(cut[FEATURES.len()], |score, (i, &feature)| {
                score + cut[i] * all[feature]
            })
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
    };
    grade as f64 + part.clamp(0.0, 0.99)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{puzzlink, solve, summary, Limits};

    #[test]
    fn fitted_vectors() {
        let p = puzzlink::parse("lits/4/1/0").unwrap();
        let mut s = summary(&p, &solve(&p, &Limits::default()));
        let cases = [
            (
                false,
                100,
                [15, 12, 5, 2, 3, 1, 0],
                15,
                10,
                20,
                [2, 1, 1],
                [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
                4.0955895733,
            ),
            (
                true,
                256,
                [20, 8, 4, 1, 3, 5, 2],
                32,
                15,
                15,
                [1, 1, 2],
                [
                    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
                ],
                4.8025627228,
            ),
            (
                false,
                16,
                [5, 0, 0, 0, 0, 0, 0],
                4,
                4,
                16,
                [0, 0, 0],
                [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                1.0000000000,
            ),
        ];
        for (stuck, cells, tiers, rooms, max_room, first, rounds, counts, expected) in cases {
            s.state = if stuck { State::Stuck } else { State::Solved };
            s.cells = cells;
            s.tier_counts = tiers;
            s.rooms = rooms;
            s.max_room = max_room;
            s.mean_room = cells as f64 / rooms as f64;
            s.tier1_cells = first;
            s.rooms4 = 0;
            s.rooms5_6 = 0;
            s.read_rounds = rounds;
            for (rank, count) in FIT_ORDER.into_iter().zip(counts) {
                s.technique_counts[rank] = count;
            }
            assert!((puzsq_rating(&s) - expected).abs() < 1e-8);
        }
    }
}
