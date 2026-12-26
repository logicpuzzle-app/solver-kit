//! Deterministic two-colour lookahead. A complete fast sweep is charged by
//! its board area, so the budget also bounds effort on large boards.
use super::*;
use crate::solver::Step;

pub(crate) struct Budget {
    pub used: u64,
    pub limit: u64,
}

impl Budget {
    fn charge(&mut self, amount: u64) -> bool {
        if amount > self.limit - self.used {
            self.used = self.limit;
            return false;
        }
        self.used += amount;
        true
    }
}

enum Outcome {
    Live,
    Broken,
    Limited,
}

fn propagate(
    g: &Geometry<'_>,
    cells: &mut [u8],
    budget: &mut Budget,
    nested: bool,
    focus: usize,
) -> Outcome {
    loop {
        if !budget.charge(g.p.len() as u64) {
            return Outcome::Limited;
        }
        let mut changed = false;
        // Fast sweeps apply multiple independent deductions without building
        // histories. Connectivity uses linear traversals.
        for (index, apply) in FAST.iter().enumerate() {
            let mut ctx = Context::new(cells, index, false);
            if apply(g, &mut ctx).is_err() {
                return Outcome::Broken;
            }
            changed |= ctx.changed;
        }
        if changed {
            continue;
        }
        if !cells.contains(&OPEN) {
            let black: Vec<_> = cells.iter().map(|&c| c == BLACK).collect();
            return if crate::check_solution(g.p, &black).is_ok() {
                Outcome::Live
            } else {
                Outcome::Broken
            };
        }
        if nested {
            match try_cells(g, cells, budget, false, Some(focus)) {
                Ok(Some(step)) => {
                    for i in step.black {
                        cells[i] = BLACK;
                    }
                    for i in step.white {
                        cells[i] = WHITE;
                    }
                    continue;
                }
                Err(()) => return Outcome::Broken,
                _ => {}
            }
        }
        return Outcome::Live;
    }
}

pub(crate) fn try_cells(
    g: &Geometry<'_>,
    cells: &[u8],
    budget: &mut Budget,
    nested: bool,
    focus: Option<usize>,
) -> Result<Option<Step>, ()> {
    let mut targets: Vec<_> = (0..cells.len())
        .filter(|&i| {
            cells[i] == OPEN && g.neighbours[i].iter().flatten().any(|&j| cells[j] != OPEN)
        })
        .collect();
    if targets.is_empty() {
        targets.extend((0..cells.len()).filter(|&i| cells[i] == OPEN));
    }
    targets.sort_by_key(|&i| {
        let fixed = g.neighbours[i]
            .iter()
            .flatten()
            .filter(|&&j| cells[j] != OPEN)
            .count();
        let circles = g.neighbours[i]
            .iter()
            .flatten()
            .filter(|&&j| g.p.clues()[j] != Clue::None)
            .count();
        let distance = focus.map_or(0, |j| {
            (i % g.p.w()).abs_diff(j % g.p.w()) + (i / g.p.w()).abs_diff(j / g.p.w())
        });
        (
            distance,
            std::cmp::Reverse(circles),
            std::cmp::Reverse(fixed),
            i,
        )
    });
    for i in targets {
        if focus.is_some_and(|j| {
            (i % g.p.w()).abs_diff(j % g.p.w()) + (i / g.p.w()).abs_diff(j / g.p.w()) > 10
        }) {
            continue;
        }
        let mut a = cells.to_vec();
        a[i] = BLACK;
        let first = branch(g, &mut a, budget, nested, i);
        let mut b = cells.to_vec();
        b[i] = WHITE;
        let second = branch(g, &mut b, budget, nested, i);
        if matches!((&first, &second), (Outcome::Broken, Outcome::Broken)) {
            return Err(());
        }
        let (marks, assumed) = match (first, second) {
            (Outcome::Broken, _) => (vec![(i, WHITE)], (i, true)),
            (_, Outcome::Broken) => (vec![(i, BLACK)], (i, false)),

            _ => (
                (0..cells.len())
                    .filter(|&j| cells[j] == OPEN && a[j] != OPEN && a[j] == b[j])
                    .map(|j| (j, a[j]))
                    .collect(),
                (i, true),
            ),
        };
        if !marks.is_empty() {
            return Ok(Some(Step {
                technique: if nested { "nested_trial" } else { "trial" },
                tier: if nested { 7 } else { 6 },
                black: marks
                    .iter()
                    .filter_map(|&(j, c)| (c == BLACK).then_some(j))
                    .collect(),
                white: marks
                    .iter()
                    .filter_map(|&(j, c)| (c == WHITE).then_some(j))
                    .collect(),
                focus: vec![i],
                assumed: vec![assumed],
                end: None,
                pivot: None,
                rounds: None,
                chain: Vec::new(),
                work: 0,
            }));
        }
        if budget.used >= budget.limit {
            break;
        }
    }
    Ok(None)
}

fn branch(
    g: &Geometry<'_>,
    cells: &mut [u8],
    budget: &mut Budget,
    nested: bool,
    focus: usize,
) -> Outcome {
    if !nested {
        return propagate(g, cells, budget, false, focus);
    }
    // Allocate a bounded amount to each outer branch so one unproductive
    // assumption does not consume the entire nested search.
    let cap = (g.p.len() as u64) * 400;
    let mut local = Budget {
        used: 0,
        limit: cap.min(budget.limit - budget.used),
    };
    let result = propagate(g, cells, &mut local, true, focus);
    budget.used += local.used;
    result
}

#[test]
fn two_colour_trials() {
    let p = crate::puzzlink::parse("nurimisaki/2/2/22").unwrap();
    let g = Geometry::new(&p);
    let cells = [WHITE, WHITE, OPEN, OPEN];
    for nested in [false, true] {
        let mut budget = Budget {
            used: 0,
            limit: 1000,
        };
        let step = try_cells(&g, &cells, &mut budget, nested, None)
            .unwrap()
            .unwrap();
        assert_eq!(step.black, vec![2]);
        assert_eq!(step.assumed, vec![(2, false)]);
        assert_eq!(step.tier, if nested { 7 } else { 6 });
    }
}
