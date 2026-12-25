use super::json_string;
use super::{Board, Move, Outcome, Seed, ShapeKey};

use super::two_patterns;
use crate::{answer_model::AnswerModel, techniques::room_patterns::u23};

pub(crate) struct RatingStages {
    pub window_wall: bool,
    pub branch_window_wall: bool,
    pub simple_needed: bool,
    pub two_patterns: bool,
    two_row_level: Option<u8>,
    hw_level: u8,
    hns_level: u8,
    h2t_immediate_level: u8,
    h2t_read_level: u8,
    hc_level: u8,
    hn_needed_level: u8,
    hn_strip_level: u8,
}

pub(crate) const V7_STAGES: RatingStages = RatingStages {
    window_wall: true,
    branch_window_wall: true,
    simple_needed: true,
    two_patterns: true,
    two_row_level: Some(2),
    hw_level: 3,
    hns_level: 4,
    h2t_immediate_level: 2,
    h2t_read_level: 3,
    hc_level: 3,
    hn_needed_level: 5,
    hn_strip_level: 6,
};

impl Move {
    fn shape_key(&self, board: &Board) -> Option<ShapeKey> {
        if let Some(residual) = &self.residual {
            return Some(residual.key.clone());
        }
        if let Seed::Room(room) = self.seed {
            return Some(ShapeKey::for_room(
                board,
                room,
                board.room(room).clue.unwrap(),
            ));
        }
        None
    }

    pub fn rated_technique(&self, board: &Board) -> (u8, usize, String, &'static str) {
        if let Some((base, name, key)) = super::virtual_rooms::display(self.stage)
            .or_else(|| super::river::display(self.stage))
        {
            return (self.level.unwrap_or(base), 0, name.into(), key);
        }
        let stage = self.stage();
        if let Some(proof) = &self.two_patterns {
            let level = if proof.immediate_without_hw() {
                V7_STAGES.h2t_immediate_level
            } else {
                V7_STAGES.h2t_read_level
            };
            return (level, 0, "2 択の形".into(), "two_way_room");
        }
        let two_row_level = || {
            V7_STAGES.two_row_level.filter(|_| {
                self.shape_key(board)
                    .as_ref()
                    .is_some_and(two_patterns::is_two_row)
            })
        };
        let rounds = self.rounds.unwrap_or(1).max(1);
        let (level, extent, name, key) = match &stage[..2] {
            "H1" => (1, 0, "基本", "basic"),
            "H2" | "H3" => {
                let size = self.shape_key(board).as_ref().map_or(0, shape_size);
                let name = if stage.starts_with("H2") {
                    "定石"
                } else {
                    "残りの形"
                };
                return (
                    two_row_level().unwrap_or_else(|| shape_level(size)),
                    size,
                    format!("{name} {size} マス"),
                    if stage.starts_with("H2") {
                        "standard"
                    } else {
                        "residual"
                    },
                );
            }
            "H4" if stage == "H4L" => (
                two_row_level().unwrap_or(6),
                0,
                "部屋と周り(長い)",
                "long_room",
            ),
            "H4" => (2, 0, "部屋と周り", "room"),
            "HC" => (V7_STAGES.hc_level, 0, "分断の予約", "reserved_cut"),
            "HW" => (V7_STAGES.hw_level, 0, "通れない窓", "blocked_window"),
            "HN" => (
                match stage {
                    "HNs" => V7_STAGES.hns_level,
                    "HN3" => V7_STAGES.hn_strip_level,
                    _ => V7_STAGES.hn_needed_level,
                },
                0,
                "領域の勘定",
                "region_count",
            ),
            "H5" => (
                match rounds {
                    1 => 4,
                    2 => 5,
                    _ => 6,
                },
                rounds,
                "短い読み",
                "short_read",
            ),
            "H6" => (
                if rounds <= 2 { 6 } else { 7 },
                rounds,
                "どっちにしても",
                "either_way",
            ),
            "H7" => (7, rounds, "1 マスの仮定", "cell_assumption"),
            "H8" => (8, 0, "場合分け", "cases"),
            "H9" => (8, 0, "全体の読み", "whole_board"),
            "HM" => (9, 0, "大部屋の最大充填", "max_packing"),
            "HP" => (9, 0, "余裕値の勘定", "slack"),
            "HQ" => (self.level.expect("region penalty level"), 0, "領域のペナルティ", "region_penalty"),
            "HX" => (10, 0, "借り(手筋で進めず)", "borrowed"),
            _ => unreachable!("unknown human stage {stage}"),
        };
        let name = if extent == 0 {
            name.to_owned()
        } else {
            format!("{name} {extent} 巡")
        };
        (level, extent, name, key)
    }
}

fn shape_size(key: &ShapeKey) -> usize {
    key.cells
        .as_ref()
        .map_or((key.a * key.b) as usize, |cells| {
            cells.iter().filter(|&&present| present).count()
        })
}

pub struct LevelSummary {
    pub max_level: u8,
    pub top: String,
    pub key: &'static str,
    pub extent: usize,
    pub levels: [usize; 10],
    pub big: usize,
    pub reads: usize,
}

impl LevelSummary {
    pub fn json(&self) -> String {
        format!(
            "{{\"max_level\":{},\"top\":{},\"levels\":{:?},\"big\":{},\"reads\":{}}}",
            self.max_level,
            json_string(&self.top),
            self.levels,
            self.big,
            self.reads,
        )
    }
}

impl Outcome {
    pub fn level_summary(&self, board: &Board) -> LevelSummary {
        let mut levels = [0; 10];
        let mut highest = None;
        let mut big = 0;
        let mut reads = 0;
        for step in &self.moves {
            let rated = step.rated_technique(board);
            levels[usize::from(rated.0) - 1] += 1;
            match &step.stage()[..2] {
                "H2" | "H3" => big = big.max(rated.1),
                "H5" | "H6" | "H7" | "H8" | "H9" => reads += 1,
                _ => {}
            }
            highest = Some(match highest {
                Some(old) => std::cmp::max(old, rated),
                None => rated,
            });
        }
        let (max_level, extent, top, key) =
            highest.unwrap_or_else(|| (1, 0, "基本".into(), "basic"));
        LevelSummary {
            max_level,
            top,
            key,
            extent,
            levels,
            big,
            reads,
        }
    }
}

impl Outcome {
    pub(crate) fn named_features<const N: usize>(
        &self,
        board: &Board,
        stages: &[&str; N],
    ) -> ([f64; N], [f64; 2]) {
        let mut counts = [0.0; N];
        let mut max_level = 0;
        let mut level_ge5 = 0;
        for step in &self.moves {
            let stage = step.stage();
            let family = if stage.starts_with("HQ") { "HQ" } else { stage };
            if let Some(column) = stages.iter().position(|&stage| stage == family) {
                counts[column] += 1.0;
                let level = step.rated_technique(board).0;
                max_level = max_level.max(level);
                level_ge5 += i32::from(level >= 5);
            }
        }
        (counts, [f64::from(max_level), f64::from(level_ge5)])
    }

    pub(crate) fn packing_features(&self, board: &Board) -> Result<[f64; 11], String> {
        let mut features = u23::Features::default();
        let mut answer = AnswerModel::new(board);
        for step in &self.moves {
            // U23 only probes room-seeded steps in these families, including H2T.
            if matches!(&step.stage()[..2], "H2" | "H3" | "H4" | "HM" | "HP" | "H9") {
                if let Seed::Room(room) = step.seed {
                    features.record(board, &answer, room);
                }
            }
            step.apply(&mut answer)?;
        }
        Ok(features.values())
    }

    pub(crate) fn rating_features(&self, board: &Board, names: &[&str]) -> Vec<f64> {
        use std::collections::HashMap;

        let mut counts = HashMap::<String, i64>::new();
        let mut slack_cache = HashMap::new();
        for step in &self.moves {
            let stage = step.stage();
            if stage.starts_with("HQ") { continue; }
            let family = match stage {
                "HN1+2" => "HN1",
                "HN3" | "HNs" | "H2T" => stage,
                _ if stage.starts_with("H1") => stage,
                _ => &stage[..2],
            };
            *counts.entry(format!("n_{family}")).or_default() += 1;
            match family {
                "H2" | "H3" | "H4" => {
                    *counts.entry("n_shape".into()).or_default() += 1;
                    if let Some(key) = step.shape_key(board) {
                        let size = shape_size(&key) as i64;
                        let slack = *slack_cache.entry(key).or_insert_with_key(|key| {
                            (independent_size(key) - i64::from(key.n)).max(0)
                        });
                        record_max(&mut counts, "size_max".into(), size);
                        record_max(&mut counts, format!("size_max_{family}"), size);
                        record_max(&mut counts, "slack_max".into(), slack);
                        thresholds(
                            &mut counts,
                            "size",
                            family,
                            size,
                            &[5, 7, 10, 13, 17, 21, 31],
                        );
                        thresholds(&mut counts, "slack", family, slack, &[1, 2, 3, 4]);
                        if matches!(stage, "H2b" | "H2c" | "H3b" | "H3c") {
                            *counts.entry("rare".into()).or_default() += 1;
                        }
                        if matches!(stage, "H2c" | "H3c") {
                            *counts.entry("rare_c".into()).or_default() += 1;
                        }
                    }
                }
                "H5" | "H6" | "H7" => {
                    let rounds = step.rounds.unwrap_or(1).max(1) as i64;
                    *counts.entry("n_read".into()).or_default() += 1;
                    record_max(&mut counts, "rnd_max".into(), rounds);
                    record_max(&mut counts, format!("rnd_max_{family}"), rounds);
                    thresholds(&mut counts, "rnd", family, rounds, &[1, 2, 3, 4, 6]);
                }
                "HM" | "HP" => {
                    let tau = if family == "HM" {
                        step.maximum.as_ref().map_or(0, super::maximum::Proof::tau)
                    } else {
                        step.penalty.as_ref().map_or(0, super::penalty::Proof::tau)
                    };
                    *counts.entry("n_tau".into()).or_default() += 1;
                    record_max(&mut counts, "tau_max".into(), tau + 1);
                    thresholds(&mut counts, "tau", family, tau, &[0, 1, 2, 3]);
                }
                _ => {}
            }
        }
        counts.insert("cells".into(), board.cell_count() as i64);
        names
            .iter()
            .map(|name| counts.get(*name).copied().unwrap_or(0) as f64)
            .collect()
    }
}

fn record_max(counts: &mut std::collections::HashMap<String, i64>, name: String, value: i64) {
    let current = counts.entry(name).or_default();
    *current = (*current).max(value);
}

fn thresholds(
    counts: &mut std::collections::HashMap<String, i64>,
    prefix: &str,
    family: &str,
    value: i64,
    cuts: &[i64],
) {
    for &cut in cuts.iter().take_while(|&&cut| cut <= value) {
        *counts.entry(format!("{prefix}{cut}")).or_default() += 1;
        *counts.entry(format!("{prefix}{cut}_{family}")).or_default() += 1;
    }
}

fn independent_size(key: &ShapeKey) -> i64 {
    let Some(cells) = &key.cells else {
        return (i64::from(key.a) * i64::from(key.b) + 1) / 2;
    };
    let (height, width) = (key.a as usize, key.b as usize);
    let (rows, columns) = (height.max(width), height.min(width));
    let index = |y, x| {
        if width <= height {
            y * width + x
        } else {
            x * width + y
        }
    };
    // Python uses the larger checkerboard class for irregular shapes wider than 12.
    if columns > 12 {
        let mut parity = [0, 0];
        for (at, &present) in cells.iter().enumerate() {
            parity[(at / width + at % width) % 2] += i64::from(present);
        }
        return parity[0].max(parity[1]);
    }
    let mask_count = 1 << columns;
    let masks: Vec<usize> = (0..mask_count)
        .filter(|mask| mask & (mask << 1) == 0)
        .collect();
    let all = mask_count - 1;
    let mut scores = vec![-1; mask_count];
    scores[0] = 0;
    for y in 0..rows {
        let allowed = (0..columns)
            .filter(|&x| cells[index(y, x)])
            .map(|x| 1 << x)
            .sum::<usize>();
        // Compute the best previous row contained in each mask, then query
        // the complement of the new row to exclude vertical neighbours.
        for x in 0..columns {
            let bit = 1 << x;
            for mask in 0..mask_count {
                if mask & bit != 0 {
                    scores[mask] = scores[mask].max(scores[mask ^ bit]);
                }
            }
        }
        let mut next = vec![-1; mask_count];
        for &mask in &masks {
            if mask & !allowed == 0 {
                next[mask] = scores[all ^ mask] + i64::from(mask.count_ones());
            }
        }
        scores = next;
    }
    scores.into_iter().max().unwrap()
}

pub(super) fn shape_level(open: usize) -> u8 {
    match open {
        0..=9 => 2,
        10..=16 => 3,
        17..=20 => 5,
        21..=30 => 6,
        _ => 8,
    }
}
