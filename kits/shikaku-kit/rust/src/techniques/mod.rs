use super::*;

pub(super) fn common_rect(list: &[Rect]) -> Rect {
    let mut common = list[0];
    for &r in &list[1..] {
        let x = common.x.max(r.x);
        let y = common.y.max(r.y);
        common = Rect {
            x,
            y,
            w: (common.x + common.w).min(r.x + r.w).saturating_sub(x),
            h: (common.y + common.h).min(r.y + r.h).saturating_sub(y),
        };
    }
    common
}

pub(super) fn basic(p: &Puzzle, d: &Domains, reach: &Reach) -> Vec<Deduction> {
    let mut pending = d.owner.clone();
    let mut out = Vec::new();
    for (id, list) in d.rects.iter().enumerate() {
        let common = common_rect(list);
        let cells: Vec<_> = common
            .cells(p.w())
            .filter(|&i| pending[i].is_none())
            .map(|i| (i, id))
            .collect();
        if !cells.is_empty() {
            for &(i, id) in &cells {
                pending[i] = Some(id);
            }
            out.push(Deduction {
                reason: if list.len() == 1 { ONLY_RECT } else { COMMON },
                cells,
                focus: vec![p.numbers()[id].0],
                assumed: vec![],
                rounds: None,
                excluded: vec![],
            });
        }
    }
    let mut groups = vec![Vec::new(); d.rects.len()];
    for (i, ids) in reach.by_cell.iter().enumerate() {
        // A simultaneous conflict will be caught by the next refresh.
        if ids.len() == 1 && pending[i].is_none() {
            groups[ids[0]].push((i, ids[0]));
        }
    }
    for (id, cells) in groups.into_iter().enumerate() {
        if !cells.is_empty() {
            out.push(Deduction {
                reason: ONLY_OWNER,
                focus: std::iter::once(p.numbers()[id].0)
                    .chain(cells.iter().map(|&(i, _)| i))
                    .collect(),
                cells,
                assumed: vec![],
                rounds: None,
                excluded: vec![],
            });
        }
    }
    out
}
pub(super) fn apply(d: &mut Domains, changes: &[(usize, usize)]) -> Outcome<()> {
    for &(i, id) in changes {
        if d.owner[i].is_some_and(|v| v != id) {
            return Err(Stop::Placement);
        }
        d.owner[i] = Some(id);
    }
    Ok(())
}
pub(super) fn exclude(
    p: &Puzzle,
    d: &mut Domains,
    excluded: &[(usize, usize)],
    b: &mut Budget,
) -> Outcome<()> {
    b.charge(excluded.iter().map(|&(_, id)| d.rects[id].len()).sum())?;
    for &(i, id) in excluded {
        d.rects[id].retain(|r| !r.contains(i, p.w()));
    }
    Ok(())
}
pub(super) fn basic_rounds(
    p: &Puzzle,
    d: &mut Domains,
    b: &mut Budget,
    max: usize,
    rounds: &mut usize,
) -> Outcome<()> {
    for round in 1..=max {
        *rounds = round;
        let reach = refresh(p, d, b)?;
        let changes = basic(p, d, &reach);
        if changes.is_empty() {
            return Ok(());
        }
        for change in changes {
            apply(d, &change.cells)?;
        }
        if round == max {
            refresh(p, d, b)?;
            return Ok(());
        }
    }
    Ok(())
}
// Reject a placement that leaves a cell without a compatible covering rectangle.
pub(super) fn strand_filter(
    p: &Puzzle,
    d: &mut Domains,
    reach: &Reach,
    b: &mut Budget,
) -> Outcome<Option<Vec<usize>>> {
    for id in 0..d.rects.len() {
        if d.rects[id].len() < 2 {
            continue;
        }
        let mut keep = Vec::new();
        let mut focus = vec![p.numbers()[id].0];
        'candidate: for &r in &d.rects[id] {
            let mut affected = vec![false; d.rects.len()];
            b.charge(r.area() + p.len())?;
            for i in r.cells(p.w()) {
                for &other in &reach.by_cell[i] {
                    if other != id {
                        affected[other] = true;
                    }
                }
            }
            for (i, ids) in reach.by_cell.iter().enumerate() {
                if r.contains(i, p.w()) || ids.iter().any(|&v| v != id && !affected[v]) {
                    continue;
                }
                let mut covered = false;
                'owners: for &other in ids {
                    if other == id {
                        continue;
                    }
                    for &candidate in &d.rects[other] {
                        b.charge(1)?;
                        if candidate.contains(i, p.w()) && !candidate.overlaps(r) {
                            covered = true;
                            break 'owners;
                        }
                    }
                }
                if !covered {
                    focus.push(i);
                    focus.extend(ids.iter().map(|&v| p.numbers()[v].0));
                    continue 'candidate;
                }
            }
            keep.push(r);
        }
        if keep.len() != d.rects[id].len() {
            d.rects[id] = keep;
            return Ok(Some(focus));
        }
    }
    Ok(None)
}
pub(super) fn pair_filter(
    p: &Puzzle,
    d: &mut Domains,
    reach: &Reach,
    b: &mut Budget,
) -> Outcome<Option<Vec<usize>>> {
    let mut pairs = std::collections::BTreeMap::<(usize, usize), Vec<usize>>::new();
    for (i, ids) in reach.by_cell.iter().enumerate() {
        if let [a, c] = ids[..] {
            pairs.entry((a, c)).or_default().push(i);
        }
    }
    for ((a, c), cells) in pairs {
        let mut ka = vec![false; d.rects[a].len()];
        let mut kc = vec![false; d.rects[c].len()];
        for (i, &r) in d.rects[a].iter().enumerate() {
            for (j, &s) in d.rects[c].iter().enumerate() {
                b.charge(1 + cells.len())?;
                if !r.overlaps(s)
                    && cells
                        .iter()
                        .all(|&v| r.contains(v, p.w()) || s.contains(v, p.w()))
                {
                    ka[i] = true;
                    kc[j] = true;
                }
            }
        }
        if ka.contains(&false) || kc.contains(&false) {
            for (id, keep) in [(a, ka), (c, kc)] {
                d.rects[id] = d.rects[id]
                    .iter()
                    .zip(keep)
                    .filter_map(|(&r, k)| k.then_some(r))
                    .collect();
            }
            return Ok(Some(
                [vec![p.numbers()[a].0, p.numbers()[c].0], cells].concat(),
            ));
        }
    }
    Ok(None)
}
pub(super) fn area_filter(
    p: &Puzzle,
    d: &mut Domains,
    reach: &Reach,
    b: &mut Budget,
) -> Outcome<Option<Vec<usize>>> {
    // Tight sets of one or two overlapping clue reaches.
    for a in 0..d.rects.len() {
        let Clue::Number(na) = p.numbers()[a].1 else {
            continue;
        };
        for c in a..d.rects.len() {
            let Clue::Number(nc) = p.numbers()[c].1 else {
                continue;
            };
            b.charge(reach.by_clue[a].len())?;
            if a != c
                && !reach.by_clue[a]
                    .iter()
                    .any(|&i| reach.by_cell[i].contains(&c))
            {
                continue;
            }
            b.charge(p.len())?;
            let mut union = vec![false; p.len()];
            for &i in reach.by_clue[a].iter().chain(&reach.by_clue[c]) {
                union[i] = true;
            }
            let area = na as usize + if a == c { 0 } else { nc as usize };
            let count = union.iter().filter(|&&v| v).count();
            if area > count {
                return Err(Stop::Placement);
            }
            if area != count {
                continue;
            }
            for other in 0..d.rects.len() {
                if other == a || other == c {
                    continue;
                }
                let mut keep = Vec::new();
                for &r in &d.rects[other] {
                    b.charge(r.area())?;
                    if !r.cells(p.w()).any(|i| union[i]) {
                        keep.push(r);
                    }
                }
                if keep.len() != d.rects[other].len() {
                    d.rects[other] = keep;
                    return Ok(Some(vec![
                        p.numbers()[a].0,
                        p.numbers()[c].0,
                        p.numbers()[other].0,
                    ]));
                }
            }
        }
    }
    // A vertical or horizontal cut defines a region along the board edge.
    // Each clue contributes a minimum and maximum number of cells to it.
    // If their sum is tight, every contribution must attain that bound.
    for horizontal in [false, true] {
        let (length, other_length) = if horizontal {
            (p.h(), p.w())
        } else {
            (p.w(), p.h())
        };
        for cut in 1..length {
            let contribution = |r: Rect| {
                let (start, size, cross) = if horizontal {
                    (r.y, r.h, r.w)
                } else {
                    (r.x, r.w, r.h)
                };
                cut.saturating_sub(start).min(size) * cross
            };
            let mut ranges = Vec::with_capacity(d.rects.len());
            for list in &d.rects {
                b.charge(list.len())?;
                let mut min = usize::MAX;
                let mut max = 0;
                for &r in list {
                    let a = contribution(r);
                    min = min.min(a);
                    max = max.max(a);
                }
                ranges.push((min, max));
            }
            let low = ranges.iter().map(|&(min, _)| min).sum::<usize>();
            let high = ranges.iter().map(|&(_, max)| max).sum::<usize>();
            let capacity = cut * other_length;
            if low > capacity || high < capacity {
                return Err(Stop::Placement);
            }
            if low != capacity && high != capacity {
                continue;
            }
            let mut changed = false;
            let mut focus = Vec::new();
            for (id, list) in d.rects.iter_mut().enumerate() {
                let (min, max) = ranges[id];
                if min == max {
                    continue;
                }
                let expected = if low == capacity { min } else { max };
                b.charge(list.len())?;
                list.retain(|&r| contribution(r) == expected);
                focus.push(p.numbers()[id].0);
                changed = true;
            }
            if changed {
                focus.extend((0..other_length).map(|i| {
                    if horizontal {
                        (cut - 1) * p.w() + i
                    } else {
                        i * p.w() + cut - 1
                    }
                }));
                return Ok(Some(focus));
            }
        }
    }
    Ok(None)
}
fn targets(p: &Puzzle, d: &Domains, reach: &Reach, near: Option<usize>) -> Vec<usize> {
    let mut cells: Vec<_> = (0..p.len())
        .filter(|&i| {
            d.owner[i].is_none()
                && reach.by_cell[i].len() > 1
                && near.is_none_or(|j| {
                    (i % p.w()).abs_diff(j % p.w()) + (i / p.w()).abs_diff(j / p.w()) <= 8
                })
        })
        .collect();
    cells.sort_by_cached_key(|&i| {
        let (x, y) = (i % p.w(), i / p.w());
        let adjacent = [
            (x > 0).then(|| i - 1),
            (x + 1 < p.w()).then(|| i + 1),
            (y > 0).then(|| i - p.w()),
            (y + 1 < p.h()).then(|| i + p.w()),
        ]
        .into_iter()
        .flatten()
        .filter(|&j| d.owner[j].is_some())
        .count();
        (
            reach.by_cell[i].len(),
            std::cmp::Reverse(adjacent),
            !reach.by_cell[i].iter().any(|&id| d.rects[id].len() == 2),
            i,
        )
    });
    cells
}
pub(super) fn trial(
    p: &Puzzle,
    d: &Domains,
    reach: &Reach,
    b: &mut Budget,
    tier: u8,
    near: Option<usize>,
) -> Outcome<Option<Deduction>> {
    let max_rounds = match tier {
        4 => 1,
        5 => 3,
        _ => usize::MAX,
    };
    for i in targets(p, d, reach, near) {
        let mut common: Option<Vec<Option<usize>>> = None;
        let mut failed = Vec::new();
        let mut failure = Stop::Placement;
        let mut rounds = 0;
        for &id in &reach.by_cell[i] {
            b.charge(p.len() + d.rects.iter().map(Vec::len).sum::<usize>())?;
            let mut branch = d.clone();
            branch.owner[i] = Some(id);
            let mut branch_rounds = 0;
            let run = (|| {
                basic_rounds(p, &mut branch, b, max_rounds, &mut branch_rounds)?;
                if tier == 7 {
                    loop {
                        let r = refresh(p, &mut branch, b)?;
                        let Some(next) = trial(p, &branch, &r, b, 6, Some(i))? else {
                            break;
                        };
                        exclude(p, &mut branch, &next.excluded, b)?;
                        apply(&mut branch, &next.cells)?;
                        basic_rounds(p, &mut branch, b, usize::MAX, &mut branch_rounds)?;
                    }
                }
                Ok(())
            })();
            match run {
                Err(Stop::Budget) => return Err(Stop::Budget),
                Err(e) => {
                    failed.push((i, id));
                    failure = e;
                    rounds = rounds.max(branch_rounds);
                }
                Ok(()) => {
                    if let Some(shared) = common.as_mut() {
                        for (a, c) in shared.iter_mut().zip(&branch.owner) {
                            if *a != *c {
                                *a = None;
                            }
                        }
                    } else {
                        common = Some(branch.owner);
                    }
                }
            }
        }
        let common = common.ok_or(failure)?;
        let cells: Vec<_> = if tier <= 5 {
            if failed.len() + 1 == reach.by_cell[i].len() {
                common[i].map(|id| vec![(i, id)]).unwrap_or_default()
            } else {
                vec![]
            }
        } else {
            common
                .iter()
                .enumerate()
                .filter_map(|(j, &id)| {
                    if d.owner[j].is_none() {
                        id.map(|v| (j, v))
                    } else {
                        None
                    }
                })
                .collect()
        };
        if !cells.is_empty() || !failed.is_empty() {
            let reason = match tier {
                4 if failure == Stop::Uncovered => READ_STRAND,
                4 if failure == Stop::Area => READ_AREA,
                4 => READ_SQUEEZE,
                5 => SHORT_READ,
                6 => TRIAL,
                _ => NESTED_TRIAL,
            };
            let assumed = if tier >= 6 || failed.is_empty() {
                reach.by_cell[i].iter().map(|&id| (i, id)).collect()
            } else {
                failed.clone()
            };
            return Ok(Some(Deduction {
                reason,
                cells,
                focus: std::iter::once(i)
                    .chain(reach.by_cell[i].iter().map(|&id| p.numbers()[id].0))
                    .collect(),
                assumed,
                rounds: (tier <= 5).then_some(rounds.max(1).min(max_rounds) as u8),
                excluded: failed,
            }));
        }
    }
    Ok(None)
}
