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

#[cfg(test)]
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
        if d.owner[i].is_none() {
            d.assigned.push((i, id));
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
        d.dirty.insert(id);
    }
    Ok(())
}
#[cfg(test)]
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
    cache: &mut Incremental,
    b: &mut Budget,
) -> Outcome<Option<Vec<usize>>> {
    let reach = &cache.reach;
    let scratch = &mut cache.strand;
    for &id in &reach.active {
        let mut keep = Vec::new();
        let mut focus = vec![p.numbers()[id].0];
        'candidate: for &r in &d.rects[id] {
            let stamp = scratch.next();
            let mut affected = vec![id];
            scratch.affected[id] = stamp;
            b.charge(r.area() + p.len())?;
            for i in r.cells(p.w()) {
                for &other in &reach.by_cell[i] {
                    if scratch.affected[other] != stamp {
                        scratch.affected[other] = stamp;
                        affected.push(other);
                    }
                }
            }
            // Only these reaches could contain a stranded cell. The
            // reusable marks avoid a board scan or a set allocation per
            // candidate, even for broad unknown rectangles.
            let mut cells = Vec::new();
            for other in affected {
                for &i in &reach.by_clue[other] {
                    if scratch.seen[i] == stamp {
                        continue;
                    }
                    scratch.seen[i] = stamp;
                    if !r.contains(i, p.w())
                        && reach.by_cell[i]
                            .iter()
                            .all(|&v| scratch.affected[v] == stamp)
                    {
                        cells.push(i);
                    }
                }
            }
            cells.sort_unstable();
            for i in cells {
                let ids = &reach.by_cell[i];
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
            d.dirty.insert(id);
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
    for (&(a, c), cells) in &reach.pairs {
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
                d.dirty.insert(id);
                d.rects[id] = d.rects[id]
                    .iter()
                    .zip(keep)
                    .filter_map(|(&r, k)| k.then_some(r))
                    .collect();
            }
            return Ok(Some(
                std::iter::once(p.numbers()[a].0)
                    .chain(std::iter::once(p.numbers()[c].0))
                    .chain(cells.iter().copied())
                    .collect(),
            ));
        }
    }
    Ok(None)
}
pub(super) fn area_filter(
    p: &Puzzle,
    d: &mut Domains,
    cache: &Incremental,
    b: &mut Budget,
) -> Outcome<Option<Vec<usize>>> {
    let reach = &cache.reach;
    let numbered = cache.numbered();
    // At a basic stall, a singleton domain has all its cells assigned
    // and cannot overlap any other reach. Charge the reference's scans
    // of these isolated numbered clues in a single prefix sum.
    let mut next_a = 0;
    for &a in &reach.active {
        let Ok(a_index) = numbered.binary_search(&a) else {
            continue;
        };
        b.charge_work(cache.fixed_area_work(next_a, a_index))?;
        next_a = a_index + 1;
        let Clue::Number(na) = p.numbers()[a].1 else {
            unreachable!()
        };
        let neighbors: BTreeSet<_> = reach.by_clue[a]
            .iter()
            .flat_map(|&i| reach.by_cell[i].iter().copied())
            .filter_map(|c| {
                numbered
                    .binary_search(&c)
                    .ok()
                    .filter(|&index| index >= a_index)
            })
            .collect();
        let mut next_c = a_index;
        for c_index in neighbors {
            let c = numbered[c_index];
            let Clue::Number(nc) = p.numbers()[c].1 else {
                unreachable!()
            };
            b.charge_work(reach.by_clue[a].len() as u64 * (c_index + 1 - next_c) as u64)?;
            next_c = c_index + 1;
            b.charge(p.len())?;
            let union: BTreeSet<_> = reach.by_clue[a]
                .iter()
                .chain(&reach.by_clue[c])
                .copied()
                .collect();
            let area = na as usize + if a == c { 0 } else { nc as usize };
            if area > union.len() {
                return Err(Stop::Placement);
            }
            if area != union.len() {
                continue;
            }
            let affected: BTreeSet<_> = union
                .iter()
                .flat_map(|&i| reach.by_cell[i].iter().copied())
                .filter(|&other| other != a && other != c)
                .collect();
            let mut next_other = 0;
            for other in affected {
                b.charge_work(cache.area_work(next_other, other, a, c))?;
                next_other = other + 1;
                let mut keep = Vec::new();
                for &r in &d.rects[other] {
                    b.charge(r.area())?;
                    if !r.cells(p.w()).any(|i| union.contains(&i)) {
                        keep.push(r);
                    }
                }
                if keep.len() != d.rects[other].len() {
                    d.rects[other] = keep;
                    d.dirty.insert(other);
                    return Ok(Some(vec![
                        p.numbers()[a].0,
                        p.numbers()[c].0,
                        p.numbers()[other].0,
                    ]));
                }
            }
            b.charge_work(cache.area_work(next_other, d.rects.len(), a, c))?;
        }
        b.charge_work(reach.by_clue[a].len() as u64 * (numbered.len() - next_c) as u64)?;
    }
    b.charge_work(cache.fixed_area_work(next_a, numbered.len()))?;

    // Sweep the edge cuts. A domain wholly past a cut contributes zero;
    // one entirely before it contributes its minimum/maximum full area.
    // Only domains that straddle the cut require inspecting candidates.
    for horizontal in [false, true] {
        let (length, other_length) = if horizontal {
            (p.h(), p.w())
        } else {
            (p.w(), p.h())
        };
        let extent = |r: Rect| {
            if horizontal {
                (r.y, r.h, r.w)
            } else {
                (r.x, r.w, r.h)
            }
        };
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for &id in &reach.active {
            let (start, end) = d.rects[id]
                .iter()
                .map(|&r| {
                    let (s, n, _) = extent(r);
                    (s, s + n)
                })
                .fold((length, 0), |(l, h), (s, e)| (l.min(s), h.max(e)));
            starts.push((start, id));
            ends.push((end, id));
        }
        starts.sort_unstable();
        ends.sort_unstable();
        let mut start_index = 0;
        let mut end_index = 0;
        let mut crossing = BTreeSet::new();
        let mut variable_ended = BTreeMap::new();
        let (mut ended_min, mut ended_max) = (0, 0);
        for cut in 1..length {
            while start_index < starts.len() && starts[start_index].0 < cut {
                crossing.insert(starts[start_index].1);
                start_index += 1;
            }
            while end_index < ends.len() && ends[end_index].0 <= cut {
                let id = ends[end_index].1;
                crossing.remove(&id);
                let (min, max) = cache.area_bounds(id);
                ended_min += min;
                ended_max += max;
                if min != max {
                    variable_ended.insert(id, (min, max));
                }
                end_index += 1;
            }
            let contribution = |r: Rect| {
                let (start, size, cross) = extent(r);
                cut.saturating_sub(start).min(size) * cross
            };
            b.charge(cache.candidate_count())?;
            let fixed = cache.fixed_cut_area(horizontal, cut);
            let (mut low, mut high) = (fixed + ended_min, fixed + ended_max);
            let mut variable = BTreeMap::new();
            for &id in &crossing {
                let (min, max) = d.rects[id]
                    .iter()
                    .map(|&r| contribution(r))
                    .fold((usize::MAX, 0), |(l, h), a| (l.min(a), h.max(a)));
                low += min;
                high += max;
                if min != max {
                    variable.insert(id, (min, max));
                }
            }
            let capacity = cut * other_length;
            if low > capacity || high < capacity {
                return Err(Stop::Placement);
            }
            if low != capacity && high != capacity {
                continue;
            }
            variable.extend(&variable_ended);
            let mut focus = Vec::new();
            for (id, (min, max)) in variable {
                let expected = if low == capacity { min } else { max };
                let list = &mut d.rects[id];
                b.charge(list.len())?;
                list.retain(|&r| contribution(r) == expected);
                d.dirty.insert(id);
                focus.push(p.numbers()[id].0);
            }
            if !focus.is_empty() {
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
    let mut cells = Vec::new();
    if let Some(j) = near {
        let (x, y) = (j % p.w(), j / p.w());
        for row in y.saturating_sub(8)..=(y + 8).min(p.h() - 1) {
            let radius = 8 - row.abs_diff(y);
            for col in x.saturating_sub(radius)..=(x + radius).min(p.w() - 1) {
                let i = row * p.w() + col;
                if d.owner[i].is_none() && reach.by_cell[i].len() > 1 {
                    cells.push(i);
                }
            }
        }
    } else {
        cells.extend((0..p.len()).filter(|&i| d.owner[i].is_none() && reach.by_cell[i].len() > 1));
    }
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
#[cfg(test)]
pub(super) fn legacy_trial(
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
                        let Some(next) = legacy_trial(p, &branch, &r, b, 6, Some(i))? else {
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

#[path = "trial.rs"]
mod incremental_trial;
pub(super) use incremental_trial::trial;
