// HashiBoard.ts (analyzeDifficulty), StepEffort.ts, PuzzleRating.ts, RatingSummary.ts
use crate::{
    board::Solver,
    cut_edges,
    difficulty::{Queue, SearchCost, SearchLoad, LEVELS},
    end_evidence::{self, EndComparison, EndEvidence},
    rating_summary::{self, AbInfo, Explanation, Guarantee},
    stars,
    thinking_cost::{self, Cost},
    trial_history::{self, TrialHistory},
    Board, Bridge, Draw, Island, DIRS, NONE, OPP,
};
use serde::Serialize;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Technique,
    Lookahead,
}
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
    pub base_score: Option<f64>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<SearchCost>,
    pub end_dependencies: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_comparison: Option<EndComparison>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasons: Option<Vec<serde_json::Value>>,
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
    pub technique_floor: f64,
    pub base_stars: f64,
    pub load: usize,
    pub floor: f64,
    pub adjustment: Adjustment,
}
#[derive(Clone, Debug, Serialize)]
pub struct Adjustment {
    pub hint_count: usize,
    pub proof_hints: Vec<usize>,
    pub total: usize,
    pub delta: f64,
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
    pub explanations: Vec<Explanation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guarantee: Option<Guarantee>,
    pub title: String,
    pub summary: String,
    pub details: Vec<String>,
    pub warning: bool,
}
impl Rating {
    pub fn trace_json(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).expect("serializable rating");
        let obj = value.as_object_mut().unwrap();
        for key in ["state", "solved_at", "islands", "bridges"] {
            obj.remove(key);
        }
        for h in obj.get_mut("history").unwrap().as_array_mut().unwrap() {
            h.as_object_mut().unwrap().remove("crossing");
        }
        fn camel(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::Object(map) => {
                    for (from, to) in [
                        ("shared_with", "sharedWith"),
                        ("multi_stage", "multiStage"),
                        ("solved_at", "solvedAt"),
                        ("base_score", "baseScore"),
                        ("end_dependencies", "endDependencies"),
                        ("end_comparison", "endComparison"),
                        ("technique_floor", "techniqueFloor"),
                        ("base_stars", "baseStars"),
                        ("hint_count", "hintCount"),
                        ("proof_hints", "proofHints"),
                        ("cut_score", "cutScore"),
                        ("wall_non_standard", "wallNonStandard"),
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
fn puzzle_stars(
    history: &[History],
    hint_count: usize,
    proof_hints: Vec<usize>,
    guarantee: bool,
) -> Option<PuzzleRating> {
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
    let base_stars = (first.stars - 0.4).max(mean);
    let load = history
        .iter()
        .filter_map(|h| h.search.as_ref().map(|s| s.points))
        .sum::<usize>();
    let floor = (1. + 0.4 * (1. + load as f64).log2()).min(3.1);
    let total = proof_hints.iter().sum::<usize>();
    let delta = if proof_hints.is_empty() {
        0.
    } else {
        ((hint_count as f64 + total as f64 - 100.) / 1000.).min(0.1)
    };
    let technique_floor = if guarantee { 4.5 } else { 0. };
    Some(PuzzleRating {
        stars: (base_stars + delta).max(floor).max(technique_floor).min(5.),
        base_stars,
        load,
        floor,
        technique_floor,
        adjustment: Adjustment {
            hint_count,
            proof_hints,
            total,
            delta,
        },
        score: first.score,
        leaders,
    })
}
pub fn rate(url: &str, max_trial_depth: u32) -> Result<Rating, String> {
    rate_mode(url, max_trial_depth, Mode::Technique)
}
pub fn rate_mode(url: &str, max_trial_depth: u32, mode: Mode) -> Result<Rating, String> {
    rate_impl(Board::parse(url)?, max_trial_depth, None, mode)
}

/// Debugging entry point for checking every committed deduction against an
/// independently obtained solution. Speculative trial states are excluded.
pub fn rate_checked(
    board: Board,
    max_trial_depth: u32,
    solution: &[Bridge],
) -> Result<Rating, String> {
    rate_checked_mode(board, max_trial_depth, solution, Mode::Technique)
}
pub fn rate_checked_mode(
    board: Board,
    max_trial_depth: u32,
    solution: &[Bridge],
    mode: Mode,
) -> Result<Rating, String> {
    rate_impl(board, max_trial_depth, Some(solution), mode)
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
    mode: Mode,
) -> Result<Rating, String> {
    let mut b = Solver::new(board);
    let mut queue = Queue::new(b.nums.len());
    let mut history = vec![];
    let mut explanations = vec![];
    let mut evidence = EndEvidence::default();
    let mut search = SearchLoad::default();
    let mut proof_counts = vec![];
    let mut nested = false;

    let technique = mode == Mode::Technique;
    let mut pending = std::collections::VecDeque::new();
    let mut white_result = "091";
    let mut white_depth = 0;
    let mut white_previous = None;
    let mut white_level = 0.0_f64;
    let mut result = if b.has_unknown {
        if crate::white_hints::solve(&b.nums, 0).result == "9H0" {
            "9H0"
        } else {
            "091"
        }
    } else {
        b.result()
    };
    let mut solved_at = None;
    let mut complete = true;
    let mut cuts = false;
    let max = if b.has_unknown {
        6.
    } else {
        match max_trial_depth {
            0 => 4.995,
            1 => 5.,
            _ => 6.,
        }
    };
    for stage in LEVELS {
        if stage > max || result != "091" {
            break;
        }
        if b.has_unknown && stage != 6. {
            continue;
        }
        if !technique && (4.772..5.).contains(&stage) {
            continue;
        }
        while result == "091" {
            b.stack.clear();
            if pending.is_empty() {
                for (from, to, dir, max) in cut_edges::dead_end_pairs(&b.nums) {
                    evidence.pair(&b.nums, from, to, dir, max + 1);
                }
                b.limit_dead_ends();
            }
            if let Some(solution) = solution {
                check_bounds(&b, solution, history.len())?;
            }
            queue.invalidate(b.stack.iter().copied());
            let before = b.snapshot();
            let first = b.logs.len();
            let level;
            let mut white_proof = None;
            if b.has_unknown {
                if pending.is_empty() {
                    let capacity_only = b.nums.iter().all(|n| n.parent == b.nums[0].parent);
                    let mut q = Queue::new(b.nums.len());
                    let candidate = q
                        .take(&b, if capacity_only { 1. } else { 2. })
                        .ok()
                        .flatten();
                    let candidate = candidate.filter(|c| {
                        !capacity_only || {
                            let n = &b.nums[c.id];
                            let slack = n.limits.iter().sum::<i32>() - n.remain;
                            DIRS.into_iter()
                                .all(|d| c.draw[d] <= (n.limits[d] - slack).max(0))
                        }
                    });
                    if let Some(c) = candidate {
                        let log = crate::number_reasons::number_log(&b.nums[c.id], c.draw, c.code);
                        b.draw(c.id, c.draw);
                        b.logs.push(log);
                        level = c.level;
                    } else {
                        if !capacity_only {
                            b.inactivate_white_exits();
                        }
                        if !capacity_only && b.end_islands() {
                            level = 3.;
                        } else if b.cut(0) {
                            level = 1.5;
                        } else if !capacity_only && b.chain() {
                            level = 4.;
                        } else if b.cut(1) {
                            level = 4.5;
                        } else if !capacity_only && b.cut_end() {
                            level = 4.625;
                        } else if !capacity_only && b.parity() {
                            level = 4.75;
                        } else if b.gate_move(false) {
                            level = 4.76;
                        } else if b.gate_move(true) {
                            level = 4.77;
                        } else {
                            let mut state = crate::white_hints::solve(&b.nums, 0);
                            if state.changes.is_empty()
                                && state.result == "091"
                                && technique
                                && b.route_capacity()
                            {
                                level = 4.795;
                            } else if state.changes.is_empty()
                                && state.result == "091"
                                && technique
                                && b.crossing_tree()
                            {
                                level = 4.99;
                            } else if state.changes.is_empty()
                                && state.result == "091"
                                && technique
                                && b.ab_chain()
                            {
                                level = 4.772;
                            } else if state.changes.is_empty()
                                && state.result == "091"
                                && technique
                                && b.ab()
                            {
                                level = 4.95;
                            } else {
                                let trial = if state.changes.is_empty()
                                    && state.result == "091"
                                    && max_trial_depth > 0
                                {
                                    crate::white_hints::trial(&b.nums, &state, white_previous)
                                } else {
                                    None
                                };
                                if let Some(t) = trial {
                                    let e = t.edge;
                                    white_previous = (!t.draw && b.nums[e.a].hands[e.dir] == 0)
                                        .then_some(crate::trial_order::TrialEdge {
                                            a: e.a,
                                            b: e.b,
                                            dir: e.dir,
                                        });
                                    if t.draw {
                                        b.set_pair(e.a, e.b, e.dir, 0);
                                    } else {
                                        b.draw(e.a, crate::one(e.dir, 1));
                                    }
                                    b.logs.push(t.conclusion);
                                    white_proof = t.proof;
                                    level = 5.;
                                } else {
                                    if state.changes.is_empty()
                                        && state.result == "091"
                                        && max_trial_depth > 0
                                    {
                                        state = crate::white_hints::solve(&b.nums, max_trial_depth);
                                    }
                                    white_result = state.result;
                                    white_depth = state.used_depth;
                                    pending.extend(state.changes);
                                    let Some(m) = pending.pop_front() else {
                                        result = white_result;
                                        break;
                                    };
                                    level = match m.code {
                                        "1H02" => 1.5,
                                        "1H03" => {
                                            if white_depth > 1 {
                                                6.
                                            } else {
                                                5.
                                            }
                                        }
                                        _ => 1.,
                                    };
                                    b.apply_white(m);
                                }
                            }
                        }
                    }
                } else {
                    let m = pending.pop_front().unwrap();
                    level = match m.code {
                        "1H02" => 1.5,
                        "1H03" => {
                            if white_depth > 1 {
                                6.
                            } else {
                                5.
                            }
                        }
                        _ => 1.,
                    };
                    b.apply_white(m);
                }
                white_level = white_level.max(level);
            } else {
                let basic = stage >= 1.5;
                let mut candidate = queue.take(&b, if basic { 1. } else { stage });
                let drew_basic = basic && matches!(candidate, Ok(None)) && b.cut(0);
                if basic && !drew_basic && matches!(candidate, Ok(None)) && stage >= 2. {
                    candidate = queue.take(&b, stage);
                }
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
                            let log =
                                crate::number_reasons::number_log(&b.nums[c.id], c.draw, c.code);
                            b.draw(c.id, c.draw);
                            b.logs.push(log);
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
                            } else if stage >= 4.76 && b.gate_move(false) {
                                4.76
                            } else if stage >= 4.77 && b.gate_move(true) {
                                4.77
                            } else if technique && stage >= 4.772 && b.ab_chain() {
                                4.772
                            } else if technique && stage >= 4.775 && b.two_edge() {
                                4.775
                            } else if technique && stage >= 4.79 && b.one_edge() {
                                4.79
                            } else if technique && stage >= 4.795 && b.route_capacity() {
                                4.795
                            } else if technique && stage >= 4.8 && b.board_balance() {
                                4.8
                            } else if technique && stage >= 4.9 && b.island_balance() {
                                4.9
                            } else if technique && stage >= 4.95 && b.ab() {
                                4.95
                            } else if technique && stage >= 4.96 && b.loop_capacity() {
                                4.96
                            } else if technique && stage >= 4.975 && b.tree() {
                                4.975
                            } else if technique && stage >= 4.99 && b.crossing_tree() {
                                4.99
                            } else if technique && stage >= 4.995 && b.three_edge() {
                                4.995
                            } else if stage >= 5.
                                && ((0..b.nums.len()).any(|id| b.try_remain0(id))
                                    || b.trial_solve(1, 1))
                            {
                                5.
                            } else if stage >= 6.
                                && (2..=max_trial_depth).any(|d| b.trial_solve(1, d))
                            {
                                6.
                            } else {
                                break;
                            };
                        }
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
            let proof = if level >= 5. && !b.has_unknown {
                thinking_cost::explain(&before, logs, None, false)
            } else {
                white_proof
            };
            if let Some(p) = &proof {
                nested |= p.nested;
                let mut ids = vec![p.origin];
                for s in &p.steps {
                    for &id in &s.hints {
                        crate::insert(&mut ids, id);
                    }
                }
                proof_counts.push(ids.len());
            }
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
                let active = match log.code {
                    "1G01" | "1G14" => before.chain_ends(false),
                    "1G02" => before.chain_ends(true),
                    _ => vec![],
                };
                let mut end_dependencies = evidence.record(
                    &before.nums,
                    &b.nums,
                    log,
                    if log.code == "1T41" { first } else { first + i },
                    &active,
                );
                let effort: Option<Cost> = if log.code.starts_with("1H") {
                    Some(thinking_cost::hint(
                        &before.nums,
                        log.checked.iter().chain(&log.targets).copied(),
                    ))
                } else if level == 1.5 || level == 4.5 {
                    None
                } else if level == 3. || level == 4.75 {
                    let checked = if log.code == "1I12" {
                        &b.islands[before.nums[log.checked[0]].parent].members
                    } else {
                        &log.checked
                    };
                    Some(thinking_cost::island(&before.nums, checked))
                } else if level == 1. || level == 2. {
                    let evaluate = if end_dependencies.is_empty() {
                        thinking_cost::local_basic
                    } else {
                        thinking_cost::local
                    };
                    Some(evaluate(&before.nums, id, log.draws[0], log.code))
                } else {
                    Some(thinking_cost::hint(
                        &before.nums,
                        log.checked.iter().chain(&log.targets).copied(),
                    ))
                };
                if log.code == "1T41" && i == 0 {
                    if let Some(p) = &proof {
                        end_dependencies.extend(evidence.proof_sources(&before, logs, p));
                    }
                }
                let shared = log.code == "1T41" && i != 0;
                let score = if shared {
                    Some(0.)
                } else if level >= 5. {
                    trial_score
                } else if level == 1.5 || level == 4.5 {
                    cuts |= matches!(log.code, "1G00" | "1G01");
                    let d = cut_edges::first_distance(
                        &before.nums,
                        if level == 1.5 { 0 } else { 1 },
                        &before.chain_ends(false),
                    )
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
                        } else if matches!(log.code, "1G09" | "1G17") {
                            4.5
                        } else if log.code == "1G15" {
                            (4. + 0.25
                                * (effort.as_ref().map_or(0, |c| c.hints.len()) as f64 / 4.)
                                    .max(1.)
                                    .log2())
                            .min(5.)
                        } else if log.code == "1G14" {
                            if effort.as_ref().is_some_and(|c| c.hints.len() >= 16) {
                                4.6
                            } else {
                                4.5
                            }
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
                let ab = if level == 4.772 {
                    Some(AbInfo {
                        kind: "localAB",
                        crossing: log.crossing,
                    })
                } else if level == 4.95 {
                    let kind = [
                        "basicAB",
                        "extendedAB",
                        "localAB",
                        "wideAB",
                        "crossingChain",
                    ][(log.code.as_bytes()[2] - b'2') as usize];
                    Some(AbInfo {
                        kind,
                        crossing: log.crossing,
                    })
                } else {
                    None
                };
                let wall_non_standard = (log.code == "1W00").then(|| {
                    log.checked
                        .iter()
                        .take(3)
                        .filter(|&&id| !matches!(before.nums[id].original, 3 | 4))
                        .count()
                });
                let search_cost = search.record(&before, level, id, log.draws[0], log.code);
                let proof_hints = if branch.is_some() {
                    proof.as_ref().map(rating_summary::proof_hints)
                } else {
                    None
                };
                explanations.push(Explanation {
                    level,
                    hints: effort.as_ref().map(|c| c.hints.len()),
                    adjusted: effort.as_ref().map(|c| c.adjusted.len()),
                    ab,
                    wall_non_standard,
                    cut_score: if matches!(level, 1.5 | 4.5) {
                        score
                    } else {
                        None
                    },
                    proof_hints,
                });
                let mut name = if log.code == "1M00"
                    && log
                        .reasons
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|v| v["kind"] == "diagonalAB"))
                {
                    "AB原理から最低本数の連鎖".into()
                } else {
                    crate::labels::technique_label(log.code).to_string()
                };
                if log.crossing {
                    name.push_str("（交差考慮）");
                }
                history.push(History {
                    code: log.code,
                    checked: log.checked.clone(),
                    targets: log.targets.clone(),
                    draws: log.draws.clone(),
                    stars: star,
                    score,
                    crossing: log.crossing,
                    base_score: score,
                    name,
                    search: search_cost,
                    end_dependencies,
                    end_comparison: None,
                    reasons: log.reasons.clone(),
                    shared_with: shared.then_some(first),
                    branch,
                });
            }
            if b.has_unknown {
                if pending.is_empty() && (white_result != "091" || white_depth > 0) {
                    result = white_result;
                    break;
                }
            } else {
                result = b.result();
            }
        }
        if b.error {
            return Err("invalid_logic".into());
        }
        if result == "010" {
            solved_at = Some(if b.has_unknown { white_level } else { stage });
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
    let wide_count = explanations
        .iter()
        .filter(|e| e.ab.as_ref().is_some_and(|a| a.kind == "wideAB"))
        .count();
    let mut guarantee = None;
    for i in 0..history.len() {
        let h = &mut history[i];
        let e = &explanations[i];
        let hints = e.hints.unwrap_or(0);
        let ab = e.ab.as_ref();
        let reason = if e.level == 4.772 {
            Some("AB原理から最低本数の連鎖".into())
        } else if ab.is_some_and(|a| a.kind == "crossingChain") {
            Some("AB原理の交差連鎖".into())
        } else if ab.is_some_and(|a| a.kind == "wideAB") && wide_count >= 2 {
            Some(format!("広域AB原理を{wide_count}回使用"))
        } else if hints >= 16 && ab.is_some_and(|a| a.kind == "wideAB") {
            Some(format!("広域AB原理で{hints}ヒントを参照"))
        } else if hints >= 16 && h.code == "1G14" {
            Some(format!("迂回経路の本数制限で{hints}ヒントを参照"))
        } else {
            None
        };
        if let Some(a) = ab {
            if let Some(score) = h.score {
                let star = stars::ab_with_reasons(
                    a.kind,
                    score,
                    a.crossing,
                    reason.is_some(),
                    h.reasons.as_deref().unwrap_or(&[]),
                );
                h.stars = Some(if e.level == 4.772 {
                    star.max(4.5)
                } else {
                    star
                });
            }
        }
        if guarantee.is_none() {
            if let Some(reason) = reason {
                guarantee = Some(Guarantee { index: i, reason });
            }
        }
    }
    for i in 0..history.len() {
        if history[i].end_dependencies.is_empty() {
            continue;
        }
        let comparison = end_evidence::comparison(&history, i);
        if let Some(star) = history[i].stars {
            if let Some((depth, score)) = end_evidence::inherited(&comparison) {
                if history[i].code != "1X01" || depth >= 2 {
                    history[i].score = Some(score);
                    history[i].stars = Some(
                        star.max(stars::step(explanations[i].level, score))
                            .max(if depth >= 2 { 4. } else { 0. }),
                    );
                }
            } else {
                history[i].score = None;
                history[i].stars = None;
            }
        }
        history[i].end_comparison = Some(comparison);
    }
    let rating = if state == State::Solved {
        puzzle_stars(
            &history,
            b.nums.len(),
            if mode == Mode::Lookahead && !nested {
                proof_counts
            } else {
                vec![]
            },
            guarantee.is_some(),
        )
    } else {
        None
    };
    let top = rating.as_ref().map_or(-1, |r| r.leaders[0].index as i64);
    let comparison_score = (state == State::Solved).then(|| {
        history
            .iter()
            .filter_map(|h| h.base_score)
            .fold(0.0_f64, f64::max)
    });
    let mut output = Rating {
        state,
        history,
        top,
        rating,
        solved_at,
        preview: state == State::Solved && cuts,
        islands: b.board.islands.clone(),
        bridges: b.bridges(),
        explanations,
        guarantee,
        title: String::new(),
        summary: String::new(),
        details: vec![],
        warning: state != State::Solved,
    };
    rating_summary::summarize(&mut output, result, max_trial_depth, mode, comparison_score);
    Ok(output)
}
