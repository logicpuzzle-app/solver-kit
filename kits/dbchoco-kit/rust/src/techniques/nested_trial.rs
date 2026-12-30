use super::*;
pub(in crate::solver) fn advance(
    p: &Puzzle,
    outer: usize,
    b: &mut read::Branch,
    budget: &mut Budget,
) {
    if b.conflict.is_some() {
        return;
    }
    for _ in 0..8 {
        let mut changed = false;
        for e in read::order(p, &b.walls, Some(outer), &b.cache) {
            if budget.exhausted() {
                return;
            }
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(250_000),
            };
            let x = read::branch(p, &b.walls, (e, true), 32, 2, &mut local, &b.cache);
            budget.work += local.work;
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(250_000),
            };
            let y = read::branch(p, &b.walls, (e, false), 32, 2, &mut local, &b.cache);
            budget.work += local.work;
            if x.conflict.is_some() && y.conflict.is_some() {
                b.conflict = x.conflict;
                return;
            }
            if x.conflict.is_some() || y.conflict.is_some() {
                let next = if x.conflict.is_some() { y } else { x };
                b.chain.push((e, next.walls[e].unwrap()));
                b.chain.extend(next.chain);
                b.focus.extend(next.focus);
                b.walls = next.walls;
                b.cache = next.cache;
                changed = true;
                break;
            }
            let mut common: Vec<_> = (0..b.walls.len())
                .filter_map(|i| {
                    if b.walls[i].is_none() && x.walls[i] == y.walls[i] {
                        x.walls[i].map(|v| (i, v))
                    } else {
                        None
                    }
                })
                .collect();
            if common.is_empty() {
                let mut local = Budget {
                    work: 0,
                    limit: budget.limit.saturating_sub(budget.work).min(100_000),
                };
                match b.cache.merge_branches(p, &b.walls, &x, &y, &mut local) {
                    Err(conflict) => {
                        b.conflict = Some(conflict);
                        return;
                    }
                    Ok(Some((marks, cache))) => {
                        common = marks;
                        b.cache = cache;
                    }
                    Ok(None) => {}
                }
                budget.work += local.work;
            }
            if !common.is_empty() {
                b.focus.extend(x.focus);
                b.focus.extend(y.focus);
                for &(i, value) in &common {
                    b.walls[i] = Some(value)
                }
                b.chain.extend(common);
                changed = true;
                break;
            }
        }
        if !changed {
            return;
        }
    }
}
#[cfg(test)]
#[test]
fn inner_trial_propagates() {
    let p = super::fixtures::puzzle(
        2,
        2,
        &[false, false, true, true],
        &[(0, 1), (1, 1), (2, 1), (3, 1)],
    );
    let mut b = read::Branch {
        walls: vec![Some(true), None, None, None],
        chain: Vec::new(),
        focus: Vec::new(),
        rounds: 1,
        conflict: None,
        cache: shape_list::Cache::new(&p),
    };
    advance(&p, 0, &mut b, &mut super::fixtures::budget());
    assert_eq!(
        b.walls,
        vec![Some(true), Some(true), Some(false), Some(false)]
    );
}
