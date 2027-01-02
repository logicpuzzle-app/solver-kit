use crate::{
    board::Geometry,
    check_solution,
    techniques::{
        self,
        trial::{try_cells, Budget, Hints},
        Context, LocalCache, BLACK, LOCAL, OPEN, WHITE,
    },
    Clue, Puzzle,
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Solved,
    Stuck,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    BlackSquare,
    WhiteSquare,
    DeadEnd,
    Cape,
    Split,
    NoBlack,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub technique: &'static str,
    pub tier: u8,
    pub black: Vec<usize>,
    pub white: Vec<usize>,
    pub focus: Vec<usize>,
    pub assumed: Vec<(usize, bool)>,
    pub end: Option<End>,
    pub pivot: Option<usize>,
    pub rounds: Option<u8>,
    pub depth: Option<u32>,
    pub cases: Option<u32>,
    pub chain: Vec<(usize, bool)>,
    pub work: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Solved {
    pub state: State,
    pub steps: Vec<Step>,
    pub black: Vec<Option<bool>>,
    pub tier: u8,
    pub work: u64,
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub max_tier: u8,
    pub trial_work: u64,
    /// Optional tighter per-step trial cap for boards of at most 400 cells.
    pub small_trial_work: Option<u64>,
    pub total_work: u64,
    pub case_work: u64,
    /// Optional additional total-work cap for boards larger than 400 cells.
    pub large_total_work: Option<u64>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tier: 8,
            trial_work: 80_000_000,
            small_trial_work: None,
            case_work: 0,
            total_work: 80_000_000,
            large_total_work: None,
        }
    }
}

impl Limits {
    pub fn extended() -> Self {
        Self {
            max_tier: 8,
            trial_work: 120_000_000,
            small_trial_work: Some(5_000_000),
            total_work: 500_000_000,
            case_work: 150_000_000,
            large_total_work: None,
        }
    }

    pub(crate) fn trial_work_for(&self, cells: usize) -> u64 {
        if cells <= 400 {
            self.small_trial_work
                .map_or(self.trial_work, |cap| cap.min(self.trial_work))
        } else {
            self.trial_work
        }
    }

    pub(crate) fn total_work_for(&self, cells: usize) -> u64 {
        if cells > 400 {
            self.large_total_work
                .map_or(self.total_work, |cap| cap.min(self.total_work))
        } else {
            self.total_work
        }
    }
}

pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    solve_impl(p, limits, false, false)
}

fn gate_first(steps: &[Step]) -> bool {
    steps
        .iter()
        .any(|s| s.tier >= 7 || crate::technique_stars(s.technique).is_some_and(|n| n >= 4))
}

pub(crate) fn solve_impl(p: &Puzzle, limits: &Limits, patterns: bool, gates: bool) -> Solved {
    solve_from(p, limits, patterns, gates, vec![OPEN; p.len()])
}
pub(crate) fn solve_from(
    p: &Puzzle,
    limits: &Limits,
    patterns: bool,
    gates: bool,
    mut cells: Vec<u8>,
) -> Solved {
    let total_work = limits.total_work_for(p.len());
    let trial_work = limits.trial_work_for(p.len());
    let mut g = Geometry::with_patterns(p, patterns);
    let threes = if patterns {
        techniques::three_square::install(&mut g)
    } else {
        Vec::new()
    };
    let info = if patterns {
        techniques::all_techniques()
    } else {
        techniques::techniques()
    };
    for &i in &g.circles {
        cells[i] = WHITE;
    }
    let mut steps = Vec::new();
    let mut cache = LocalCache::new(p.len());
    let mut hints = None;
    let mut work = 0;
    let mut step_work = 0;
    let mut pending_gate = None;
    let mut highest = 0;
    let mut tier = 1;
    let max_tier = if trial_work == 0 || total_work == 0 {
        limits.max_tier.min(5)
    } else {
        limits.max_tier.min(8)
    };
    // These deductions depend only on clues. Resume after the last emitted step.
    let mut shapes = threes.into_iter().chain(
        patterns
            .then(|| {
                techniques::number_shape::deductions(&g)
                    .chain(techniques::corner_capes::deductions(&g))
            })
            .into_iter()
            .flatten(),
    );
    let state = 'solve: loop {
        if !cells.contains(&OPEN) {
            let black: Vec<_> = cells.iter().map(|&c| c == BLACK).collect();
            break if check_solution(p, &black).is_ok() {
                State::Solved
            } else {
                State::Broken
            };
        }
        if tier > max_tier {
            break State::Stuck;
        }
        if tier == 2 {
            for (index, marks, focus) in shapes.by_ref() {
                let mut ctx = Context::new(&mut cells, index);
                if ctx.emit(&marks, &focus).is_err() {
                    break 'solve State::Broken;
                }
                if let Some(step) = ctx.step {
                    highest = highest.max(tier);
                    cache.update(&step, steps.len() + 2);
                    steps.push(step);
                    tier = 1;
                    continue 'solve;
                }
            }
        }
        if tier <= 5 {
            for &(index, apply) in LOCAL
                .iter()
                .filter(|(i, _)| info.get(*i).is_some_and(|t| t.tier == tier))
            {
                let mut ctx = Context::new(&mut cells, index);
                ctx.cache = Some(&mut cache);
                if apply(&g, &mut ctx).is_err() {
                    break 'solve State::Broken;
                }
                if let Some(step) = ctx.step {
                    highest = highest.max(tier);
                    cache.update(&step, steps.len() + 2);
                    steps.push(step);
                    tier = 1;
                    continue 'solve;
                }
            }
            if gates {
                let result = if tier == 3 {
                    techniques::gates::apply(&g, &mut cells, &mut pending_gate)
                } else if tier == 5
                    && pending_gate.is_some()
                    && (max_tier == 5 || gate_first(&steps))
                {
                    pending_gate.take().unwrap().emit(&mut cells)
                } else {
                    Ok(None)
                };
                match result {
                    Err(()) => break State::Broken,
                    Ok(Some(step)) => {
                        highest = highest.max(tier);
                        cache.update(&step, steps.len() + 2);
                        steps.push(step);
                        tier = 1;
                        continue 'solve;
                    }
                    Ok(None) => {}
                }
            }
        } else {
            // Keep some of this step's remaining allowance available for
            // the exhaustive case search once the shallow techniques stall.
            let step_remaining = total_work - (work - step_work);
            let reserve = if max_tier == 8 {
                limits.case_work.min(step_remaining / 2)
            } else {
                0
            };
            let trial_limit = trial_work.min(step_remaining - reserve);
            let use_case = tier == 8 || step_work >= trial_limit;
            let allowance = if use_case {
                if max_tier < 8 || limits.case_work == 0 {
                    break State::Stuck;
                }
                limits.case_work
            } else {
                trial_limit - step_work
            };
            let mut budget = Budget {
                used: 0,
                limit: allowance.min(total_work - work),
            };
            let deduction = if use_case {
                Ok(techniques::trial::case_split(
                    &g,
                    &cells,
                    &mut budget,
                    hints.as_ref(),
                ))
            } else {
                let hints = hints.get_or_insert_with(|| Hints::new(p.len()));
                hints.light_only = tier == 6 && pending_gate.is_some();
                let deduction = try_cells(
                    &g,
                    &cells,
                    &mut budget,
                    if tier == 6 { 1 } else { 2 },
                    hints,
                );
                if tier == 7 && matches!(deduction, Ok(None)) && budget.used < budget.limit {
                    try_cells(&g, &cells, &mut budget, 3, hints)
                } else {
                    deduction
                }
            };
            work += budget.used;
            step_work += budget.used;
            // Charge the unsuccessful light probes to the gate, not to the next step.
            let deduction = match (tier, deduction) {
                (6, Ok(None)) if pending_gate.is_some() => {
                    pending_gate.take().unwrap().emit(&mut cells)
                }
                (_, result) => result,
            };
            match deduction {
                Ok(Some(mut step)) => {
                    for &i in &step.black {
                        cells[i] = BLACK;
                    }
                    for &i in &step.white {
                        cells[i] = WHITE;
                    }
                    step.work = step_work;
                    step_work = 0;
                    highest = highest.max(step.tier);
                    cache.update(&step, steps.len() + 2);
                    steps.push(step);
                    tier = 1;
                    continue;
                }
                Err(()) => break State::Broken,
                Ok(None) => {}
            }
            if use_case || work >= total_work {
                break State::Stuck;
            }
        }
        tier += 1;
    };
    Solved {
        state,
        steps,
        black: cells
            .into_iter()
            .map(|c| match c {
                BLACK => Some(true),
                WHITE => Some(false),
                _ => None,
            })
            .collect(),
        tier: highest,
        work,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub state: State,
    pub tier: u8,
    pub steps: usize,
    pub technique_counts: Vec<usize>,
    pub technique_cells: Vec<usize>,
    pub tier_counts: [usize; 8],
    pub read_rounds: [usize; 3],
    pub pair_reads: usize,
    pub trials: usize,
    pub nested_trials: usize,
    pub max_depth: u32,
    pub case_splits: usize,
    pub max_cases: u32,
    pub work: u64,
    pub max_step_work: u64,
    pub w: usize,
    pub h: usize,
    pub cells: usize,
    pub circles: usize,
    pub numbered: usize,
    pub tier1_cells: usize,
}

pub fn summary(p: &Puzzle, solved: &Solved) -> Summary {
    summarize(p, solved, techniques::techniques())
}

pub(crate) fn summarize(
    p: &Puzzle,
    solved: &Solved,
    info: &[techniques::TechniqueInfo],
) -> Summary {
    let mut result = Summary {
        state: solved.state,
        tier: solved.tier,
        steps: solved.steps.len(),
        technique_counts: vec![0; info.len()],
        technique_cells: vec![0; info.len()],
        tier_counts: [0; 8],
        read_rounds: [0; 3],
        pair_reads: 0,
        trials: 0,
        nested_trials: 0,
        max_depth: 0,
        case_splits: 0,
        max_cases: 0,
        work: solved.work,
        max_step_work: 0,
        w: p.w(),
        h: p.h(),
        cells: p.len(),
        circles: p.clues().iter().filter(|&&c| c != Clue::None).count(),
        numbered: p
            .clues()
            .iter()
            .filter(|c| matches!(c, Clue::Number(_)))
            .count(),
        tier1_cells: 0,
    };
    result.tier1_cells = result.circles;
    let mut initial = true;
    for step in &solved.steps {
        let all = techniques::all_techniques();
        let i = all.iter().position(|t| t.id == step.technique).unwrap();
        // A caller may also pass a trace from patterns::solve or gates::solve to
        // summary. Widen to the shortest public list that holds the technique:
        // patterns::techniques(), gates::techniques() or gates::deep_techniques().
        if i >= result.technique_counts.len() {
            let width = [techniques::gates::INDEX, techniques::gates::INDEX + 2]
                .into_iter()
                .find(|&width| i < width)
                .unwrap_or(all.len());
            result.technique_counts.resize(width, 0);
            result.technique_cells.resize(width, 0);
        }
        result.technique_counts[i] += 1;
        let n = step.black.len() + step.white.len();
        result.technique_cells[i] += n;
        result.tier_counts[usize::from(step.tier - 1)] += 1;
        if let Some(rounds) = step.rounds {
            result.read_rounds[usize::from(rounds - 1)] += 1;
        }
        result.pair_reads += usize::from(step.pivot.is_some());
        result.max_depth = result.max_depth.max(step.depth.unwrap_or(0));
        result.trials += usize::from(step.tier == 6);
        result.nested_trials += usize::from(step.tier == 7);
        result.case_splits += usize::from(step.technique == "case_split");
        result.max_cases = result.max_cases.max(step.cases.unwrap_or(0));
        result.max_step_work = result.max_step_work.max(step.work);
        initial &= step.tier == 1;
        if initial {
            result.tier1_cells += n;
        }
    }
    result
}

#[test]
fn large_board_budget() {
    let limits = Limits {
        large_total_work: Some(25_000_000),
        ..Limits::default()
    };
    assert_eq!(limits.total_work_for(400), 80_000_000);
    assert_eq!(limits.total_work_for(401), 25_000_000);
    let explicit = Limits {
        large_total_work: None,
        ..limits.clone()
    };
    assert_eq!(explicit.total_work_for(401), 80_000_000);
    let smaller = Limits {
        total_work: 1_000,
        ..limits
    };
    assert_eq!(smaller.total_work_for(401), 1_000);
    let long = Limits::extended();
    assert_eq!(long.trial_work_for(400), 5_000_000);
    assert_eq!(long.trial_work_for(401), 120_000_000);
}

#[test]
fn gate_priority_uses_adopted_stars_and_not_local_tier() {
    let p = crate::puzzlink::parse("nurimisaki/6/6/m.q.s.h").unwrap();
    let s = solve(
        &p,
        &Limits {
            max_tier: 4,
            ..Limits::default()
        },
    );
    assert_eq!(s.tier, 4);
    assert!(!gate_first(&s.steps));
    let mut steps = s.steps;
    let last = steps.last_mut().unwrap();
    last.technique = "unavoidable_hit";
    last.tier = 1;
    assert!(gate_first(&steps));
    let last = steps.last_mut().unwrap();
    last.technique = "nested_trial";
    last.tier = 7;
    assert!(gate_first(&steps));
}
