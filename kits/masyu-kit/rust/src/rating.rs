//! 難易度(学習したモデル。v3 から)。人が解く順の記録・いまの解き方の内訳・盤面の大きさから、
//! 学習した木の集まりで出す。
//!
//! 学習の道具は `tools/train_rating.py`。特徴の並びは [`FEATURE_NAMES`] で、
//! 木のファイル(`rating/trees.bin`)と一緒に作り直す。
//!
//! 値を出すのは完解した問題だけ。解けなかった問題と矛盾した問題は
//! これまでの式(`difficulty::puzsq_rating_hundredths`)のままにする。

use crate::board::{Board, NO_EDGE, WHITE};
use crate::difficulty::{difficulty, puzsq_rating_hundredths, LEVEL_SCALE};
use crate::human::{
    solve_human, HumanOptions, HumanOutcome, Step, KIND_COUNT, KIND_READ_EDGE, KIND_READ_PEARL,
    KIND_READ_WIDE_EDGE, KIND_READ_WIDE_PEARL, KIND_SMALL_LOOP, KIND_WIDE,
};
use crate::reasons::{
    CONNECTIVITY, CUT_PARITY, DEGREE, INOUT, PASSAGE, PEARL_BASIC, PEARL_CASES, PINCH,
    REGION_PARITY, SMALL_LOOP_BAN, TRIAL_ANY_CASE, TRIAL_CONTRADICTION, WHITE_NEIGHBOURS,
};
use crate::solver::{SolveOutcome, SolveStatus};

mod schema;
use schema::ROOTS;

const TREES: &[u8] = include_bytes!("rating/trees.bin");
const NODE_SIZE: usize = 20;

pub const RATING_MIN: i32 = 50;
pub const RATING_MAX: i32 = 549;

const REASONS: [&str; 13] = [
    PEARL_BASIC,
    DEGREE,
    SMALL_LOOP_BAN,
    WHITE_NEIGHBOURS,
    CONNECTIVITY,
    CUT_PARITY,
    REGION_PARITY,
    PEARL_CASES,
    TRIAL_CONTRADICTION,
    TRIAL_ANY_CASE,
    PASSAGE,
    INOUT,
    PINCH,
];

const KIND_NAMES: [&str; KIND_COUNT] = [
    "basic", "wnb", "sloop", "conn", "cut", "region", "passage", "pinch", "inout", "rpearl",
    "redge", "wpearl", "wedge",
];

pub const FEATURE_COUNT: usize = 104;

/// 特徴の名前。並びは `features` と同じ。
pub fn feature_names() -> Vec<String> {
    let mut names: Vec<String> = [
        "cells",
        "pearls",
        "whites",
        "blacks",
        "density",
        "white_frac",
        "long_side",
        "s_level",
        "s_passes",
        "s_work",
        "s_trial",
        "s_nested",
        "s_pure_unknown",
        "s_shallow_unknown",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for i in 0..REASONS.len() {
        names.push(format!("s_reason{}", i));
    }
    names.extend(
        ["h_steps", "loop", "turns", "turn_frac", "loop_frac"]
            .iter()
            .map(|s| s.to_string()),
    );
    for k in KIND_NAMES {
        names.push(format!("h_n_{}", k));
        names.push(format!("h_e_{}", k));
    }
    names.extend(
        [
            "h_w_meaninv",
            "h_w1",
            "h_w1_frac",
            "h_d_mean",
            "h_d_sumsqrt",
            "h_jump3",
            "h_jump5",
            "h_sl_sum",
            "h_sl_max",
            "h_sl_ge20",
            "h_sl_sumsqrt",
            "r_n",
            "r_max",
            "r_sum",
            "r_sumsqrt",
            "r_lv0",
            "r_lv1",
            "r_lv2",
            "r_lv3_4",
            "r_lv5_8",
            "r_lv9",
            "r_ge2",
            "r_ge3",
            "r_ge5",
            "r_cost",
            "r_costmax",
            "r_minw",
            "r_meaninvw",
            "r_w1",
            "r_hard_w",
            "w_n",
            "w_max",
            "w_sum",
            "w_ge3",
            "w_cost",
            "h_hard",
            "h_stall1",
            "h_stall3",
            "h_stall6",
            "h_stall_r2",
            "h_stall8",
            "h_peak",
            "h_peak2",
            "h_peak3",
            "h_stop_left",
            "h_out_of_budget",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    names
}

/// 1 歩の難しさを 1 本の物差しにする(手筋の種類と読みの深さ)。
fn step_score(s: &Step) -> f64 {
    match s.kind {
        kind if kind < KIND_WIDE => f64::from(kind),
        kind if kind < KIND_READ_PEARL => 3.0,
        KIND_READ_PEARL | KIND_READ_EDGE => 4.0 + f64::from(s.trace.min(20)),
        _ => 30.0 + f64::from(s.trace.min(20)),
    }
}

pub fn features(board: &Board, outcome: &SolveOutcome, human: &HumanOutcome) -> Vec<f64> {
    let mut f: Vec<f64> = Vec::with_capacity(FEATURE_COUNT);
    let cells = board.cell_count() as f64;
    let pearls = board.pearls().len() as f64;
    let whites = board.pearls().iter().filter(|&&(_, c)| c == WHITE).count() as f64;
    f.push(cells);
    f.push(pearls);
    f.push(whites);
    f.push(pearls - whites);
    f.push(pearls / cells);
    f.push(whites / pearls.max(1.0));
    f.push(board.cols.max(board.rows) as f64);

    f.push(f64::from(outcome.level));
    f.push(f64::from(outcome.passes));
    f.push(f64::from(difficulty(outcome) % LEVEL_SCALE));
    f.push(f64::from(outcome.stats.deductions));
    f.push(f64::from(outcome.stats.nested_deductions));
    f.push(f64::from(outcome.stats.pure_unknown));
    f.push(f64::from(outcome.stats.shallow_unknown));
    for reason in REASONS {
        f.push(f64::from(
            outcome.recorder.counts.get(reason).copied().unwrap_or(0),
        ));
    }

    let steps = &human.steps;
    let edges = board.edge_count() as f64;
    let line_total = f64::from(outcome.answer.line_total());
    let turns = (0..board.cell_count())
        .filter(|&c| {
            let i = board.incident(c);
            let line = |d: usize| i[d] != NO_EDGE && outcome.answer.is_line(i[d]);
            outcome.answer.line_count(c) == 2 && !(line(0) && line(2)) && !(line(1) && line(3))
        })
        .count() as f64;
    f.push(steps.len() as f64);
    f.push(line_total);
    f.push(turns);
    f.push(turns / line_total.max(1.0));
    f.push(line_total / cells);

    for kind in 0..KIND_COUNT as u8 {
        let mut n = 0.0;
        let mut e = 0.0;
        for s in steps.iter().filter(|s| s.kind == kind) {
            n += 1.0;
            e += f64::from(s.edges);
        }
        f.push(n);
        f.push(e);
    }

    // 使える場所の数(盤面全体を見る手筋まで)。
    let ladder: Vec<&Step> = steps.iter().filter(|s| s.kind < KIND_READ_PEARL).collect();
    let count = |pred: &dyn Fn(&Step) -> bool| steps.iter().filter(|s| pred(s)).count() as f64;
    let w_inv: f64 = ladder.iter().map(|s| 1.0 / f64::from(s.width.max(1))).sum();
    let w1 = ladder.iter().filter(|s| s.width == 1).count() as f64;
    let ladder_n = (ladder.len() as f64).max(1.0);
    f.push(if ladder.is_empty() {
        0.0
    } else {
        w_inv / ladder_n
    });
    f.push(w1);
    f.push(w1 / ladder_n);

    // 直前の場所からの距離(マス)。最初の 1 歩は数えない。
    let dist: Vec<f64> = steps
        .iter()
        .skip(1)
        .map(|s| f64::from(s.dist) / 2.0)
        .collect();
    let dist_n = (dist.len() as f64).max(1.0);
    f.push(dist.iter().sum::<f64>() / dist_n);
    f.push(dist.iter().map(|d| d.sqrt()).sum());
    f.push(dist.iter().filter(|&&d| d >= 3.0).count() as f64);
    f.push(dist.iter().filter(|&&d| d >= 5.0).count() as f64);

    // 小ループ禁でたどった線の長さ。
    let traced: Vec<f64> = steps
        .iter()
        .filter(|s| s.kind == KIND_SMALL_LOOP)
        .map(|s| f64::from(s.trace))
        .collect();
    f.push(traced.iter().sum());
    f.push(traced.iter().cloned().fold(0.0, f64::max));
    f.push(traced.iter().filter(|&&t| t >= 20.0).count() as f64);
    f.push(traced.iter().map(|t| t.sqrt()).sum());

    // 近くだけの読み。
    let near: Vec<&Step> = steps
        .iter()
        .filter(|s| s.kind == KIND_READ_PEARL || s.kind == KIND_READ_EDGE)
        .collect();
    let level = |s: &&Step| f64::from(s.trace);
    let in_range = |lo: u16, hi: u16| {
        near.iter()
            .filter(|s| s.trace >= lo && s.trace <= hi)
            .count() as f64
    };
    f.push(near.len() as f64);
    f.push(near.iter().map(level).fold(0.0, f64::max));
    f.push(near.iter().map(level).sum());
    f.push(near.iter().map(|s| level(s).sqrt()).sum());
    f.push(in_range(0, 0));
    f.push(in_range(1, 1));
    f.push(in_range(2, 2));
    f.push(in_range(3, 4));
    f.push(in_range(5, 8));
    f.push(in_range(9, u16::MAX));
    f.push(in_range(2, u16::MAX));
    f.push(in_range(3, u16::MAX));
    f.push(in_range(5, u16::MAX));
    f.push(near.iter().map(|s| f64::from(s.cost)).sum());
    f.push(near.iter().map(|s| f64::from(s.cost)).fold(0.0, f64::max));
    f.push(near.iter().map(|s| f64::from(s.width)).fold(99.0, f64::min));
    f.push(if near.is_empty() {
        0.0
    } else {
        near.iter()
            .map(|s| 1.0 / f64::from(s.width.max(1)))
            .sum::<f64>()
            / near.len() as f64
    });
    f.push(near.iter().filter(|s| s.width <= 1).count() as f64);
    f.push(near.iter().filter(|s| s.trace >= 2 && s.width <= 2).count() as f64);

    // 盤面全体を見る手筋まで使う読み。
    let wide: Vec<&Step> = steps
        .iter()
        .filter(|s| s.kind == KIND_READ_WIDE_PEARL || s.kind == KIND_READ_WIDE_EDGE)
        .collect();
    f.push(wide.len() as f64);
    f.push(wide.iter().map(level).fold(0.0, f64::max));
    f.push(wide.iter().map(level).sum());
    f.push(wide.iter().filter(|s| s.trace >= 3).count() as f64);
    f.push(wide.iter().map(|s| f64::from(s.cost)).sum());

    f.push(count(&|s| s.kind >= KIND_WIDE));

    // はじめて難しい手が要った時点で残っていた辺の割合。
    let first = |pred: &dyn Fn(&Step) -> bool| {
        steps
            .iter()
            .find(|s| pred(s))
            .map_or(0.0, |s| f64::from(s.unknown) / edges)
    };
    f.push(first(&|s| s.kind >= 1));
    f.push(first(&|s| s.kind >= KIND_WIDE));
    f.push(first(&|s| s.kind >= KIND_READ_PEARL));
    f.push(first(&|s| {
        s.kind >= KIND_READ_WIDE_PEARL || (s.kind >= KIND_READ_PEARL && s.trace >= 2)
    }));
    f.push(first(&|s| s.kind >= KIND_READ_WIDE_PEARL));

    let mut scores: Vec<f64> = steps.iter().map(step_score).collect();
    scores.sort_by(|a, b| b.partial_cmp(a).unwrap());
    for i in 0..3 {
        f.push(scores.get(i).copied().unwrap_or(0.0));
    }

    f.push(if human.status == SolveStatus::Completed {
        0.0
    } else {
        human.answer.unknown_count() as f64 / edges
    });
    f.push(if human.out_of_budget { 1.0 } else { 0.0 });

    debug_assert_eq!(f.len(), FEATURE_COUNT);
    f
}

/// 木の集まりの出力(補正した申告 ★ の物差し)。
pub fn predict(features: &[f64]) -> f64 {
    let baseline = f64::from_le_bytes(TREES[TREES.len() - 8..].try_into().unwrap());
    let mut value = baseline;
    for root in ROOTS {
        let mut index = root;
        loop {
            let start = index * NODE_SIZE;
            let node = &TREES[start..start + NODE_SIZE];
            let threshold = f64::from_le_bytes(node[..8].try_into().unwrap());
            let feature = i32::from_le_bytes(node[8..12].try_into().unwrap());
            if feature < 0 {
                value += threshold;
                break;
            }
            let child = if features[feature as usize] <= threshold {
                12
            } else {
                16
            };
            index = u32::from_le_bytes(node[child..child + 4].try_into().unwrap()) as usize;
        }
    }
    value
}

/// レーティングを 1/100 単位の整数で返す(50〜549)。表示は +0.5。
pub fn rating_hundredths(board: &Board, outcome: &SolveOutcome) -> i32 {
    if outcome.status != SolveStatus::Completed {
        return puzsq_rating_hundredths(difficulty(outcome));
    }
    let human = solve_human(board, &HumanOptions::default());
    rating_from(board, outcome, &human)
}

pub fn rating_from(board: &Board, outcome: &SolveOutcome, human: &HumanOutcome) -> i32 {
    let value = predict(&features(board, outcome, human));
    ((value * 100.0).round() as i32).clamp(RATING_MIN, RATING_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzlink::decode_url;
    use crate::solver::{run_all, SolveOptions};

    #[test]
    fn names_match_the_feature_count() {
        assert_eq!(feature_names().len(), FEATURE_COUNT);
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        let human = solve_human(&board, &HumanOptions::default());
        assert_eq!(features(&board, &outcome, &human).len(), FEATURE_COUNT);
    }

    #[test]
    fn the_model_file_is_whole() {
        assert_eq!(TREES.len() % NODE_SIZE, 8);
        let nodes = TREES.len() / NODE_SIZE;
        assert!(ROOTS.iter().all(|&r| r < nodes.max(1)));
    }

    #[test]
    fn the_sample_rating_is_pinned() {
        // 特徴の並びと木のファイルがずれると、この値が変わる。
        // モデルを作り直したら(tools/train_rating.py fit --export)ここも直す。
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert_eq!(rating_hundredths(&board, &outcome), 120);
    }

    #[test]
    fn an_unsolved_board_keeps_the_old_scale() {
        // 丸のない盤面は解が 1 つに決まらない。モデルは使わず、これまでの式の値。
        let board = Board::new(4, 4, vec![0; 16]).unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        assert_eq!(outcome.status, SolveStatus::Stopped);
        assert_eq!(
            rating_hundredths(&board, &outcome),
            puzsq_rating_hundredths(difficulty(&outcome))
        );
    }

    #[test]
    fn a_solved_puzzle_gets_a_rating_in_range() {
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        let rating = rating_hundredths(&board, &outcome);
        assert!((RATING_MIN..=RATING_MAX).contains(&rating));
    }
}
