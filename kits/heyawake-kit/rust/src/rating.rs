//! v6 difficulty from a fixed human trace and the kit's solve features.

use std::collections::BTreeMap;

use crate::board::Board;
use crate::difficulty::{difficulty, puzsq_rating_hundredths};
use crate::human::attribute::json_string;
use crate::human::driver::{self, BranchReading, LevelSummary, MaximumSlack, PenaltyPosition};
use crate::solver::{
    judge_with_logic, run_all, Solutions, SolveOptions, SolveOutcome, SolveStatus,
};

mod schema;
use schema::{BASELINE, HUMAN_NAMES, REASONS, ROOTS};

const TREES: &[u8] = include_bytes!("rating/trees.bin");
const NODE_SIZE: usize = 20;

fn predict(features: &[f64]) -> f64 {
    let mut value = BASELINE;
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

/// Human options used to train the model. HC and HN run at the root of the human trace.
pub(crate) fn human_options() -> driver::Options {
    driver::Options {
        no_trial: true,
        branch: BranchReading::H4,
        rounds: 8,
        u8c: 5,
        penalty: PenaltyPosition::Early,
        maximum_slack: Some(MaximumSlack::All),
        budget: Some(3_500_000_000),
        nested_near: true,
        ..driver::Options::default()
    }
}

pub struct Rating {
    pub prediction: f64,
    pub difficulty_raw: f64,
    pub difficulty_hundredths: i32,
    pub old_hundredths: Option<i32>,
    pub human: LevelSummary,
    pub status: SolveStatus,
    solve_status: SolveStatus,
    solve_level: u8,
    board: [i32; 5],
    stall: [i32; crate::solver::TIER_COUNT as usize],
    fires: BTreeMap<&'static str, i32>,
    features: Vec<f64>,
}

pub fn rate(board: &Board) -> Result<Rating, String> {
    let solve = run_all(
        board,
        SolveOptions {
            no_trial: true,
            ..SolveOptions::default()
        },
    );
    from_logic(board, &solve, true)
}

/// 解の判定までの結果。難易度は [`Judged::rate`] であとから測れる(画面は答えを先に出す)。
pub struct Judged {
    pub outcome: SolveOutcome,
    pub solutions: Solutions,
    /// 答えに仮置きを使ったときの、仮置きなしの記録。難易度の特徴はこちらから作る。
    logic: Option<SolveOutcome>,
}

/// 解いて、解の個数を決めるところまで。難易度の測定(人間の順の解き直し)は含まない。
pub fn judge_first(board: &Board, max_nodes: u64) -> Judged {
    let (outcome, solutions, logic) = judge_with_logic(board, SolveOptions::default(), max_nodes);
    Judged {
        outcome,
        solutions,
        logic,
    }
}

impl Judged {
    /// 一意でないと分かった盤面では難易度を測らない。
    pub fn will_rate(&self) -> bool {
        self.solutions.may_be_unique()
    }

    pub fn rate(&self, board: &Board) -> Result<Option<Rating>, String> {
        self.will_rate()
            .then(|| from_logic(board, self.logic.as_ref().unwrap_or(&self.outcome), false))
            .transpose()
    }
}

/// Keep the judge's solution and reuse its trial-free trace for rating.
pub fn judge_and_rate(
    board: &Board,
    max_nodes: u64,
) -> Result<(SolveOutcome, Solutions, Option<Rating>), String> {
    let judged = judge_first(board, max_nodes);
    let rating = judged.rate(board)?;
    Ok((judged.outcome, judged.solutions, rating))
}

fn from_logic(board: &Board, solve: &SolveOutcome, compare_old: bool) -> Result<Rating, String> {
    let human = driver::run(board)?;
    let mut features = human.rating_features(board, HUMAN_NAMES);

    let clued = board.clue_rooms();
    let board_fields = [
        board.cols,
        board.rows,
        board.rooms.len() as i32,
        clued.len() as i32,
        clued.iter().map(|&(_, n)| n).sum(),
    ];
    features.push(f64::from(solve.level));
    features.extend(board_fields.map(f64::from));
    features.extend(solve.stats.stall.map(f64::from));

    let fires: BTreeMap<_, _> = solve
        .recorder
        .counts
        .iter()
        .map(|(&k, &v)| (k, v))
        .collect();
    let total = fires.values().map(|&n| i64::from(n)).sum::<i64>().max(1) as f64;
    let counts = REASONS
        .iter()
        .map(|key| f64::from(fires.get(key).copied().unwrap_or(0)));
    features.extend(counts.clone());
    features.extend(counts.map(|count| count / total));

    let prediction = predict(&features);
    let difficulty_raw = prediction.clamp(0.50, 5.49);
    let difficulty_hundredths = (difficulty_raw * 100.0).round() as i32;
    Ok(Rating {
        prediction,
        difficulty_raw,
        difficulty_hundredths,
        old_hundredths: (compare_old && solve.status != SolveStatus::Broken)
            .then(|| puzsq_rating_hundredths(difficulty(board, solve))),
        human: human.level_summary(board),
        status: human.status,
        solve_status: solve.status,
        solve_level: solve.level,
        board: board_fields,
        stall: solve.stats.stall,
        fires,
        features,
    })
}

impl Rating {
    pub fn json(&self, id: Option<&str>, include_features: bool) -> String {
        let decimal = |n: i32| format!("{}.{:02}", n / 100, n % 100);
        let id = id.map_or_else(String::new, |id| format!("\"id\":{},", json_string(id)));
        let old = self.old_hundredths.map_or_else(|| "null".into(), decimal);
        let diagnostic = if include_features {
            let fires = self
                .fires
                .iter()
                .map(|(key, count)| format!("{}:{count}", json_string(key)))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                ",\"features\":{:?},\"solve\":{{\"status\":\"{:?}\",\"level\":{},\"board\":{:?},\"stall\":{:?},\"fires\":{{{fires}}}}}",
                self.features, self.solve_status, self.solve_level, self.board, self.stall,
            )
        } else {
            String::new()
        };
        format!(
            concat!(
                "{{{id}\"difficulty\":{},\"rating\":{},\"old\":{old},",
                "\"difficulty_raw\":{:?},\"prediction\":{:?},\"max_level\":{},\"top\":{},",
                "\"big\":{},\"reads\":{},\"status\":\"{:?}\"{diagnostic}}}"
            ),
            decimal(self.difficulty_hundredths),
            decimal(self.difficulty_hundredths + 50),
            self.difficulty_raw,
            self.prediction,
            self.human.max_level,
            json_string(&self.human.top),
            self.human.big,
            self.human.reads,
            self.status,
            id = id,
            old = old,
            diagnostic = diagnostic,
        )
    }
}
