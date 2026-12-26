use crate::{
    board::Geometry,
    check_solution,
    techniques::{
        self,
        trial::{try_cells, Budget},
        Context, BLACK, LOCAL, OPEN, WHITE,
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
    pub total_work: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tier: 7,
            trial_work: 2_000_000,
            total_work: 10_000_000,
        }
    }
}

pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    let g = Geometry::new(p);
    let mut cells = vec![OPEN; p.len()];
    for &i in &g.circles {
        cells[i] = WHITE;
    }
    let mut steps = Vec::new();
    let mut work = 0;
    let mut step_work = 0;
    let mut highest = 0;
    let mut tier = 1;
    let max_tier = if limits.trial_work == 0 || limits.total_work == 0 {
        limits.max_tier.min(5)
    } else {
        limits.max_tier.min(7)
    };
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
        if tier <= 5 {
            for &(index, apply) in LOCAL
                .iter()
                .filter(|(i, _)| techniques::techniques()[*i].tier == tier)
            {
                let mut ctx = Context::new(&mut cells, index, true);
                if apply(&g, &mut ctx).is_err() {
                    break 'solve State::Broken;
                }
                if let Some(step) = ctx.step {
                    highest = highest.max(tier);
                    steps.push(step);
                    tier = 1;
                    continue 'solve;
                }
            }
        } else {
            let mut budget = Budget {
                used: 0,
                limit: (limits.trial_work - step_work).min(limits.total_work - work),
            };
            let deduction = try_cells(&g, &cells, &mut budget, tier == 7, None);
            work += budget.used;
            step_work += budget.used;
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
                    highest = highest.max(tier);
                    steps.push(step);
                    tier = 1;
                    continue;
                }
                Err(()) => break State::Broken,
                Ok(None) => {}
            }
            if work >= limits.total_work || step_work >= limits.trial_work {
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
    pub tier_counts: [usize; 7],
    pub read_rounds: [usize; 3],
    pub pair_reads: usize,
    pub trials: usize,
    pub nested_trials: usize,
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
    let info = techniques::techniques();
    let mut result = Summary {
        state: solved.state,
        tier: solved.tier,
        steps: solved.steps.len(),
        technique_counts: vec![0; info.len()],
        technique_cells: vec![0; info.len()],
        tier_counts: [0; 7],
        read_rounds: [0; 3],
        pair_reads: 0,
        trials: 0,
        nested_trials: 0,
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
        let i = info.iter().position(|t| t.id == step.technique).unwrap();
        result.technique_counts[i] += 1;
        let n = step.black.len() + step.white.len();
        result.technique_cells[i] += n;
        result.tier_counts[usize::from(step.tier - 1)] += 1;
        if let Some(rounds) = step.rounds {
            result.read_rounds[usize::from(rounds - 1)] += 1;
        }
        result.pair_reads += usize::from(step.pivot.is_some());
        result.trials += usize::from(step.tier == 6);
        result.nested_trials += usize::from(step.tier == 7);
        result.max_step_work = result.max_step_work.max(step.work);
        initial &= step.tier == 1;
        if initial {
            result.tier1_cells += n;
        }
    }
    result
}
