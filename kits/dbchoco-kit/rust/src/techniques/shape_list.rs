use super::*;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

fn placements(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    budget: &mut Budget,
) -> Option<Vec<Vec<usize>>> {
    let color = b.p.gray()[fixed[0]];
    let opposite_fixed = b.fixed_color(k, !color);
    let contacts: BTreeSet<_> = region
        .iter()
        .flat_map(|&i| {
            b.p.adjacent[i].iter().filter_map(move |&(j, e)| {
                (b.p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                    .then_some(j)
            })
        })
        .collect();
    let opposite = b.reach(k, !color, &contacts.into_iter().collect::<Vec<_>>());
    let mut result = BTreeSet::new();
    for size in fixed.len().max(opposite_fixed.len())..=cap {
        if b.numbers[k].is_some_and(|n| n != size) {
            continue;
        }
        let source: Vec<_> = region
            .iter()
            .copied()
            .filter(|&i| b.numbers[b.ids[i]].is_none_or(|n| n == size))
            .collect();
        let partner: Vec<_> = opposite
            .iter()
            .copied()
            .filter(|&i| b.numbers[b.ids[i]].is_none_or(|n| n == size))
            .collect();
        result.extend(crate::polyomino::paired(
            b.p.w(),
            (&source, fixed),
            (&partner, &opposite_fixed),
            size,
            |work| budget.spend(work),
            |cells| {
                shape_copy::valid(b, cells, size)
                    && cells.iter().any(|&i| {
                        b.p.gray()[i] == color
                            && b.p.adjacent[i].iter().any(|&(j, e)| {
                                b.p.gray()[j] != color
                                    && b.walls[e] != Some(true)
                                    && cells.binary_search(&j).is_ok()
                            })
                    })
            },
        )?);
    }
    Some(result.into_iter().collect())
}
use std::rc::Rc;

#[derive(Debug)]
pub(super) struct Placement {
    pub(super) cells: Vec<usize>,
    pub(super) shape: crate::polyomino::ShapeKey,
    pub(super) marks: Marks,
    pub(super) mask: Vec<u64>,
}
pub(super) type List = Vec<Rc<Placement>>;

#[derive(Clone)]
struct Envelope {
    may: Vec<bool>,
    must: Vec<bool>,
}
#[derive(Clone)]
pub(in crate::solver) struct Cache {
    lists: Vec<Option<Rc<List>>>,
    copied: Vec<bool>,
    trial_mode: bool,
    failed: Vec<bool>,
    prior_failure: Vec<Option<(usize, usize, usize, u8)>>,
    failed_signature: Vec<u64>,
    footprint_done: Vec<u8>,
    footprint_signature: Vec<Option<u64>>,
    footprint_work: Vec<u64>,
    envelope_signature: Vec<Option<u64>>,
    envelopes: Vec<Option<Rc<Envelope>>>,
    correspondence: Option<Rc<Vec<Vec<bool>>>>,
    retried: Vec<bool>,
    failed_walls: Vec<Option<bool>>,
    pub(in crate::solver) cutoffs: u64,
    pub(in crate::solver) attempts: u64,
    pub(in crate::solver) partial_attempts: u64,
    pub(in crate::solver) partial_cutoffs: u64,
    pub(in crate::solver) cutoff_types: std::collections::BTreeMap<[usize; 4], u64>,
}
impl Cache {
    pub(in crate::solver) fn new(p: &Puzzle) -> Self {
        Self {
            lists: vec![None; p.len()],
            copied: vec![false; p.len()],
            trial_mode: false,
            failed: vec![false; p.len()],
            prior_failure: vec![None; p.len()],
            failed_signature: vec![0; p.len()],
            footprint_done: vec![0; p.len()],
            footprint_signature: vec![None; p.len()],
            footprint_work: vec![0; p.len()],
            envelope_signature: vec![None; p.len()],
            envelopes: vec![None; p.len()],
            correspondence: None,
            retried: vec![false; p.len()],
            failed_walls: Vec::new(),
            cutoffs: 0,
            attempts: 0,
            partial_attempts: 0,
            partial_cutoffs: 0,
            cutoff_types: Default::default(),
        }
    }
    pub(super) fn note_partial(&mut self, cutoff: bool) {
        self.partial_attempts += 1;
        self.partial_cutoffs += u64::from(cutoff);
    }
    fn refresh_partial(&mut self, root: usize, signature: u64) {
        if self.footprint_signature[root] != Some(signature) {
            self.footprint_signature[root] = Some(signature);
            self.footprint_done[root] = 0;
            self.footprint_work[root] = 0;
        }
    }
    pub(in crate::solver) fn begin_trial(&mut self) {
        self.trial_mode = true;
    }
    pub(in crate::solver) fn split_size(&self, a: usize, e: usize) -> usize {
        let Some(list) = self.lists[a].as_ref() else {
            return usize::MAX;
        };
        if list.len() > 128 {
            return list.len();
        }
        let walls = list
            .iter()
            .filter(|c| c.marks.binary_search(&(e, true)).is_ok())
            .count();
        walls.max(list.len() - walls)
    }
    pub(in crate::solver) fn propagate(
        &mut self,
        b: &Board<'_>,
        budget: &mut Budget,
    ) -> Result<Marks, Conflict> {
        let mut marks = vec![None; b.p.edge_count()];
        let mut lists = Vec::new();
        for k in 0..b.blocks.len() {
            let Some(list) = self.get(b, k) else {
                if let Some(mut envelope) = self.partial_envelope(b, k) {
                    if !budget.spend(b.p.len() + b.p.edge_count()) {
                        break;
                    }
                    // Opening an edge joins the entire current group.
                    // All older envelope requirements are still necessary.
                    for i in 0..b.p.len() {
                        if envelope.must[i] {
                            for &j in &b.blocks[b.ids[i]] {
                                envelope.must[j] = true;
                            }
                        }
                    }
                    if let Some(n) = b.numbers[k] {
                        for color in [false, true] {
                            let possible = (0..b.p.len())
                                .filter(|&i| b.p.gray()[i] == color && envelope.may[i])
                                .count();
                            let required = (0..b.p.len())
                                .filter(|&i| b.p.gray()[i] == color && envelope.must[i])
                                .count();
                            if possible < n || required > n {
                                return Err(Conflict::Shape);
                            }
                            if possible == n {
                                for i in 0..b.p.len() {
                                    envelope.must[i] |= b.p.gray()[i] == color && envelope.may[i];
                                }
                            }
                        }
                    }
                    if envelope
                        .must
                        .iter()
                        .zip(&envelope.may)
                        .any(|(&a, &c)| a && !c)
                    {
                        return Err(Conflict::Shape);
                    }
                    for (e, &(a, c)) in b.p.edges().iter().enumerate() {
                        let value = if envelope.must[a] && envelope.must[c] {
                            Some(false)
                        } else if (envelope.must[a] && !envelope.may[c])
                            || (envelope.must[c] && !envelope.may[a])
                        {
                            Some(true)
                        } else {
                            None
                        };
                        if let Some(v) = value {
                            if b.walls[e].is_some_and(|w| w != v)
                                || marks[e].is_some_and(|w| w != v)
                            {
                                return Err(Conflict::Shape);
                            }
                            if b.walls[e].is_none() {
                                marks[e] = Some(v);
                            }
                        }
                    }
                }
                continue;
            };
            if list.is_empty() {
                return Err(Conflict::Shape);
            }
            if !budget.spend(list.iter().map(|c| c.marks.len()).sum()) {
                break;
            }
            for (e, value) in common(b, &list) {
                if marks[e].is_some_and(|v| v != value) {
                    return Err(Conflict::Shape);
                }
                marks[e] = Some(value);
            }
            if list.len() <= 256 && b.boundary(k).any(|(_, _, e)| b.walls[e].is_none()) {
                lists.push((k, list.clone()));
            }
            self.store(b, k, list);
        }
        if marks.iter().all(Option::is_none) && !budget.exhausted() {
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(200_000),
            };
            let result = shape_pair::find(b, &mut local, self, &mut lists, false);
            budget.work += local.work;
            if let Some(d) = result? {
                return Ok(d.marks);
            }
        }
        Ok(marks
            .into_iter()
            .enumerate()
            .filter_map(|(e, v)| v.map(|v| (e, v)))
            .collect())
    }
    pub(in crate::solver) fn merge_branches(
        &self,
        p: &Puzzle,
        walls: &[Option<bool>],
        left: &read::Branch,
        right: &read::Branch,
        budget: &mut Budget,
    ) -> Result<Option<(Marks, Self)>, Conflict> {
        let b = Board::new(p, walls)?;
        let Ok(left_board) = Board::new(p, &left.walls) else {
            return Ok(None);
        };
        let Ok(right_board) = Board::new(p, &right.walls) else {
            return Ok(None);
        };
        let mut merged = self.clone();
        for (k, block) in b.blocks.iter().enumerate() {
            let root = block[0];
            let Some(a) = left.cache.get(&left_board, left_board.ids[root]) else {
                continue;
            };
            let Some(c) = right.cache.get(&right_board, right_board.ids[root]) else {
                continue;
            };
            if !budget.spend(a.iter().chain(&c).map(|p| p.cells.len()).sum()) {
                return Ok(None);
            }
            let mut union = std::collections::BTreeMap::new();
            for placement in a.into_iter().chain(c) {
                union.insert(placement.cells.clone(), placement);
            }
            merged.store(&b, k, union.into_values().collect());
        }
        let marks = merged.propagate(&b, budget)?;
        Ok(Some((marks, merged)))
    }
    pub(super) fn correspondence(&self) -> Option<&[Vec<bool>]> {
        self.correspondence.as_deref().map(Vec::as_slice)
    }
    pub(super) fn set_correspondence(&mut self, relation: Vec<Vec<bool>>) {
        self.correspondence = Some(Rc::new(relation));
    }
    fn partial_envelope(&self, b: &Board<'_>, k: usize) -> Option<Envelope> {
        let mut envelopes = b.blocks[k]
            .iter()
            .filter_map(|&i| self.envelopes[i].as_ref());
        let mut result = (**envelopes.next()?).clone();
        for envelope in envelopes {
            for (a, &c) in result.may.iter_mut().zip(&envelope.may) {
                *a &= c;
            }
            for (a, &c) in result.must.iter_mut().zip(&envelope.must) {
                *a |= c;
            }
        }
        for &i in &b.blocks[k] {
            result.must[i] = true;
        }
        Some(result)
    }
    pub(super) fn envelope(&self, b: &Board<'_>, k: usize) -> Option<Vec<bool>> {
        self.partial_envelope(b, k).map(|e| e.may)
    }
    pub(super) fn store(&mut self, b: &Board<'_>, k: usize, list: List) {
        let list = Rc::new(list);
        for &i in &b.blocks[k] {
            self.lists[i] = Some(list.clone())
        }
        // All placements of this block contain these cells, so their
        // block candidates can reuse the same complete list.
        if let Some(first) = list.first() {
            for &i in &first.cells {
                if self.lists[i]
                    .as_ref()
                    .is_none_or(|old| old.len() >= list.len())
                    && list.iter().all(|c| c.cells.binary_search(&i).is_ok())
                {
                    self.lists[i] = Some(list.clone());
                }
            }
        }
    }
    pub(super) fn get(&self, b: &Board<'_>, k: usize) -> Option<List> {
        let list = b.blocks[k]
            .iter()
            .filter_map(|&i| self.lists[i].as_ref())
            .min_by_key(|v| v.len())?;
        Some(
            list.iter()
                .filter(|c| {
                    c.marks
                        .iter()
                        .all(|&(e, v)| b.walls[e].is_none_or(|w| w == v))
                        && b.blocks[k].iter().all(|i| c.cells.binary_search(i).is_ok())
                })
                .cloned()
                .collect(),
        )
    }
}
pub(super) fn prepare(p: &Puzzle, cells: Vec<usize>) -> Rc<Placement> {
    let mut marks = Vec::new();
    for &i in &cells {
        for &(j, e) in &p.adjacent[i] {
            let inside = cells.binary_search(&j).is_ok();
            if !inside || i < j {
                marks.push((e, !inside))
            }
        }
    }
    marks.sort_unstable();
    let mut mask = vec![0u64; p.len().div_ceil(64)];
    for &i in &cells {
        mask[i / 64] |= 1u64 << (i % 64);
    }
    let white: Vec<_> = cells.iter().copied().filter(|&i| !p.gray()[i]).collect();
    let shape = crate::polyomino::canonical(&crate::polyomino::coordinates(p.w(), &white));
    Rc::new(Placement {
        cells,
        shape,
        marks,
        mask,
    })
}
pub(super) fn deduction(
    b: &Board<'_>,
    k: usize,
    id: &'static str,
    marks: Marks,
    focus: Vec<usize>,
    list: &List,
    copied: bool,
) -> Deduction {
    let mut d = Deduction::new(id, marks, focus);
    d.candidates = Some(list.len().min(u32::MAX as usize) as u32);
    let shapes: BTreeSet<_> = list.iter().map(|c| &c.shape).collect();
    d.shape_count = shapes.len();
    if shapes.len() <= 4 {
        d.shapes = shapes
            .into_iter()
            .cloned()
            .map(crate::polyomino::shape_info)
            .collect();
    }
    d.shape_size = list.iter().map(|c| c.cells.len() / 2).max();
    d.shape_numbered = Some(b.numbers[k].is_some());
    d.shape_copied = Some(copied || b.numbers[k].is_some_and(|n| b.counts[k].contains(&n)));
    d
}
pub(super) fn common(b: &Board<'_>, candidates: &List) -> Marks {
    candidates[0]
        .marks
        .iter()
        .copied()
        .filter(|&(e, v)| {
            b.walls[e].is_none()
                && candidates[1..]
                    .iter()
                    .all(|c| c.marks.binary_search(&(e, v)).is_ok())
        })
        .collect()
}
// When the reserved numbered blocks almost fill a connected region,
// a large unnumbered block must occur in a numbered block's complete
// list. Only the small unnumbered remainder needs a fresh enumeration.
fn clue_union(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    cache: &Cache,
    budget: &mut Budget,
) -> Option<Vec<Vec<usize>>> {
    let allocation = b.allocation();
    let slack = allocation.slack(fixed[0]);
    if slack >= cap || slack > 5 || b.numbers[k].is_some() {
        return None;
    }
    let color = b.p.gray()[fixed[0]];
    let mut roots = BTreeSet::new();
    for (&size, cells) in &allocation.numbered[allocation.regions[fixed[0]]] {
        if size > cap || size < fixed.len().max(b.counts[k][!color as usize]) {
            continue;
        }
        for &i in cells {
            let other = b.ids[i];
            if b.compatible(k, i)
                && (b.p.gray()[i] != color || region.binary_search(&i).is_ok())
                && b.boundary(other).any(|(_, _, e)| b.walls[e].is_none())
            {
                roots.insert(other);
            }
        }
    }
    // An unavailable list leaves the union incomplete.
    if roots
        .iter()
        .any(|&other| b.blocks[other].iter().all(|&i| cache.lists[i].is_none()))
    {
        return None;
    }
    let mut result = BTreeSet::new();
    for other in roots {
        for candidate in cache.get(b, other)? {
            if !budget.spend(1 + candidate.cells.len() / 4) {
                return None;
            }
            if candidate.cells.len() / 2 <= cap
                && b.blocks[k]
                    .iter()
                    .all(|i| candidate.cells.binary_search(i).is_ok())
            {
                result.insert(candidate.cells.clone());
            }
        }
    }
    if slack >= fixed.len().max(b.counts[k][!color as usize]) {
        result.extend(placements(b, k, region, fixed, slack, budget)?);
    }
    Some(result.into_iter().collect())
}

pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut Cache,
    full: bool,
    tier: u8,
) -> Result<Option<Deduction>, Conflict> {
    if b.allocation().impossible {
        return Err(Conflict::Size);
    }
    let board_changed = cache.failed_walls != b.walls;
    if board_changed {
        cache.failed_walls = b.walls.to_vec();
    }
    let mut targets = Vec::new();
    let mut best_caps = vec![0; b.blocks.len()];
    let mut lists: Vec<(usize, List)> = Vec::new();
    let mut incomplete = Vec::new();
    let (tile_ids, tiles) =
        b.p.groups(|a, c, e| b.p.gray()[a] == b.p.gray()[c] && b.walls[e] != Some(true));
    // At least one half must accommodate each distinct local clue.
    // A half containing none of them can use only the remaining cells.
    let mut tile_caps = Vec::with_capacity(tiles.len());
    let mut tile_slack = Vec::with_capacity(tiles.len());
    for tile in &tiles {
        let numbered: BTreeSet<_> = tile.iter().filter_map(|&i| b.numbers[b.ids[i]]).collect();
        let reserved = numbered.iter().sum::<usize>();
        if reserved > tile.len() {
            return Err(Conflict::Size);
        }
        tile_slack.push(tile.len() - reserved);
        tile_caps.push((tile.len() - reserved).max(numbered.last().copied().unwrap_or(0)));
    }
    let mut opposite_caps = vec![0; tiles.len()];
    for (e, &(a, c)) in b.p.edges().iter().enumerate() {
        if b.p.gray()[a] != b.p.gray()[c] && b.walls[e] != Some(true) {
            opposite_caps[tile_ids[a]] = opposite_caps[tile_ids[a]].max(tile_caps[tile_ids[c]]);
            opposite_caps[tile_ids[c]] = opposite_caps[tile_ids[c]].max(tile_caps[tile_ids[a]]);
        }
    }
    for (k, best_cap) in best_caps.iter_mut().enumerate() {
        if !b.boundary(k).any(|(_, _, e)| b.walls[e].is_none()) {
            continue;
        }
        if let Some(list) = cache.get(b, k) {
            if list.is_empty() {
                return Err(Conflict::Shape);
            }
            if !budget.spend(list.iter().map(|c| c.marks.len()).sum()) {
                return Ok(None);
            }
            let marks = common(b, &list);
            let copied = b.blocks[k].iter().any(|&i| cache.copied[i]);
            cache.store(b, k, list.clone());
            let id = classify(b.p, &list, copied, b.numbers[k].is_some());
            if !marks.is_empty() && allowed(id, tier) {
                return Ok(Some(deduction(
                    b,
                    k,
                    id,
                    marks,
                    b.blocks[k].clone(),
                    &list,
                    copied,
                )));
            }
            if list.len() <= 256 || (tier >= 4 && b.numbers[k].is_some() && list.len() <= 2048) {
                lists.push((k, list))
            }
            continue;
        }
        let mut best = None;
        for color in [false, true] {
            let fixed = b.fixed_color(k, color);
            if fixed.is_empty() {
                continue;
            }
            if !budget.spend(b.p.len()) {
                return Ok(None);
            }
            let region = b.reach(k, color, &fixed[..1]);
            let tile = tile_ids[fixed[0]];
            let local_bound = if b.numbers[k].is_some() || tile_slack[tile] == tile_caps[tile] {
                tile_caps[tile]
            } else {
                region
                    .iter()
                    .filter_map(|&i| {
                        let n = b.numbers[b.ids[i]]?;
                        fixed
                            .iter()
                            .all(|&j| {
                                (i % b.p.w()).abs_diff(j % b.p.w())
                                    + (i / b.p.w()).abs_diff(j / b.p.w())
                                    < n
                            })
                            .then_some(n)
                    })
                    .max()
                    .unwrap_or(0)
                    .max(tile_slack[tile])
            };
            let allocation = b.allocation();
            let global_cap = allocation.numbered[allocation.regions[fixed[0]]]
                .keys()
                .copied()
                .max()
                .unwrap_or(0)
                .max(allocation.slack(fixed[0]));
            let cap = region
                .len()
                .min(global_cap)
                .min(b.numbers[k].unwrap_or(usize::MAX))
                .min(opposite_caps[tile_ids[fixed[0]]])
                .min(local_bound);
            if best
                .as_ref()
                .is_none_or(|(n, r, f): &(usize, Vec<usize>, Vec<usize>)| {
                    (cap.saturating_sub(fixed.len()), region.len(), cap)
                        < (n.saturating_sub(f.len()), r.len(), *n)
                })
            {
                best = Some((cap, region, fixed));
            }
        }
        if let Some((cap, region, fixed)) = best {
            *best_cap = cap;
            let root = b.blocks[k][0];
            if board_changed
                && cache.failed[root]
                && cache.failed_signature[root] != signature(b, k, cap, &region, &fixed)
            {
                cache.failed[root] = false;
                cache.retried[root] = false;
            }
            if !full
                || (cache.failed[b.blocks[k][0]]
                    && (tier < 5 || b.numbers[k].is_none() || cache.retried[b.blocks[k][0]]))
            {
                incomplete.push((k, region));
                continue;
            }
            if b.numbers[k].is_none()
                && cap != fixed.len()
                && ((tier <= 3 && cap > 8)
                    || (cache.trial_mode && b.blocks[k].len() == 1 && cap > 12))
            {
                incomplete.push((k, region));
                continue;
            }
            if tier == 2
                && cap > 3
                && cap != fixed.len()
                && b.numbers[k] != Some(region.len())
                && b.numbers[k].is_none_or(|n| n > 6)
            {
                incomplete.push((k, region));
                continue;
            }
            targets.push((cap.saturating_sub(fixed.len()), k, cap, region, fixed));
        }
    }
    targets.sort_by_key(|t| (tier >= 3 && b.numbers[t.1].is_none(), t.0, t.1));
    if tier >= 3 {
        let sources = targets
            .iter()
            .map(|(_, k, _, region, _)| (*k, region.clone()))
            .chain(incomplete.iter().cloned())
            .collect();
        if let Some(d) = shape_contact::find(b, budget, cache, sources, &mut lists, tier)? {
            return Ok(Some(d));
        }
        targets.retain(|(_, k, _, _, _)| cache.get(b, *k).is_none());
        incomplete.retain(|(k, _)| cache.get(b, *k).is_none());
    }
    if full && tier >= 4 {
        if let Some(d) = leftover_shape::find(b, budget, cache, &mut lists)? {
            return Ok(Some(d));
        }
    }
    let mut retries = 0;
    for (_, k, cap, region, fixed) in targets {
        if budget.exhausted() {
            break;
        }
        let retry = cache.failed[b.blocks[k][0]];
        if retry {
            if retries >= 3 {
                continue;
            }
            retries += 1;
            cache.retried[b.blocks[k][0]] = true;
        }
        let mut local = Budget {
            work: 0,
            limit: budget.limit.saturating_sub(budget.work).min(if retry {
                450_000
            } else if b.numbers[k].is_some() {
                120_000
            } else {
                40_000
            }),
        };
        if fixed.len() > cap {
            return Err(Conflict::Size);
        }
        let full_region = b.numbers[k] == Some(region.len());
        let copied = cap == fixed.len() || full_region;
        // A large incomplete shape often has just a few geometric fits.
        // Try their envelopes before spending the rest of the list budget.
        if tier >= 3
            && !copied
            && cap >= 9
            && (b.numbers[k].is_some() || b.blocks[k].len() > 1)
            && !cache.trial_mode
        {
            let root = b.blocks[k][0];
            cache.refresh_partial(root, signature(b, k, cap, &region, &fixed));
            if cache.footprint_done[root] == 0 {
                let mut bounds_budget = Budget {
                    work: 0,
                    limit: local.limit.min(20_000),
                };
                let result =
                    shape_partial::bounds(b, k, &region, &fixed, cap, 0, &mut bounds_budget);
                cache.footprint_done[root] = 1;
                cache.footprint_work[root] = bounds_budget.work;
                cache.partial_attempts += 1;
                cache.partial_cutoffs +=
                    u64::from(bounds_budget.exhausted() && matches!(result, Ok(None)));
                budget.work += bounds_budget.work;
                local.limit = local.limit.saturating_sub(bounds_budget.work);
                if !matches!(result, Ok(None)) {
                    return result;
                }
            }
        }
        // Repeated failures on unchanged-size, unnumbered singleton
        // regions are expensive. Alternate a cheap witness pass with
        // occasional fresh complete enumeration as constraints change.
        let root = b.blocks[k][0];
        let exits = b
            .boundary(k)
            .filter(|&(_, _, e)| b.walls[e].is_none())
            .count();
        if !cache.trial_mode
            && tier >= 4
            && cap >= 9
            && b.numbers[k].is_none()
            && b.blocks[k].len() == 1
            && cache.prior_failure[root].is_some_and(|(n, area, previous_exits, age)| {
                n == cap && area == region.len() && previous_exits == exits && age < 3
            })
        {
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(20_000),
            };
            let result = shape_partial::witnesses(b, k, &region, &fixed, cap, &[], &mut local);
            budget.work += local.work;
            cache.partial_attempts += 1;
            cache.partial_cutoffs +=
                u64::from(matches!(result, Ok(shape_partial::Witnesses::Unknown)));
            if let Some((_, _, _, age)) = cache.prior_failure[root].as_mut() {
                *age += 1;
            }
            if let shape_partial::Witnesses::Deduction(d) = result? {
                return Ok(Some(d));
            }
            cache.failed[root] = true;
            cache.failed_signature[root] = signature(b, k, cap, &region, &fixed);
            incomplete.push((k, region));
            continue;
        }
        cache.attempts += 1;
        let union = if !copied && tier >= 3 {
            clue_union(b, k, &region, &fixed, cap, cache, &mut local)
        } else {
            None
        };
        let list = if union.is_some() {
            union
        } else if full_region {
            shape_copy::copies(b, k, &region, &mut local)
        } else if copied {
            shape_copy::copies(b, k, &fixed, &mut local)
        } else if cap > 5 && !b.numbers[k].is_some_and(|n| region.len().saturating_sub(n) <= 3) {
            shape_overlap::placements(b, k, &region, &fixed, cap, &mut local)
        } else {
            placements(b, k, &region, &fixed, cap, &mut local)
        };
        budget.work += local.work;
        let Some(list) = list else {
            cache.cutoffs += 1;
            cache.prior_failure[root] = Some((cap, region.len(), exits, 0));
            if !cache.trial_mode {
                *cache
                    .cutoff_types
                    .entry([
                        cap,
                        region.len(),
                        usize::from(b.numbers[k].is_some()),
                        fixed.len(),
                    ])
                    .or_default() += 1;
            }
            cache.failed[b.blocks[k][0]] = true;
            cache.failed_signature[b.blocks[k][0]] = signature(b, k, cap, &region, &fixed);
            incomplete.push((k, region));
            continue;
        };
        cache.prior_failure[root] = None;
        if list.is_empty() {
            return Err(Conflict::Shape);
        }
        if !budget.spend(list.iter().map(Vec::len).sum::<usize>()) {
            return Ok(None);
        }
        let list: List = list.into_iter().map(|c| prepare(b.p, c)).collect();
        let marks = common(b, &list);
        cache.store(b, k, list.clone());
        for &i in &b.blocks[k] {
            cache.copied[i] = copied;
        }
        let id = classify(b.p, &list, copied, b.numbers[k].is_some());
        if !marks.is_empty() && allowed(id, tier) {
            return Ok(Some(deduction(
                b,
                k,
                id,
                marks,
                b.blocks[k].clone(),
                &list,
                copied,
            )));
        }
        if list.len() <= 256 || (tier >= 4 && b.numbers[k].is_some() && list.len() <= 2048) {
            let mut entry = (k, list);
            if full && tier >= 4 {
                if let Some(d) =
                    leftover_shape::find(b, budget, cache, std::slice::from_mut(&mut entry))?
                {
                    return Ok(Some(d));
                }
            }
            lists.push(entry)
        }
    }
    if full && tier >= 3 {
        // Numbered and already joined blocks are more informative than
        // loose singleton cells. At most one interval pass per stage.
        incomplete.sort_by_key(|(k, _)| {
            (
                b.numbers[*k].is_none(),
                std::cmp::Reverse(b.blocks[*k].len()),
                *k,
            )
        });
        for (k, region) in &incomplete {
            let root = b.blocks[*k][0];
            let cap = best_caps[*k];
            let fixed = b.fixed_color(*k, b.p.gray()[region[0]]);
            if cap < 4 {
                continue;
            }
            let mode = if tier >= 5 {
                3
            } else if tier >= 4 {
                2
            } else {
                1
            };
            cache.refresh_partial(root, signature(b, *k, cap, region, &fixed));
            if cache.footprint_done[root] >= mode
                || (b.numbers[*k].is_none()
                    && b.blocks[*k].len() < 2
                    && (tier < 5 || !cache.failed[root] || cache.trial_mode))
            {
                continue;
            }
            let limit: u64 = if b.numbers[*k].is_some() {
                120_000
            } else {
                40_000
            };
            let share = match mode {
                1 => limit / 3,
                2 => limit * 2 / 3,
                _ => limit,
            };
            let mut local = Budget {
                work: 0,
                limit: budget
                    .limit
                    .saturating_sub(budget.work)
                    .min(share.saturating_sub(cache.footprint_work[root])),
            };
            if local.limit == 0 {
                continue;
            }
            cache.footprint_done[root] = mode;
            cache.partial_attempts += 1;
            let result = if mode == 3 && !cache.trial_mode && cache.failed[root] && cap >= 6 {
                shape_partial::witnesses(b, *k, region, &fixed, cap, &lists, &mut local).map(
                    |result| match result {
                        shape_partial::Witnesses::Deduction(d) => Some(d),
                        _ => None,
                    },
                )
            } else {
                shape_partial::bounds(
                    b,
                    *k,
                    region,
                    &fixed,
                    cap,
                    if mode >= 2 { 5 } else { 0 },
                    &mut local,
                )
            };
            budget.work += local.work;
            cache.footprint_work[root] += local.work;
            cache.partial_cutoffs += u64::from(local.exhausted() && matches!(result, Ok(None)));
            if !matches!(result, Ok(None)) {
                return result;
            }
        }
    }
    if full && tier >= 5 && !cache.trial_mode {
        let mut local = Budget {
            work: 0,
            limit: budget.limit.saturating_sub(budget.work).min(150_000),
        };
        let result = shape_correspondence::find(b, cache, &mut local);
        budget.work += local.work;
        if !matches!(result, Ok(None)) {
            return result;
        }
        let mut local = Budget {
            work: 0,
            limit: budget.limit.saturating_sub(budget.work).min(220_000),
        };
        let mut targets: Vec<_> = incomplete.iter().collect();
        targets.sort_by_key(|(k, region)| (b.numbers[*k].is_none(), region.len(), *k));
        for &(k, ref region) in targets.into_iter().take(20) {
            if local.exhausted() || best_caps[k] < 4 {
                continue;
            }
            let root = b.blocks[k][0];
            let fixed = b.fixed_color(k, b.p.gray()[region[0]]);
            let key = signature(b, k, best_caps[k], region, &fixed);
            if cache.envelope_signature[root] == Some(key) {
                continue;
            }
            cache.envelope_signature[root] = Some(key);
            let mut fit_budget = Budget {
                work: 0,
                limit: local
                    .limit
                    .saturating_sub(local.work)
                    .min(if b.numbers[k].is_some() {
                        30_000
                    } else {
                        12_000
                    }),
            };
            let result = shape_partial::envelope_relation(
                b,
                k,
                region,
                &fixed,
                best_caps[k],
                cache.correspondence(),
                &mut fit_budget,
            );
            local.work += fit_budget.work;
            cache.partial_attempts += 1;
            cache.partial_cutoffs +=
                u64::from(fit_budget.exhausted() && matches!(result, Ok(None)));
            if let Some((may, must)) = result? {
                let marks: Marks =
                    b.p.edges()
                        .iter()
                        .enumerate()
                        .filter_map(|(e, &(a, c))| {
                            if b.walls[e].is_some() {
                                None
                            } else if must[a] && must[c] {
                                Some((e, false))
                            } else if (must[a] && !may[c]) || (must[c] && !may[a]) {
                                Some((e, true))
                            } else {
                                None
                            }
                        })
                        .collect();
                let envelope = Rc::new(Envelope { may, must });
                for &i in &b.blocks[k] {
                    cache.envelopes[i] = Some(envelope.clone());
                }
                if !marks.is_empty() {
                    budget.work += local.work;
                    let mut d = Deduction::new("shape_allocation", marks, b.blocks[k].clone());
                    d.partial = true;
                    return Ok(Some(d));
                }
            }
        }
        budget.work += local.work;
        let mut local = Budget {
            work: 0,
            limit: budget.limit.saturating_sub(budget.work).min(150_000),
        };
        let result = partner_matching::with_partial(b, &mut local, cache, true);
        budget.work += local.work;
        if !matches!(result, Ok(None)) {
            return result;
        }
    }
    if tier >= 3 {
        if let Some(d) = shape_contact::find(b, budget, cache, incomplete, &mut lists, tier)? {
            return Ok(Some(d));
        }
    }
    if full && tier >= 4 {
        if let Some(d) = leftover_shape::find(b, budget, cache, &mut lists)? {
            return Ok(Some(d));
        }
    }
    if tier >= 5 {
        if full && !cache.trial_mode {
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(300_000),
            };
            let result = shape_allocation::find(b, cache, &mut local);
            budget.work += local.work;
            if !matches!(result, Ok(None)) {
                return result;
            }
        }
        lists.retain(|(_, list)| list.len() <= 256);
        if let Some(d) = shape_pair::find(b, budget, cache, &mut lists, false)? {
            return Ok(Some(d));
        }
        if full {
            if !cache.trial_mode {
                let mut local = Budget {
                    work: 0,
                    limit: budget.limit.saturating_sub(budget.work).min(300_000),
                };
                let result = shape_support::find(b, &mut local, cache, &lists);
                budget.work += local.work;
                if !matches!(result, Ok(None)) {
                    return result;
                }
            }
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(500_000),
            };
            let result = shape_chain::find(b, &mut local, cache, &lists);
            budget.work += local.work;
            if !matches!(result, Ok(None)) {
                return result;
            }
            // More expensive checks of a gap left by two placements follow
            // the ordinary compatibility and short chains.
            let mut local = Budget {
                work: 0,
                limit: budget.limit.saturating_sub(budget.work).min(150_000),
            };
            let result = shape_pair::find(b, &mut local, cache, &mut lists, true);
            budget.work += local.work;
            return result;
        }
        Ok(None)
    } else {
        Ok(None)
    }
}

// A cancelled enumeration proves nothing. Avoid restarting it after a
// change outside both reachable colors; retry if its geometry or clues change.
fn signature(b: &Board<'_>, k: usize, cap: usize, region: &[usize], fixed: &[usize]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    cap.hash(&mut hash);
    region.hash(&mut hash);
    fixed.hash(&mut hash);
    b.numbers[k].hash(&mut hash);
    let allocation = b.allocation();
    allocation.slack(fixed[0]).hash(&mut hash);
    allocation.numbered[allocation.regions[fixed[0]]].hash(&mut hash);

    let color = b.p.gray()[fixed[0]];
    let contacts: Vec<_> = region
        .iter()
        .flat_map(|&i| {
            b.p.adjacent[i].iter().filter_map(move |&(j, e)| {
                (b.p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                    .then_some(j)
            })
        })
        .collect();
    let opposite = b.reach(k, !color, &contacts);
    opposite.hash(&mut hash);
    for &i in region.iter().chain(&opposite) {
        b.numbers[b.ids[i]].hash(&mut hash);
        b.blocks[b.ids[i]].len().hash(&mut hash);
        for &(_, e) in &b.p.adjacent[i] {
            b.walls[e].hash(&mut hash);
        }
    }
    hash.finish()
}
fn allowed(id: &str, tier: u8) -> bool {
    INFO.iter().any(|info| info.id == id && info.tier <= tier)
}
fn classify(p: &Puzzle, list: &List, copied: bool, numbered: bool) -> &'static str {
    if list.len() <= 8 {
        if domino_pair::matches(list) {
            return "domino_pair";
        }
        if straight_three::matches(p, list) {
            return "straight_three";
        }
        if corner_three::matches(p, list) {
            return "corner_three";
        }
        if list.len() <= 4 && square_four::matches(p, list) {
            return "square_four";
        }
    }
    if copied && list.len() <= 4 {
        return "shape_copy";
    }
    if list.len() == 1 {
        return "shape_only";
    }
    if list.len() > 16 {
        return "shape_deep";
    }
    if list.len() <= 4 && list.iter().all(|c| c.cells.len() <= 6) {
        return "shape_small";
    }
    if list.iter().all(|c| c.shape == list[0].shape) && (numbered || list.len() <= 4) {
        return "shape_fit";
    }
    if !numbered && list.len() > 4 {
        return "shape_unclued";
    }
    if list.len() > 6 || list.iter().map(|c| &c.shape).collect::<BTreeSet<_>>().len() > 3 {
        return "shape_many";
    }
    "shape_common"
}
#[cfg(test)]
#[test]
fn numbered_tile_placement() {
    let p = super::fixtures::puzzle(3, 2, &[false, false, false, true, true, true], &[(0, 2)]);
    let b = Board::new(&p, &[None; 7]).unwrap();
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        true,
        5,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "domino_pair");
    assert!(d.marks.contains(&(0, false)));
    assert_eq!(d.shapes.len(), 1);
    assert_eq!(d.shapes[0].name, Some("domino"));
    assert_eq!(d.shape_count, 1);
    assert!(d.candidates.unwrap() > 0);
}

#[cfg(test)]
#[test]
fn classify_by_remaining_choices() {
    let p = super::fixtures::puzzle(
        6,
        2,
        &[
            false, false, false, false, false, false, true, true, true, true, true, true,
        ],
        &[],
    );
    let mut list = vec![prepare(&p, vec![2, 8])];
    assert_eq!(classify(&p, &list, false, false), "shape_only");
    for (a, c) in [(0, 2), (0, 3), (1, 2), (1, 3), (1, 4), (2, 3), (2, 4)] {
        let mut cells: Vec<_> = (a..=c).collect();
        cells.extend((a + 6)..=(c + 6));
        list.push(prepare(&p, cells));
    }
    assert_eq!(classify(&p, &list, false, true), "shape_many");
    assert_eq!(classify(&p, &list, false, false), "shape_unclued");
}

#[cfg(test)]
#[test]
fn one_fitting_shape_explains_shared_edges() {
    let p = super::fixtures::puzzle(
        5,
        2,
        &[
            false, false, false, false, false, true, true, true, true, true,
        ],
        &[(1, 4)],
    );
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        true,
        5,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "shape_fit");
    assert!(d.candidates.unwrap() > 1);
    assert_eq!(d.shape_count, 1);
    assert_eq!(d.shapes[0].name, Some("I4"));
    assert!(d.marks.contains(&(1, false)));
}

#[cfg(test)]
#[test]
fn detailed_shapes_are_bounded() {
    let gray: Vec<_> = (0..32).map(|i| i % 8 >= 4).collect();
    let p = super::fixtures::puzzle(8, 4, &gray, &[]);
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let mut list = Vec::new();
    for shape in &crate::polyomino::catalog()[4] {
        let mut cells: Vec<_> = shape
            .info
            .cells
            .iter()
            .map(|&(x, y)| y as usize * 8 + x as usize)
            .collect();
        cells.extend(
            shape
                .info
                .cells
                .iter()
                .map(|&(x, y)| y as usize * 8 + x as usize + 4),
        );
        cells.sort_unstable();
        list.push(prepare(&p, cells));
    }
    let d = deduction(&b, 0, "shape_many", vec![(0, true)], vec![0], &list, false);
    assert_eq!(d.candidates, Some(5));
    assert_eq!(d.shape_count, 5);
    assert!(d.shapes.is_empty());
}
