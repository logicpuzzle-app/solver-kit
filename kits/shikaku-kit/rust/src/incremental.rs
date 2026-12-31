// Shared incremental state for the displayed solve and trial propagation.
// The original full refresh serves as a test oracle and terminal-stop fallback.
use super::*;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Copy, Default)]
struct Cost {
    refresh: u64,
    count: usize,
    area: u64,
    min: usize,
    max: usize,
}
fn cost(p: &Puzzle, list: &[Rect]) -> Cost {
    let (area, min, max) = list
        .iter()
        .map(|r| r.area() as u64)
        .fold((0, u64::MAX, 0), |(sum, min, max), a| {
            (sum + a, min.min(a), max.max(a))
        });
    let coverage = if area > 3 * p.len() as u64 {
        (list.len() + p.len()) as u64
    } else {
        area
    };
    Cost {
        refresh: list.len() as u64 + coverage,
        count: list.len(),
        area,
        min: min as usize,
        max: max as usize,
    }
}

// Same order as refresh, but the difference grid only covers the bounding
// box of this clue's candidates.
pub(crate) struct Coverage {
    seen: Vec<bool>,
}
impl Coverage {
    pub(crate) fn new(p: &Puzzle) -> Self {
        Self {
            seen: vec![false; p.len()],
        }
    }
    pub(crate) fn union(&mut self, p: &Puzzle, list: &[Rect]) -> Vec<usize> {
        let area: u64 = list.iter().map(|r| r.area() as u64).sum();
        let mut cells = Vec::new();
        if area <= 3 * p.len() as u64 {
            for &r in list {
                for i in r.cells(p.w()) {
                    if !self.seen[i] {
                        self.seen[i] = true;
                        cells.push(i);
                    }
                }
            }
            for &i in &cells {
                self.seen[i] = false;
            }
        } else {
            let mut bounds = list[0];
            for &r in &list[1..] {
                extend(&mut bounds, r);
            }
            let stride = bounds.w + 1;
            let mut delta = vec![0i32; stride * (bounds.h + 1)];
            for &r in list {
                let a = (r.y - bounds.y) * stride + r.x - bounds.x;
                let b = a + r.h * stride;
                delta[a] += 1;
                delta[a + r.w] -= 1;
                delta[b] -= 1;
                delta[b + r.w] += 1;
            }
            for y in 0..bounds.h {
                for x in 0..bounds.w {
                    let j = y * stride + x;
                    if x > 0 {
                        delta[j] += delta[j - 1];
                    }
                    if y > 0 {
                        delta[j] += delta[j - stride];
                    }
                    if x > 0 && y > 0 {
                        delta[j] -= delta[j - stride - 1];
                    }
                    if delta[j] > 0 {
                        cells.push((bounds.y + y) * p.w() + bounds.x + x);
                    }
                }
            }
        }
        cells
    }
}

fn extend(b: &mut Rect, r: Rect) {
    let right = (b.x + b.w).max(r.x + r.w);
    let bottom = (b.y + b.h).max(r.y + r.h);
    b.x = b.x.min(r.x);
    b.y = b.y.min(r.y);
    b.w = right - b.x;
    b.h = bottom - b.y;
}

fn cell_rect(p: &Puzzle, i: usize) -> Rect {
    Rect {
        x: i % p.w(),
        y: i / p.w(),
        w: 1,
        h: 1,
    }
}

// A set of newly owned cells constrains a previously valid placement.
// The owning clue only needs their bounding rectangle. For another clue,
// a dense set of forbidden cells supports constant-time rectangle queries.
pub(crate) struct PlacementConstraint {
    own: Option<Rect>,
    forbidden: Forbidden,
}
enum Forbidden {
    Cells(Vec<usize>),
    Block(Rect),
    Grid { bounds: Rect, sums: Vec<usize> },
}
impl PlacementConstraint {
    pub(crate) fn new(p: &Puzzle, cells: &[(usize, bool)], candidates: usize) -> Self {
        let mut own = None;
        let mut bounds = None;
        let mut other = Vec::new();
        for &(i, is_own) in cells {
            let r = cell_rect(p, i);
            let target = if is_own { &mut own } else { &mut bounds };
            if let Some(b) = target {
                extend(b, r);
            } else {
                *target = Some(r);
            }
            if !is_own {
                other.push(i);
            }
        }
        let forbidden = match bounds {
            Some(bounds) if other.len() == bounds.area() => Forbidden::Block(bounds),
            Some(bounds) if other.len() > 16 && candidates > 16 => {
                let stride = bounds.w + 1;
                let mut sums = vec![0; stride * (bounds.h + 1)];
                for i in other {
                    let x = i % p.w() - bounds.x + 1;
                    let y = i / p.w() - bounds.y + 1;
                    sums[y * stride + x] = 1;
                }
                for y in 1..=bounds.h {
                    for x in 1..=bounds.w {
                        let i = y * stride + x;
                        sums[i] += sums[i - 1] + sums[i - stride] - sums[i - stride - 1];
                    }
                }
                Forbidden::Grid { bounds, sums }
            }
            _ => Forbidden::Cells(other),
        };
        Self { own, forbidden }
    }

    pub(crate) fn allows(&self, p: &Puzzle, r: Rect) -> bool {
        if self.own.is_some_and(|b| {
            r.x > b.x || r.y > b.y || r.x + r.w < b.x + b.w || r.y + r.h < b.y + b.h
        }) {
            return false;
        }
        match &self.forbidden {
            Forbidden::Cells(cells) => !cells.iter().any(|&i| r.contains(i, p.w())),
            Forbidden::Block(b) => !r.overlaps(*b),
            Forbidden::Grid { bounds, sums } => {
                if !r.overlaps(*bounds) {
                    return true;
                }
                let x = r.x.max(bounds.x) - bounds.x;
                let y = r.y.max(bounds.y) - bounds.y;
                let right = (r.x + r.w).min(bounds.x + bounds.w) - bounds.x;
                let bottom = (r.y + r.h).min(bounds.y + bounds.h) - bounds.y;
                let stride = bounds.w + 1;
                sums[bottom * stride + right] + sums[y * stride + x]
                    == sums[bottom * stride + x] + sums[y * stride + right]
            }
        }
    }
}

fn remove_sorted(ids: &mut Vec<usize>, id: usize) {
    ids.remove(ids.binary_search(&id).unwrap());
}
fn insert_sorted(ids: &mut Vec<usize>, id: usize) {
    ids.insert(ids.binary_search(&id).unwrap_err(), id);
}

// A prefix of the display-ordered completion checks has a virtual cost.
// Keep it even though the actual checks are only repeated for changed clues.
struct WorkTree(Vec<u64>);
impl WorkTree {
    fn add(&mut self, key: usize, old: u64, new: u64) {
        let mut i = key + 1;
        while i < self.0.len() {
            self.0[i] = self.0[i] - old + new;
            i += i.isolate_lowest_one();
        }
    }
    fn prefix(&self, end: usize) -> u64 {
        let mut i = end;
        let mut sum = 0;
        while i > 0 {
            sum += self.0[i];
            i &= i - 1;
        }
        sum
    }
}

// A fixed rectangle contributes a linear ramp to the area of edge
// regions. Prefix sums of the start/end events evaluate it at any cut.
struct Axis {
    starts: WorkTree,
    ends: WorkTree,
    start_weight: WorkTree,
    end_weight: WorkTree,
}
impl Axis {
    fn new(length: usize) -> Self {
        let tree = || WorkTree(vec![0; length + 2]);
        Self {
            starts: tree(),
            ends: tree(),
            start_weight: tree(),
            end_weight: tree(),
        }
    }
    fn update(&mut self, start: usize, size: usize, cross: usize, add: bool) {
        let end = start + size;
        let cross = cross as u64;
        let (old, new) = if add { (0, cross) } else { (cross, 0) };
        self.starts.add(start, old, new);
        self.ends.add(end, old, new);
        self.start_weight
            .add(start, old * start as u64, new * start as u64);
        self.end_weight.add(end, old * end as u64, new * end as u64);
    }
    fn area(&self, cut: usize) -> usize {
        let cut64 = cut as u64;
        let enter = cut64 * self.starts.prefix(cut) - self.start_weight.prefix(cut);
        let leave = cut64 * self.ends.prefix(cut) - self.end_weight.prefix(cut);
        (enter - leave) as usize
    }
}

type TargetKey = (usize, Reverse<usize>, bool, usize);

fn neighbors(p: &Puzzle, i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % p.w(), i / p.w());
    [
        (x > 0).then(|| i - 1),
        (x + 1 < p.w()).then(|| i + 1),
        (y > 0).then(|| i - p.w()),
        (y + 1 < p.h()).then(|| i + p.w()),
    ]
    .into_iter()
    .flatten()
}

pub(super) struct StrandScratch {
    pub(super) affected: Vec<u32>,
    pub(super) seen: Vec<u32>,
    stamp: u32,
}
impl StrandScratch {
    fn new(p: &Puzzle) -> Self {
        Self {
            affected: vec![0; p.numbers().len()],
            seen: vec![0; p.len()],
            stamp: 0,
        }
    }
    pub(super) fn next(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.affected.fill(0);
            self.seen.fill(0);
            self.stamp = 1;
        }
        self.stamp
    }
}

pub(super) struct Incremental {
    pub(super) reach: Reach,
    pub(super) strand: StrandScratch,
    coverage: Coverage,
    pub(super) remaining: usize,
    costs: Vec<Cost>,
    refresh_work: WorkTree,
    area_work: WorkTree,
    numbered: Vec<usize>,
    fixed_area_work: Vec<u64>,
    fixed_rects: Vec<Option<Rect>>,
    axes: [Axis; 2],
    total: Cost,
    uncovered: usize,
    initialized: bool,
    common: Vec<Rect>,
    claims: Vec<Vec<usize>>,
    // Actual basic() ownership of common cells uses the lowest clue id.
    common_owner: Vec<Option<usize>>,
    exclusive_owner: Vec<Option<usize>>,
    common_cells: Vec<BTreeSet<usize>>,
    exclusive_cells: Vec<BTreeSet<usize>>,
    moves: BTreeMap<usize, Deduction>,
    basic_ids: BTreeSet<usize>,
    unchecked: BTreeSet<usize>,
    target_keys: BTreeSet<TargetKey>,
    target_by_cell: Vec<Option<TargetKey>>,
    completes: BTreeSet<usize>,
    work: WorkTree,
    move_cost: Vec<u64>,
    owned: Vec<usize>,
    bounds: Vec<Rect>,
    geometry_dirty: BTreeSet<usize>,
    edge_dirty: BTreeSet<usize>,
}

impl Incremental {
    pub(super) fn new(p: &Puzzle) -> Self {
        let n = p.numbers().len();
        let bounds: Vec<_> = p.numbers().iter().map(|&(i, _)| cell_rect(p, i)).collect();
        let numbered: Vec<_> = p
            .numbers()
            .iter()
            .enumerate()
            .filter_map(|(id, &(_, clue))| matches!(clue, Clue::Number(_)).then_some(id))
            .collect();
        let mut fixed_area_work = vec![0];
        for (index, &id) in numbered.iter().enumerate() {
            let Clue::Number(v) = p.numbers()[id].1 else {
                unreachable!()
            };
            let cost = v as u64 * (numbered.len() - index - 1) as u64 + p.len() as u64;
            fixed_area_work.push(fixed_area_work.last().unwrap() + cost);
        }
        Self {
            reach: Reach {
                by_cell: vec![Vec::new(); p.len()],
                by_clue: vec![Vec::new(); n],
                pairs: BTreeMap::new(),
                active: BTreeSet::new(),
            },
            coverage: Coverage::new(p),
            strand: StrandScratch::new(p),
            remaining: p.len() - n,
            costs: vec![Cost::default(); n],
            refresh_work: WorkTree(vec![0; n + 1]),
            area_work: WorkTree(vec![0; n + 1]),
            numbered,
            fixed_area_work,
            fixed_rects: vec![None; n],
            axes: [Axis::new(p.w()), Axis::new(p.h())],
            total: Cost::default(),
            uncovered: p.len(),
            initialized: false,
            common: bounds.clone(),
            claims: vec![Vec::new(); p.len()],
            common_owner: vec![None; p.len()],
            exclusive_owner: vec![None; p.len()],
            common_cells: vec![BTreeSet::new(); n],
            exclusive_cells: vec![BTreeSet::new(); n],
            moves: BTreeMap::new(),
            basic_ids: BTreeSet::new(),
            unchecked: BTreeSet::new(),
            target_keys: BTreeSet::new(),
            target_by_cell: vec![None; p.len()],
            completes: BTreeSet::new(),
            work: WorkTree(vec![0; 2 * n + 1]),
            move_cost: vec![0; 2 * n],
            owned: vec![1; n],
            bounds,
            geometry_dirty: BTreeSet::new(),
            edge_dirty: BTreeSet::new(),
        }
    }

    fn update_cost(&mut self, p: &Puzzle, id: usize, list: &[Rect], geometry: bool) {
        let old = self.costs[id];
        let new = cost(p, list);
        self.total.refresh = self.total.refresh - old.refresh + new.refresh;
        self.total.count = self.total.count - old.count + new.count;
        self.refresh_work.add(id, old.refresh, new.refresh);
        if geometry {
            self.area_work.add(id, old.area, new.area);
            let old_rect = self.fixed_rects[id];
            let new_rect = (list.len() == 1).then(|| list[0]);
            if old_rect != new_rect {
                for (rect, add) in [(old_rect, false), (new_rect, true)] {
                    if let Some(r) = rect {
                        self.axes[0].update(r.x, r.w, r.h, add);
                        self.axes[1].update(r.y, r.h, r.w, add);
                    }
                }
                self.fixed_rects[id] = new_rect;
            }
        }
        self.total.min = self.total.min - old.min + new.min;
        self.total.max = self.total.max - old.max + new.max;
        self.costs[id] = new;
    }

    fn update_cells(
        &mut self,
        d: &Domains,
        cells: BTreeSet<usize>,
        mut ids: BTreeSet<usize>,
        p: &Puzzle,
        display: bool,
    ) {
        for i in cells {
            if display {
                if let Some(key) = self.target_by_cell[i].take() {
                    self.target_keys.remove(&key);
                }
                let owners = &self.reach.by_cell[i];
                if d.owner[i].is_none() && owners.len() > 1 {
                    let adjacent = neighbors(p, i).filter(|&j| d.owner[j].is_some()).count();
                    let key = (
                        owners.len(),
                        Reverse(adjacent),
                        !owners.iter().any(|&id| d.rects[id].len() == 2),
                        i,
                    );
                    self.target_keys.insert(key);
                    self.target_by_cell[i] = Some(key);
                }
            }
            if let Some(id) = self.common_owner[i].take() {
                self.common_cells[id].remove(&i);
                ids.insert(id);
            }
            if let Some(id) = self.exclusive_owner[i].take() {
                self.exclusive_cells[id].remove(&i);
                ids.insert(id);
            }
            if d.owner[i].is_some() {
                continue;
            }
            if let Some(&id) = self.claims[i].first() {
                self.common_owner[i] = Some(id);
                self.common_cells[id].insert(i);
                ids.insert(id);
            } else if let [id] = self.reach.by_cell[i][..] {
                self.exclusive_owner[i] = Some(id);
                self.exclusive_cells[id].insert(i);
                ids.insert(id);
            }
        }
        for id in ids {
            if self.common_cells[id].is_empty() && self.exclusive_cells[id].is_empty() {
                self.basic_ids.remove(&id);
            } else {
                self.basic_ids.insert(id);
            }
            if display {
                self.update_move(p, d, id);
            }
        }
    }

    fn update_move(&mut self, p: &Puzzle, d: &Domains, id: usize) {
        let n = d.rects.len();
        for key in [id, n + id] {
            self.moves.remove(&key);
            self.completes.remove(&key);
            self.unchecked.remove(&key);
            self.work.add(key, self.move_cost[key], 0);
            self.move_cost[key] = 0;
        }
        let common = &self.common_cells[id];
        let exclusive = &self.exclusive_cells[id];
        let list = &d.rects[id];
        let mut add = |key, reason, cells: &BTreeSet<usize>| {
            if cells.is_empty() {
                return;
            }
            let mut focus = vec![p.numbers()[id].0];
            if reason == ONLY_OWNER {
                focus.extend(cells);
            }
            let change = Deduction {
                reason,
                cells: cells.iter().map(|&i| (i, id)).collect(),
                focus,
                assumed: vec![],
                rounds: None,
                excluded: vec![],
            };
            if list.len() == 1 {
                self.completes.insert(key);
            } else if reason == ONLY_OWNER {
                self.unchecked.insert(key);
            }
            self.moves.insert(key, change);
        };
        if !common.is_empty() && (exclusive.is_empty() || list.len() == 1) {
            add(id, if list.len() == 1 { ONLY_RECT } else { COMMON }, common);
            add(n + id, ONLY_OWNER, exclusive);
        } else if !exclusive.is_empty() {
            add(
                if common.is_empty() { n + id } else { id },
                ONLY_OWNER,
                exclusive,
            );
        }
    }

    pub(super) fn changes(
        &mut self,
        p: &Puzzle,
        d: &Domains,
        all: bool,
        budget: &mut Budget,
    ) -> Outcome<Vec<Deduction>> {
        if all {
            return Ok(self.moves.values().cloned().collect());
        }
        let Some((&first, _)) = self.moves.first_key_value() else {
            return Ok(vec![]);
        };
        let mut charged_until = 0;
        loop {
            let complete = self.completes.first().copied();
            let next = self
                .unchecked
                .first()
                .copied()
                .filter(|&key| complete.is_none_or(|c| key < c));
            let Some(key) = next else {
                let end = complete.map_or(self.move_cost.len(), |key| key + 1);
                budget.charge_work(self.work.prefix(end) - self.work.prefix(charged_until))?;
                return Ok(vec![self.moves[&complete.unwrap_or(first)].clone()]);
            };
            budget.charge_work(self.work.prefix(key) - self.work.prefix(charged_until))?;
            let change = &self.moves[&key];
            let list = &d.rects[change.cells[0].1];
            let mut charge = 0;
            let mut count = 0;
            for r in list {
                budget.charge(change.cells.len())?;
                charge += change.cells.len() as u64;
                if change.cells.iter().all(|&(i, _)| r.contains(i, p.w())) {
                    count += 1;
                    if count == 2 {
                        break;
                    }
                }
            }
            if count == 1 {
                self.completes.insert(key);
            }
            self.work.add(key, 0, charge);
            self.move_cost[key] = charge;
            self.unchecked.remove(&key);
            charged_until = key + 1;
        }
    }

    pub(super) fn refresh(&mut self, p: &Puzzle, d: &mut Domains, b: &mut Budget) -> Outcome<()> {
        if !self.initialized {
            #[cfg(test)]
            let (mut reference, mut reference_budget) = (
                d.clone(),
                Budget {
                    used: b.used,
                    limit: b.limit,
                },
            );
            b.charge(p.len())?;
            let ids: BTreeSet<_> = (0..d.rects.len()).collect();
            for (id, list) in d.rects.iter().enumerate() {
                b.charge(list.len())?;
                if list.is_empty() {
                    return Err(Stop::Placement);
                }
                let stats = cost(p, list);
                b.charge_work(stats.refresh - list.len() as u64)?;
                self.update_cost(p, id, list, true);
                if list.len() > 1 {
                    self.reach.active.insert(id);
                }
                let reached = self.coverage.union(p, list);
                for &i in &reached {
                    self.uncovered -= usize::from(self.reach.by_cell[i].is_empty());
                    self.reach.by_cell[i].push(id);
                }
                self.reach.by_clue[id] = reached;
                self.common[id] = common_rect(list);
                for i in self.common[id].cells(p.w()) {
                    self.claims[i].push(id);
                }
            }
            self.consistent(p)?;
            for i in 0..p.len() {
                self.add_pair(i);
            }
            self.update_cells(d, (0..p.len()).collect(), ids, p, true);
            self.geometry_dirty.extend(0..d.rects.len());
            self.initialized = true;
            #[cfg(test)]
            {
                assert_eq!(
                    self.reach,
                    super::refresh(p, &mut reference, &mut reference_budget).unwrap()
                );
                assert_eq!(d.rects, reference.rects);
                assert_eq!(b.used, reference_budget.used);
            }
            return Ok(());
        }

        #[cfg(test)]
        let (mut reference, mut reference_budget) = (
            d.clone(),
            Budget {
                used: b.used,
                limit: b.limit,
            },
        );
        let before = b.used;
        let updates = match self.prepare(p, d, b) {
            Ok(updates) => updates,
            Err(_) => {
                // Preserve partially filtered lists for the final displayed
                // geometry when the displayed solve is interrupted.
                b.used = before;
                return super::refresh(p, d, b).map(|_| ());
            }
        };
        let cells = d.assigned.iter().map(|&(i, _)| i).collect();
        self.replace_lists(p, d, updates, cells, true);
        d.dirty.clear();
        d.assigned.clear();
        let result = self.consistent(p);
        #[cfg(test)]
        {
            let expected = super::refresh(p, &mut reference, &mut reference_budget);
            assert_eq!(d.rects, reference.rects);
            assert_eq!(b.used, reference_budget.used);
            assert_eq!(result, expected.as_ref().map(|_| ()).map_err(|e| *e));
            if let Ok(reach) = expected {
                assert_eq!(self.reach, reach);
                let expected = display_basic(p, d, &reach);
                let actual: Vec<_> = self.moves.values().cloned().collect();
                assert_eq!(actual, expected);
            }
        }
        result
    }

    pub(super) fn prepare(
        &self,
        p: &Puzzle,
        d: &Domains,
        b: &mut Budget,
    ) -> Outcome<Vec<(usize, Vec<Rect>)>> {
        let mut constraints = BTreeMap::<usize, Vec<(usize, bool)>>::new();
        for &(i, id) in &d.assigned {
            constraints.entry(id).or_default().push((i, true));
            for &other in &self.reach.by_cell[i] {
                if other != id {
                    constraints.entry(other).or_default().push((i, false));
                }
            }
        }
        for &id in &d.dirty {
            constraints.entry(id).or_default();
        }
        let mut virtual_work = self.total.refresh + p.len() as u64;
        let mut adjustment = 0i64;
        let mut updates = Vec::new();
        for (id, constraints) in constraints {
            let list = &d.rects[id];
            let constraint = PlacementConstraint::new(p, &constraints, list.len());
            let kept: Vec<_> = list
                .iter()
                .copied()
                .filter(|&r| constraint.allows(p, r))
                .collect();
            if kept.is_empty() {
                let prefix = p.len() as u64 + self.refresh_work.prefix(id) + list.len() as u64;
                b.charge_work(prefix.checked_add_signed(adjustment).unwrap())?;
                return Err(Stop::Placement);
            }
            let new = cost(p, &kept);
            let old = self.costs[id].refresh;
            let new_work = list.len() as u64 + new.refresh - kept.len() as u64;
            virtual_work = virtual_work - old + new_work;
            adjustment += new_work as i64 - old as i64;
            if d.dirty.contains(&id) || kept != *list {
                updates.push((id, kept));
            }
        }
        b.charge_work(virtual_work)?;
        Ok(updates)
    }

    fn remove_pair(&mut self, i: usize) {
        if let [a, c] = self.reach.by_cell[i][..] {
            let key = (a, c);
            let cells = self.reach.pairs.get_mut(&key).unwrap();
            cells.remove(&i);
            if cells.is_empty() {
                self.reach.pairs.remove(&key);
            }
        }
    }

    fn add_pair(&mut self, i: usize) {
        if let [a, c] = self.reach.by_cell[i][..] {
            self.reach.pairs.entry((a, c)).or_default().insert(i);
        }
    }

    pub(super) fn replace_lists(
        &mut self,
        p: &Puzzle,
        d: &mut Domains,
        updates: Vec<(usize, Vec<Rect>)>,
        mut cells: BTreeSet<usize>,
        geometry: bool,
    ) -> Vec<(usize, Vec<Rect>)> {
        if geometry {
            let adjacent: Vec<_> = cells.iter().flat_map(|&i| neighbors(p, i)).collect();
            cells.extend(adjacent);
        }
        let mut ids = BTreeSet::new();
        let mut previous = Vec::with_capacity(updates.len());
        for (id, kept) in updates {
            let next_reach = self.coverage.union(p, &kept);
            let old_reach = std::mem::take(&mut self.reach.by_clue[id]);
            if geometry && (self.costs[id].count == 2) != (kept.len() == 2) {
                cells.extend(&old_reach);
                cells.extend(&next_reach);
            }
            for &i in &next_reach {
                self.coverage.seen[i] = true;
            }
            for i in old_reach {
                if self.coverage.seen[i] {
                    continue;
                }
                if geometry {
                    self.remove_pair(i);
                }
                let owners = &mut self.reach.by_cell[i];
                remove_sorted(owners, id);
                self.uncovered += usize::from(owners.is_empty());
                if geometry {
                    self.add_pair(i);
                }
                cells.insert(i);
            }
            for &i in &next_reach {
                self.coverage.seen[i] = false;
                if self.reach.by_cell[i].binary_search(&id).is_ok() {
                    continue;
                }
                if geometry {
                    self.remove_pair(i);
                }
                let owners = &mut self.reach.by_cell[i];
                self.uncovered -= usize::from(owners.is_empty());
                insert_sorted(owners, id);
                if geometry {
                    self.add_pair(i);
                }
                cells.insert(i);
            }
            self.reach.by_clue[id] = next_reach;
            let common = common_rect(&kept);
            if common != self.common[id] {
                for i in self.common[id].cells(p.w()) {
                    if !common.contains(i, p.w()) {
                        remove_sorted(&mut self.claims[i], id);
                        cells.insert(i);
                    }
                }
                for i in common.cells(p.w()) {
                    if !self.common[id].contains(i, p.w()) {
                        insert_sorted(&mut self.claims[i], id);
                        cells.insert(i);
                    }
                }
                self.common[id] = common;
            }
            self.update_cost(p, id, &kept, geometry);
            if kept.len() > 1 {
                self.reach.active.insert(id);
            } else {
                self.reach.active.remove(&id);
            }
            previous.push((id, std::mem::replace(&mut d.rects[id], kept)));
            ids.insert(id);
            if geometry {
                self.geometry_dirty.insert(id);
            }
        }
        self.update_cells(d, cells, ids, p, geometry);
        previous
    }

    pub(super) fn consistent(&self, p: &Puzzle) -> Outcome<()> {
        if self.uncovered != 0 {
            Err(Stop::Uncovered)
        } else if self.total.min > p.len() || self.total.max < p.len() {
            Err(Stop::Area)
        } else {
            Ok(())
        }
    }

    pub(super) fn numbered(&self) -> &[usize] {
        &self.numbered
    }

    pub(super) fn fixed_area_work(&self, start: usize, end: usize) -> u64 {
        self.fixed_area_work[end] - self.fixed_area_work[start]
            + self.area_work.prefix(self.costs.len()) * (end - start) as u64
    }

    pub(super) fn area_work(&self, start: usize, end: usize, a: usize, c: usize) -> u64 {
        let mut work = self.area_work.prefix(end) - self.area_work.prefix(start);
        for id in std::iter::once(a).chain((a != c).then_some(c)) {
            if (start..end).contains(&id) {
                work -= self.costs[id].area;
            }
        }
        work
    }

    pub(super) fn fixed_cut_area(&self, horizontal: bool, cut: usize) -> usize {
        self.axes[usize::from(horizontal)].area(cut)
    }

    pub(super) fn area_bounds(&self, id: usize) -> (usize, usize) {
        (self.costs[id].min, self.costs[id].max)
    }

    pub(super) fn targets(&self) -> Vec<usize> {
        self.target_keys.iter().map(|key| key.3).collect()
    }

    pub(super) fn candidate_count(&self) -> usize {
        self.total.count
    }

    // The trial propagation uses simultaneous common moves first, then
    // exclusive moves, before the displayed solver's reordering.
    pub(super) fn basic_cells(&self) -> Vec<(usize, usize)> {
        let mut cells = Vec::new();
        for &id in &self.basic_ids {
            cells.extend(self.common_cells[id].iter().map(|&i| (i, id)));
        }
        for &id in &self.basic_ids {
            cells.extend(self.exclusive_cells[id].iter().map(|&i| (i, id)));
        }
        cells
    }

    pub(super) fn mark_geometry(&mut self, ids: impl Iterator<Item = usize>) {
        self.geometry_dirty.extend(ids);
    }

    pub(super) fn assign_geometry(&mut self, p: &Puzzle, cells: &[(usize, usize)]) {
        self.remaining -= cells.len();
        for &(i, id) in cells {
            self.owned[id] += 1;
            extend(&mut self.bounds[id], cell_rect(p, i));
            self.geometry_dirty.insert(id);
            self.mark_edges(p, i);
        }
    }

    fn mark_edges(&mut self, p: &Puzzle, i: usize) {
        let (x, y) = (i % p.w(), i / p.w());
        let horizontal = y * (p.w() - 1) + x;
        let vertical = (p.w() - 1) * p.h() + i;
        if x > 0 {
            self.edge_dirty.insert(horizontal - 1);
        }
        if x + 1 < p.w() {
            self.edge_dirty.insert(horizontal);
        }
        if y > 0 {
            self.edge_dirty.insert(vertical - p.w());
        }
        if y + 1 < p.h() {
            self.edge_dirty.insert(vertical);
        }
    }

    pub(super) fn geometry(
        &mut self,
        p: &Puzzle,
        d: &Domains,
        out: &mut Solved,
    ) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        #[cfg(test)]
        let mut reference = out.clone();
        let mut fixed = Vec::new();
        let mut wall = Vec::new();
        let mut open = Vec::new();
        for id in std::mem::take(&mut self.geometry_dirty) {
            let n = self.owned[id];
            let bounds = self.bounds[id];
            let list = &d.rects[id];
            let fixed_number = matches!(p.numbers()[id].1, Clue::Number(v) if v as usize == n);
            let fixed_unknown = list.len() == 1 && list[0].area() == n;
            let new = ((fixed_number || fixed_unknown) && bounds.area() == n).then_some(bounds);
            if new != out.rects[id] {
                if let Some(old) = out.rects[id] {
                    for i in old.cells(p.w()) {
                        self.mark_edges(p, i);
                    }
                } else if new.is_some() {
                    fixed.push(id);
                }
                if let Some(r) = new {
                    for i in r.cells(p.w()) {
                        self.mark_edges(p, i);
                    }
                }
                out.rects[id] = new;
            }
        }
        let horizontal = (p.w() - 1) * p.h();
        for edge in std::mem::take(&mut self.edge_dirty) {
            let (a, b) = if edge < horizontal {
                let a = edge / (p.w() - 1) * p.w() + edge % (p.w() - 1);
                (a, a + 1)
            } else {
                (edge - horizontal, edge - horizontal + p.w())
            };
            let new = match (d.owner[a], d.owner[b]) {
                (Some(x), Some(y)) => Some(x != y),
                (Some(x), None) | (None, Some(x)) if out.rects[x].is_some() => Some(true),
                _ => None,
            };
            if out.walls[edge].is_none() {
                match new {
                    Some(true) => wall.push(edge),
                    Some(false) => open.push(edge),
                    None => {}
                }
            }
            out.walls[edge] = new;
        }
        let result = (fixed, wall, open);
        #[cfg(test)]
        {
            assert_eq!(result, geometry_changes(p, d, &mut reference));
            assert_eq!(out.rects, reference.rects);
            assert_eq!(out.walls, reference.walls);
        }
        result
    }
}
