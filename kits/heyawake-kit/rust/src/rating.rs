//! v10 difficulty from a fixed human trace and the kit's solve features.

use std::collections::BTreeMap;

use crate::board::Board;
use crate::difficulty::{difficulty, puzsq_rating_hundredths};
use crate::human::attribute::json_string;
use crate::human::driver::{self, BranchReading, LevelSummary, MaximumSlack, Move, PenaltyPosition, RegionOptions};
use crate::solver::{
    judge_with_logic, run_all, Solutions, SolveOptions, SolveOutcome, SolveStatus,
};

mod schema;
use schema::{HUMAN_NAMES, NAMED_LEVEL_NAMES, NAMED_STAGES, PACKING_NAMES, REASONS, ROOTS};

const TREES: &[u8] = include_bytes!("rating/trees.bin");
const NODE_SIZE: usize = 20;
const BASELINE: f64 = {
    assert!(TREES.len() % NODE_SIZE == 8);
    f64::from_le_bytes(*TREES.last_chunk::<8>().unwrap())
};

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

/// Human options used to train the model.
pub(crate) fn human_options() -> driver::Options {
    driver::Options {
        window_wall: driver::V7_STAGES.window_wall,
        simple_needed: driver::V7_STAGES.simple_needed,
        two_patterns: driver::V7_STAGES.two_patterns,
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

/// `difficulty` の下限と上限。表示(`rating`)は 0.50 を加えた 1.00〜5.99。
pub const DIFFICULTY_MIN: f64 = 0.50;
pub const DIFFICULTY_MAX: f64 = 5.49;

/// コーパスに複数の問題がある最小の盤面(3×3)のマス数。これより小さい盤面は学習の範囲の外。
pub const SMALL_BOARD_CELLS: i32 = 9;

/// 学習の範囲より小さい盤面の値を、1 マスの盤面 = 下限になるよう、マス数に比例して下限へ寄せる。
///
/// 予測の木は見たことのない小ささを区別できず、1 マスの盤面にも ★1 の平均に近い値を返す。
/// 9 マス以上の盤面の値は変えない。
pub fn small_board_difficulty(clamped: f64, cells: i32) -> f64 {
    if cells >= SMALL_BOARD_CELLS {
        return clamped;
    }
    let weight = f64::from((cells - 1).max(0)) / f64::from(SMALL_BOARD_CELLS - 1);
    DIFFICULTY_MIN + (clamped - DIFFICULTY_MIN) * weight
}

pub struct Rating {
    pub prediction: f64,
    pub difficulty_raw: f64,
    pub difficulty_hundredths: i32,
    pub old_hundredths: Option<i32>,
    pub human: LevelSummary,
    pub status: SolveStatus,
    /// The human trace used for this rating, when requested and complete.
    pub moves: Option<Vec<Move>>,
    solve_status: SolveStatus,
    solve_level: u8,
    board: [i32; 5],
    stall: [i32; crate::solver::TIER_COUNT as usize],
    fires: BTreeMap<&'static str, i32>,
    features: Vec<f64>,
}

pub fn rate(board: &Board) -> Result<Rating, String> {
    rate_with_region(board, RegionOptions::default())
}

pub fn rate_with_region(board: &Board, region: RegionOptions) -> Result<Rating, String> {
    let solve = run_all(
        board,
        SolveOptions {
            no_trial: true,
            ..SolveOptions::default()
        },
    );
    from_logic(board, &solve, true, false, region)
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
        self.rate_internal(board, false)
    }

    pub fn rate_with_moves(&self, board: &Board) -> Result<Option<Rating>, String> {
        self.rate_internal(
            board,
            matches!(self.solutions, Solutions::One)
                && self.outcome.status == SolveStatus::Completed,
        )
    }

    fn rate_internal(&self, board: &Board, keep_moves: bool) -> Result<Option<Rating>, String> {
        self.will_rate()
            .then(|| {
                from_logic(board, self.logic.as_ref().unwrap_or(&self.outcome), false, keep_moves, RegionOptions::default())
            })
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

fn from_logic(
    board: &Board,
    solve: &SolveOutcome,
    compare_old: bool,
    keep_moves: bool,
    region: RegionOptions,
) -> Result<Rating, String> {
    let human = driver::run_with_region(board, region)?;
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

    let packing: [f64; PACKING_NAMES.len()] = human.packing_features(board)?;
    features.extend(packing);
    let (stage_counts, levels): (_, [f64; NAMED_LEVEL_NAMES.len()]) =
        human.named_features(board, &NAMED_STAGES);
    // Preserve the existing feature order: eight counts, two levels, then HQ.
    features.extend(&stage_counts[..stage_counts.len() - 1]);
    features.extend(levels);
    features.push(stage_counts[stage_counts.len() - 1]);

    let prediction = predict(&features);
    let difficulty_raw = small_board_difficulty(
        prediction.clamp(DIFFICULTY_MIN, DIFFICULTY_MAX),
        board.cols * board.rows,
    );
    let difficulty_hundredths = (difficulty_raw * 100.0).round() as i32;
    Ok(Rating {
        prediction,
        difficulty_raw,
        difficulty_hundredths,
        old_hundredths: (compare_old && solve.status != SolveStatus::Broken)
            .then(|| puzsq_rating_hundredths(difficulty(board, solve))),
        human: human.level_summary(board),
        status: human.status,
        moves: (keep_moves && human.status == SolveStatus::Completed).then_some(human.moves),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_cell_board_sits_at_the_floor() {
        for value in [DIFFICULTY_MIN, 0.94, 2.0, DIFFICULTY_MAX] {
            assert_eq!(small_board_difficulty(value, 1), DIFFICULTY_MIN);
        }
    }

    #[test]
    fn boards_of_nine_cells_or_more_are_unchanged() {
        for cells in [9, 10, 16, 100, 2000] {
            for value in [DIFFICULTY_MIN, 0.631_234_567_891_23, 1.47, 3.141_592_653_589_793, DIFFICULTY_MAX] {
                assert_eq!(small_board_difficulty(value, cells).to_bits(), value.to_bits());
            }
        }
    }

    #[test]
    fn small_boards_move_linearly_with_cells() {
        // 5 マスはちょうど半分。
        assert!((small_board_difficulty(1.50, 5) - 1.00).abs() < 1e-12);
        let mut previous = DIFFICULTY_MIN;
        for cells in 2..=SMALL_BOARD_CELLS {
            let value = small_board_difficulty(1.50, cells);
            assert!(value > previous && value <= 1.50, "{cells}: {value}");
            previous = value;
        }
        assert_eq!(previous, 1.50);
        // 下限の値はどの大きさでも下限のまま。
        assert_eq!(small_board_difficulty(DIFFICULTY_MIN, 4), DIFFICULTY_MIN);
    }
}
