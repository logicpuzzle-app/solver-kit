// RatingSummary.ts, HashiBoard.ts (analyzeDifficulty)
use crate::{
    board::Solver,
    cut_edges,
    difficulty::{Queue, LEVELS},
    stars,
    thinking_cost::{self, Cost},
    trial_history::{self, TrialHistory},
    Board, Bridge, Draw, Island, DIRS, NONE, OPP,
};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Solved,
    Unrated,
    Unfinished,
    Contradiction,
}
#[derive(Clone, Debug, Serialize)]
pub struct History {
    pub code: &'static str,
    pub checked: Vec<usize>,
    pub targets: Vec<usize>,
    pub draws: Vec<Draw>,
    pub stars: Option<f64>,
    pub score: Option<f64>,
    pub crossing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shared_with: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<TrialHistory>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Leader {
    pub index: usize,
    pub stars: f64,
    pub score: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct PuzzleRating {
    pub stars: f64,
    pub score: f64,
    pub leaders: Vec<Leader>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Rating {
    pub state: State,
    pub history: Vec<History>,
    pub top: i64,
    pub rating: Option<PuzzleRating>,
    pub solved_at: Option<f64>,
    pub preview: bool,
    pub islands: Vec<Island>,
    pub bridges: Vec<Bridge>,
}
impl Rating {
    pub fn trace_json(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).expect("serializable rating");
        let obj = value.as_object_mut().unwrap();
        obj.insert(
            "warning".into(),
            serde_json::json!(self.state != State::Solved),
        );
        fn camel(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::Object(map) => {
                    for (from, to) in [
                        ("shared_with", "sharedWith"),
                        ("multi_stage", "multiStage"),
                        ("solved_at", "solvedAt"),
                    ] {
                        if let Some(v) = map.remove(from) {
                            map.insert(to.into(), v);
                        }
                    }
                    for v in map.values_mut() {
                        camel(v);
                    }
                }
                serde_json::Value::Array(a) => {
                    for v in a {
                        camel(v);
                    }
                }
                _ => {}
            }
        }
        camel(&mut value);
        value
    }
}
fn puzzle_stars(history: &[History]) -> Option<PuzzleRating> {
    let mut leaders: Vec<_> = history
        .iter()
        .enumerate()
        .filter_map(|(index, h)| {
            Some(Leader {
                index,
                stars: h.stars?,
                score: h.score?,
            })
        })
        .collect();
    leaders.sort_by(|a, b| {
        b.stars
            .total_cmp(&a.stars)
            .then(b.score.total_cmp(&a.score))
            .then(a.index.cmp(&b.index))
    });
    leaders.truncate(3);
    let first = leaders.first()?;
    let second = leaders.get(1).unwrap_or(first);
    let third = leaders.get(2).unwrap_or(second);
    let mean = first.stars * 0.6 + second.stars * 0.25 + third.stars * 0.15;
    Some(PuzzleRating {
        stars: (first.stars - 0.4).max(mean),
        score: first.score,
        leaders,
    })
}
pub fn rate(url: &str, max_trial_depth: u32) -> Result<Rating, String> {
    rate_impl(Board::parse(url)?, max_trial_depth, None)
}

/// Debugging entry point for checking every committed deduction against an
/// independently obtained solution. Speculative trial states are excluded.
pub fn rate_checked(
    board: Board,
    max_trial_depth: u32,
    solution: &[Bridge],
) -> Result<Rating, String> {
    rate_impl(board, max_trial_depth, Some(solution))
}

fn check_bounds(b: &Solver, solution: &[Bridge], step: usize) -> Result<(), String> {
    for n in &b.nums {
        for d in DIRS {
            let to = n.adj[d];
            if to == NONE {
                continue;
            }
            let answer = solution
                .iter()
                .find(|e| (e.from == n.id && e.to == to) || (e.to == n.id && e.from == to))
                .map_or(0, |e| i32::from(e.count));
            let lower = n.hands[d];
            let upper = lower
                + n.limits[d]
                    .min(n.remain)
                    .min(b.nums[to].limits[OPP[d]])
                    .min(b.nums[to].remain);
            if answer < lower || answer > upper {
                return Err(format!(
                    "step {step}: {} -> {to}: {lower}..={upper}, solution {answer}",
                    n.id
                ));
            }
        }
    }
    Ok(())
}
fn rate_impl(
    board: Board,
    max_trial_depth: u32,
    solution: Option<&[Bridge]>,
) -> Result<Rating, String> {
    let mut b = Solver::new(board);
    let mut queue = Queue::new(b.nums.len());
    let mut history = vec![];
    let mut result = b.result();
    let mut solved_at = None;
    let mut complete = true;
    let mut cuts = false;
    let max = match max_trial_depth {
        0 => 4.975,
        1 => 5.,
        _ => 6.,
    };
    for stage in LEVELS {
        if stage > max || result != "091" {
            break;
        }
        while result == "091" {
            b.stack.clear();
            b.limit_dead_ends();
            if let Some(solution) = solution {
                check_bounds(&b, solution, history.len())?;
            }
            queue.invalidate(b.stack.iter().copied());
            let before = b.snapshot();
            let first = b.logs.len();
            let basic = stage >= 1.5;
            let mut candidate = queue.take(&b, if basic { 1. } else { stage });
            let drew_basic = basic && matches!(candidate, Ok(None)) && b.cut(0);
            if basic && !drew_basic && matches!(candidate, Ok(None)) && stage >= 2. {
                candidate = queue.take(&b, stage);
            }
            let level;
            if drew_basic {
                level = 1.5;
            } else {
                match candidate {
                    Err("ERR") => return Err("invalid_logic".into()),
                    Err(code) => {
                        result = code;
                        break;
                    }
                    Ok(Some(c)) => {
                        if !c.draw.iter().any(|&d| d > 0) {
                            return Err("empty_deduction".into());
                        }
                        b.draw(c.id, c.draw);
                        b.logs.push(crate::board::Log::local(c.code, c.id, c.draw));
                        level = c.level;
                    }
                    Ok(None) => {
                        level = if stage >= 3. && b.end_islands() {
                            3.
                        } else if stage >= 4. && b.chain() {
                            4.
                        } else if stage >= 4.25 && b.wall() {
                            4.25
                        } else if stage >= 4.5 && b.cut(1) {
                            4.5
                        } else if stage >= 4.625 && b.cut_end() {
                            4.625
                        } else if stage >= 4.75 && b.parity() {
                            4.75
                        } else if stage >= 4.775 && b.two_edge() {
                            4.775
                        } else if stage >= 4.79 && b.one_edge() {
                            4.79
                        } else if stage >= 4.8 && b.board_balance() {
                            4.8
                        } else if stage >= 4.9 && b.island_balance() {
                            4.9
                        } else if stage >= 4.95 && b.ab() {
                            4.95
                        } else if stage >= 4.975 && b.tree() {
                            4.975
                        } else if stage >= 5.
                            && ((0..b.nums.len()).any(|id| b.try_remain0(id))
                                || b.trial_solve(1, 1))
                        {
                            5.
                        } else if stage >= 6. && (2..=max_trial_depth).any(|d| b.trial_solve(1, d))
                        {
                            6.
                        } else {
                            break;
                        };
                    }
                }
            }
            if b.error {
                return Err("invalid_logic".into());
            }
            let logs = &b.logs[first..];
            if let Some(solution) = solution {
                check_bounds(&b, solution, b.logs.len())
                    .map_err(|e| format!("{}: {e}", logs.last().map_or("", |l| l.code)))?;
            }
            let proof = if level >= 5. {
                thinking_cost::explain(&before, logs, None, false)
            } else {
                None
            };
            let trial_score = proof
                .as_ref()
                .filter(|p| p.nested == (level == 6.0))
                .map(|p| p.score);
            if level >= 5. && trial_score.is_none() {
                complete = false;
            }
            for (i, log) in logs.iter().enumerate() {
                if !b.has_unknown && (level == 1. || level == 2.) {
                    for &id in &log.targets {
                        queue.invalidate(
                            std::iter::once(id)
                                .chain(b.nums[id].adj.into_iter().filter(|&j| j != NONE)),
                        );
                    }
                    queue.invalidate(b.stack.iter().copied());
                } else {
                    queue.invalidate(0..b.nums.len());
                }
                let id = *log.targets.first().ok_or("missing_target")?;
                let effort: Option<Cost> = if level == 1.5 || level == 4.5 {
                    None
                } else if level == 3. || level == 4.75 {
                    let checked = if log.code == "1I12" {
                        &b.islands[before.nums[log.checked[0]].parent].members
                    } else {
                        &log.checked
                    };
                    Some(thinking_cost::island(&before.nums, checked))
                } else if level == 1. || level == 2. {
                    Some(thinking_cost::local(
                        &before.nums,
                        id,
                        log.draws[0],
                        log.code,
                    ))
                } else {
                    Some(thinking_cost::hint(
                        &before.nums,
                        log.checked.iter().chain(&log.targets).copied(),
                    ))
                };
                let shared = log.code == "1T41" && i != 0;
                let score = if shared {
                    Some(0.)
                } else if level >= 5. {
                    trial_score
                } else if level == 1.5 || level == 4.5 {
                    cuts = true;
                    let d =
                        cut_edges::first_distance(&before.nums, if level == 1.5 { 0 } else { 1 })
                            .ok_or("cut_replay_failed")?;
                    Some(if level == 1.5 {
                        d as f64
                    } else {
                        ((d + 1) * 5) as f64
                    })
                } else {
                    effort.as_ref().map(|c| c.cost as f64)
                };
                let star = if shared {
                    None
                } else {
                    score.map(|s| {
                        if level == 4.95 {
                            stars::ab((log.code.as_bytes()[2] - b'0') as usize, s, log.crossing)
                        } else if log.code == "1W00" {
                            stars::wall(
                                s,
                                log.checked
                                    .iter()
                                    .take(3)
                                    .filter(|&&id| !matches!(before.nums[id].original, 3 | 4))
                                    .count(),
                            )
                        } else if log.code == "1M00" {
                            let c = effort.as_ref().unwrap();
                            stars::chain(c.hints.len(), c.adjusted.len())
                        } else {
                            stars::step(level, s)
                        }
                    })
                };
                let branch = if i == 0 && level >= 5. {
                    log.branch
                        .as_ref()
                        .map(|br| trial_history::history(br, proof.as_ref(), false))
                } else {
                    None
                };
                history.push(History {
                    code: log.code,
                    checked: log.checked.clone(),
                    targets: log.targets.clone(),
                    draws: log.draws.clone(),
                    stars: star,
                    score,
                    crossing: log.crossing,
                    shared_with: shared.then_some(first),
                    branch,
                });
            }
            result = b.result();
        }
        if b.error {
            return Err("invalid_logic".into());
        }
        if result == "010" {
            solved_at = Some(stage);
        }
    }
    let state = if result == "010" {
        if complete {
            State::Solved
        } else {
            State::Unrated
        }
    } else if result.starts_with('9') {
        State::Contradiction
    } else {
        State::Unfinished
    };
    if let Some(solution) = solution {
        check_bounds(&b, solution, b.logs.len())?;
        if state == State::Contradiction {
            return Err(format!(
                "false contradiction: {result}, after {} steps",
                b.logs.len()
            ));
        }
        if matches!(state, State::Solved | State::Unrated) && b.bridges() != solution {
            return Err("completed bridges differ from solution".into());
        }
    }
    let rating = if state == State::Solved {
        puzzle_stars(&history)
    } else {
        None
    };
    let top = rating.as_ref().map_or(-1, |r| r.leaders[0].index as i64);
    Ok(Rating {
        state,
        history,
        top,
        rating,
        solved_at,
        preview: state == State::Solved && cuts,
        islands: b.board.islands.clone(),
        bridges: b.bridges(),
    })
}
