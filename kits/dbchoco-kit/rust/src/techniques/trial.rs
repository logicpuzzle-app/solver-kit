use super::*;
pub(in crate::solver) fn find(
    p: &Puzzle,
    walls: &[Option<bool>],
    tier: u8,
    budget: &mut Budget,
    cache: &shape_list::Cache,
) -> Result<Option<Deduction>, Conflict> {
    if tier == 6 {
        let mut local = Budget {
            work: 0,
            limit: budget.limit / 3,
        };
        let result = pass(p, walls, false, false, &mut local, cache);
        budget.work += local.work;
        if !matches!(result, Ok(None)) {
            return result;
        }
    }
    pass(p, walls, tier == 6, tier == 7, budget, cache)
}
fn pass(
    p: &Puzzle,
    walls: &[Option<bool>],
    full: bool,
    nested: bool,
    budget: &mut Budget,
    cache: &shape_list::Cache,
) -> Result<Option<Deduction>, Conflict> {
    let cap = if nested {
        4_000_000
    } else if full {
        1_500_000
    } else {
        150_000
    };
    let mut used_nested;
    let order = if full || nested {
        read::order_full(p, walls, cache)
    } else {
        read::order(p, walls, None, cache)
    };
    for e in order {
        if budget.exhausted() {
            break;
        }
        // Give each side a bounded share, so a difficult first branch cannot
        // consume the entire allowance before other edges are tried.
        let mut local = Budget {
            work: 0,
            limit: budget
                .limit
                .saturating_sub(budget.work)
                .min(if nested { cap / 4 } else { cap }),
        };
        let mut left = read::branch(
            p,
            walls,
            (e, true),
            u8::MAX,
            if full || nested { 3 } else { 2 },
            &mut local,
            cache,
        );
        used_nested = false;
        if nested && left.conflict.is_none() {
            let before = left.chain.len();
            local.limit = budget.limit.saturating_sub(budget.work).min(cap);
            nested_trial::advance(p, e, &mut left, &mut local);
            used_nested = left.chain.len() > before || left.conflict.is_some();
        }
        budget.work += local.work;
        if left.conflict.is_some() {
            let mut d = Deduction::new(
                if used_nested { "nested_trial" } else { "trial" },
                vec![(e, false)],
                left.focus,
            );
            d.assumed = vec![(e, true)];
            d.chain = left.chain;
            return Ok(Some(d));
        }
        let mut local = Budget {
            work: 0,
            limit: budget
                .limit
                .saturating_sub(budget.work)
                .min(if nested { cap / 4 } else { cap }),
        };
        let mut right = read::branch(
            p,
            walls,
            (e, false),
            u8::MAX,
            if full || nested { 3 } else { 2 },
            &mut local,
            cache,
        );
        if nested && right.conflict.is_none() {
            let before = right.chain.len();
            local.limit = budget.limit.saturating_sub(budget.work).min(cap);
            nested_trial::advance(p, e, &mut right, &mut local);
            used_nested |= right.chain.len() > before || right.conflict.is_some();
        }
        budget.work += local.work;
        let (mut marks, assumed, chain, focus) = if right.conflict.is_some() {
            (
                vec![(e, true)],
                vec![(e, false)],
                right.chain.clone(),
                right.focus.clone(),
            )
        } else {
            let marks = (0..walls.len())
                .filter_map(|i| {
                    if walls[i].is_none() && left.walls[i] == right.walls[i] {
                        left.walls[i].map(|v| (i, v))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let mut focus = left.focus.clone();
            focus.extend(&right.focus);
            (marks, vec![(e, true), (e, false)], Vec::new(), focus)
        };
        if marks.is_empty() && left.conflict.is_none() && right.conflict.is_none() {
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(200_000),
            };
            if let Some((found, _)) = cache.merge_branches(p, walls, &left, &right, &mut local)? {
                marks = found;
            }
            budget.work += local.work;
        }
        if !marks.is_empty() {
            let mut d = Deduction::new(
                if used_nested { "nested_trial" } else { "trial" },
                marks,
                focus,
            );
            d.assumed = assumed;
            d.chain = chain;
            return Ok(Some(d));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn trial_rejects_single_color() {
    let p = super::fixtures::puzzle(2, 1, &[false, true], &[]);
    let d = find(
        &p,
        &[None],
        6,
        &mut super::fixtures::budget(),
        &shape_list::Cache::new(&p),
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.assumed, vec![(0, true)]);
    assert_eq!(d.marks, vec![(0, false)]);
}
