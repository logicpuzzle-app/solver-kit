use crate::{
    check_solution,
    geometry::{rules, Rule, ALL},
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub technique: &'static str,
    pub tier: u8,
    pub white: Vec<usize>,
    pub triangles: Vec<(usize, u8)>,
    pub shaded: Vec<usize>,
    pub narrowed: Vec<(usize, u8)>,
    pub focus: Vec<usize>,
    pub assumed: Vec<(usize, u8)>,
    pub rounds: usize,
    pub chain: Vec<(usize, u8)>,
    pub work: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Solved {
    pub state: State,
    pub steps: Vec<Step>,
    pub technique_updates: Vec<usize>,
    pub initial_cells: Vec<u8>,
    pub initial_tier1: usize,
    pub cells: Vec<u8>,
    pub tier: u8,
    pub work: u64,
}
#[derive(Clone, Debug)]
pub struct Limits {
    pub max_tier: u8,
    pub trial_work: u64,
    pub total_work: u64,
    pub large_total_work: Option<u64>,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tier: 7,
            trial_work: 2_000_000,
            total_work: 20_000_000,
            large_total_work: Some(2_000_000),
        }
    }
}
impl Limits {
    /// No allowance at all, for a board the default one leaves unfinished:
    /// the solver stops only when no technique applies.
    pub fn unlimited() -> Self {
        Self {
            max_tier: 7,
            trial_work: u64::MAX,
            total_work: u64::MAX,
            large_total_work: None,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TechniqueInfo {
    pub id: &'static str,
    pub tier: u8,
    pub name_ja: &'static str,
    pub name_en: &'static str,
    pub text_ja: &'static str,
    pub text_en: &'static str,
}
macro_rules! technique {
    ($id:literal,$tier:literal,$ja:literal,$en:literal,$desc:literal,$eng:literal) => {
        TechniqueInfo {
            id: $id,
            tier: $tier,
            name_ja: $ja,
            name_en: $en,
            text_ja: $desc,
            text_en: $eng,
        }
    };
}
#[path = "techniques/mod.rs"]
mod techniques_impl;
use techniques_impl::{
    clue_pairs, clue_technique, display_geometry_technique, geometry_technique, pair_support,
    CORNER_READ, NESTED_TRIAL, SHORT_READ, TECHNIQUES, TRIAL, ZERO,
};
pub fn techniques() -> &'static [TechniqueInfo] {
    &TECHNIQUES
}
fn initial(p: &Puzzle) -> Vec<u8> {
    p.clues()
        .iter()
        .map(|&c| if c == Clue::None { ALL } else { 1 })
        .collect()
}
fn reduce(r: &Rule, a: &mut [u8], work: &mut u64) -> Result<bool, usize> {
    *work += 1;
    let support = r.table.support(&r.cells, a).ok_or(r.kind)?;
    let mut changed = false;
    for (&i, &s) in r.cells.iter().zip(&support) {
        changed |= a[i] != s;
        a[i] = s;
    }
    Ok(changed)
}
fn incident_rules(rs: &[Rule], count: usize) -> Vec<Vec<usize>> {
    let mut at = vec![vec![]; count];
    for (k, r) in rs.iter().enumerate() {
        for &i in &r.cells {
            at[i].push(k)
        }
    }
    at
}
fn conflict_kind(previous: &[(usize, u8, usize)], i: usize, m: u8, kind: usize) -> usize {
    let same = previous.iter().filter(|&&(j, _, _)| j == i);
    if kind <= 1 || same.clone().any(|&(_, _, k)| k <= 1) {
        1
    } else if same.clone().any(|&(_, mask, _)| mask & m == 0) {
        3
    } else {
        12
    }
}
#[derive(Default)]
struct ReadHistory {
    rounds: usize,
    chain: Vec<(usize, u8)>,
    focus: Vec<usize>,
}
struct Propagation<'a> {
    rs: &'a [Rule],
    at: &'a [Vec<usize>],
    limit: u64,
}
impl Propagation<'_> {
    fn run(
        &self,
        a: &mut [u8],
        work: &mut u64,
        rounds: usize,
        changed: &[usize],
    ) -> Result<(), usize> {
        self.run_tracked(a, work, rounds, changed, None)
    }
    fn run_tracked(
        &self,
        a: &mut [u8],
        work: &mut u64,
        rounds: usize,
        changed: &[usize],
        mut history: Option<&mut ReadHistory>,
    ) -> Result<(), usize> {
        let mut pending: Vec<_> = changed
            .iter()
            .flat_map(|&i| self.at[i].iter().copied())
            .collect();
        for _ in 0..rounds {
            pending.sort_unstable();
            pending.dedup();
            if pending.is_empty() {
                break;
            }
            if let Some(h) = history.as_deref_mut() {
                h.rounds += 1;
            }
            let mut deductions = Vec::new();
            for &k in &pending {
                if *work >= self.limit {
                    return Ok(());
                }
                *work += 1;
                let r = &self.rs[k];
                let support = r.table.support(&r.cells, a);
                if let Some(h) = history.as_deref_mut() {
                    if support.is_none()
                        || support.is_some_and(|m| r.cells.iter().zip(m).any(|(&i, v)| a[i] != v))
                    {
                        h.focus.extend(&r.focus);
                    }
                }
                let support = support.ok_or(r.kind)?;
                deductions.extend(
                    r.cells
                        .iter()
                        .zip(support)
                        .filter_map(|(&i, m)| (a[i] != m).then_some((i, m, r.kind))),
                );
            }
            pending.clear();
            for (index, &(i, m, kind)) in deductions.iter().enumerate() {
                let next = a[i] & m;
                if next == 0 {
                    return Err(conflict_kind(&deductions[..index], i, m, kind));
                }
                if next != a[i] {
                    if let Some(h) = history.as_deref_mut() {
                        if next.count_ones() == 1 {
                            h.chain.push((i, next.trailing_zeros() as u8));
                        } else if a[i] & 1 != 0 && next & 1 == 0 {
                            h.chain.push((i, 5));
                        }
                    }
                    a[i] = next;
                    pending.extend(&self.at[i]);
                }
            }
        }
        if a.iter().all(|&m| m == 1) {
            return Err(3);
        }
        Ok(())
    }
}
fn candidates(p: &Puzzle, a: &[u8], near: Option<usize>) -> Vec<usize> {
    let mut ids: Vec<_> = (0..a.len())
        .filter(|&i| {
            a[i].count_ones() > 1
                && near.is_none_or(|j| {
                    i.abs_diff(j) < p.w() * 7
                        && (i % p.w()).abs_diff(j % p.w()) + (i / p.w()).abs_diff(j / p.w()) <= 6
                })
        })
        .collect();
    ids.sort_by_key(|&i| {
        (
            a[i].count_ones(),
            std::cmp::Reverse(
                p.neighbors(i)
                    .iter()
                    .flatten()
                    .filter(|&&j| a[j].count_ones() == 1)
                    .count(),
            ),
            i,
        )
    });
    ids
}
struct Trial<'a> {
    p: &'a Puzzle,
    propagation: Propagation<'a>,
    work: &'a mut u64,
}
impl Trial<'_> {
    fn try_states(
        &mut self,
        a: &[u8],
        tier: u8,
        near: Option<usize>,
    ) -> Option<(Vec<u8>, TechniqueInfo, usize, u8)> {
        if *self.work >= self.propagation.limit {
            return None;
        }
        *self.work = (*self.work)
            .saturating_add(a.len().div_ceil(8) as u64)
            .min(self.propagation.limit);
        for i in candidates(self.p, a, near) {
            let mut merged = vec![0; a.len()];
            let mut rejected = None;
            for v in 0..5 {
                if a[i] & (1 << v) == 0 {
                    continue;
                }
                if *self.work >= self.propagation.limit {
                    return None;
                }
                *self.work = (*self.work)
                    .saturating_add(a.len().div_ceil(8) as u64)
                    .min(self.propagation.limit);
                let mut b = a.to_vec();
                b[i] = 1 << v;
                let rounds = match tier {
                    4 => 1,
                    5 => 3,
                    _ => usize::MAX,
                };
                let result = self.propagation.run(&mut b, self.work, rounds, &[i]);
                if let Err(kind) = result {
                    rejected = Some((kind, v));
                    if tier <= 5 {
                        let mut next = a.to_vec();
                        next[i] &= !(1 << v);
                        return Some((
                            next,
                            if tier == 5 { SHORT_READ } else { CORNER_READ },
                            i,
                            v,
                        ));
                    }
                    continue;
                }
                if tier == 7 {
                    let outer_limit = self.propagation.limit;
                    // Preserve enough work to examine the other orientations.
                    let remaining = (a[i] >> v).count_ones() as u64;
                    self.propagation.limit = (*self.work).saturating_add(
                        (outer_limit.saturating_sub(*self.work) / remaining).min(50_000),
                    );
                    while let Some((next, _, _, _)) = self.try_states(&b, 6, Some(i)) {
                        if next.contains(&0) {
                            b = next;
                            break;
                        }
                        let changed: Vec<_> = b
                            .iter()
                            .zip(&next)
                            .enumerate()
                            .filter_map(|(i, (a, b))| (a != b).then_some(i))
                            .collect();
                        b = next;
                        if self
                            .propagation
                            .run(&mut b, self.work, usize::MAX, &changed)
                            .is_err()
                        {
                            b[i] = 0;
                            break;
                        }
                    }
                    self.propagation.limit = outer_limit;
                    if b.contains(&0) {
                        rejected = Some((3, v));
                        continue;
                    }
                }
                for (m, v) in merged.iter_mut().zip(b) {
                    *m |= v;
                }
            }
            if tier >= 6 && merged != a && *self.work < self.propagation.limit {
                return Some((
                    merged,
                    if tier == 6 { TRIAL } else { NESTED_TRIAL },
                    i,
                    rejected.map_or(a[i].trailing_zeros() as u8, |(_, v)| v),
                ));
            }
        }
        None
    }
}
fn record(
    old: &[u8],
    new: &[u8],
    id: TechniqueInfo,
    focus: Vec<usize>,
    assumed: Vec<(usize, u8)>,
    work: u64,
) -> Step {
    let t = id;
    let mut s = Step {
        technique: t.id,
        tier: t.tier,
        white: vec![],
        triangles: vec![],
        shaded: vec![],
        narrowed: vec![],
        focus,
        assumed,
        rounds: 0,
        chain: vec![],
        work,
    };
    for (i, (&a, &b)) in old.iter().zip(new).enumerate() {
        if a == b {
            continue;
        }
        if b == 1 {
            s.white.push(i)
        } else if b.count_ones() == 1 {
            s.triangles.push((i, b.trailing_zeros() as u8))
        } else if a & 1 != 0 && b & 1 == 0 {
            s.shaded.push(i)
        } else {
            s.narrowed.push((i, b))
        }
    }
    s
}
fn emit(
    steps: &mut Vec<Step>,
    visible: &mut [u8],
    next: &[u8],
    mut step: Step,
    last_work: &mut u64,
    work: u64,
) {
    if step.white.is_empty() && step.triangles.is_empty() && step.shaded.is_empty() {
        return;
    }
    step.narrowed = record(visible, next, ZERO, vec![], vec![], 0).narrowed;
    // Shaded is a visible mark; retain its exact orientation mask as well.
    step.narrowed.extend(
        step.shaded
            .iter()
            .filter_map(|&i| (next[i] != 30).then_some((i, next[i]))),
    );
    step.work = work - *last_work;
    *last_work = work;
    visible.copy_from_slice(next);
    steps.push(step);
}

// Follow only the same kind of geometric deduction through changed cells.
fn extend_geometry(
    propagation: &Propagation,
    before: &[u8],
    after: &mut [u8],
    id: TechniqueInfo,
    focus: &mut Vec<usize>,
    work: &mut u64,
) -> Result<(), usize> {
    let mut queue: std::collections::VecDeque<_> = before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .flat_map(|(i, _)| propagation.at[i].iter().copied())
        .collect();
    while let Some(k) = queue.pop_front() {
        if *work >= propagation.limit {
            break;
        }
        let r = &propagation.rs[k];
        if geometry_technique(r, after).id != id.id {
            continue;
        }
        *work += 1;
        let support = r.table.support(&r.cells, after).ok_or(r.kind)?;
        for (&i, &m) in r.cells.iter().zip(&support) {
            if after[i] != m {
                after[i] = m;
                focus.extend(&r.focus);
                queue.extend(&propagation.at[i]);
            }
        }
    }
    focus.sort_unstable();
    focus.dedup();
    Ok(())
}

fn marked_count(p: &Puzzle, a: &[u8]) -> usize {
    a.iter()
        .zip(p.clues())
        .filter(|(m, clue)| **clue == Clue::None && (m.count_ones() == 1 || **m & 1 == 0))
        .count()
}

pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    let rs = rules(p);
    let pairs = clue_pairs(&rs, p.len());
    let at = incident_rules(&rs, p.len());
    let mut shapes = techniques_impl::window::instances(p);
    let mut technique_updates = vec![0; TECHNIQUES.len()];
    let total_work = if p.len() > 900 {
        limits
            .total_work
            .min(limits.large_total_work.unwrap_or(u64::MAX))
    } else {
        limits.total_work
    };
    let mut a = initial(p);
    // Remove orientations ruled out by the static geometry before solving.
    let unrestricted = a.clone();
    for r in rs.iter().filter(|r| r.kind == 2) {
        if let Some(support) = r.table.support(&r.cells, &unrestricted) {
            for (&i, &mask) in r.cells.iter().zip(&support) {
                let next = a[i] & mask;
                // Keep white-only deductions for the wall or black corner technique.
                if next != 1 && next != 0 {
                    a[i] = next;
                }
            }
        }
    }
    let initial_cells = a.clone();
    let mut steps = vec![];
    let mut visible = a.clone();
    let mut last_work = 0;
    let mut work = 0;
    let mut highest = 0;
    let mut first_tier1 = None;
    let state = 'outer: loop {
        if a.contains(&0) {
            break State::Broken;
        }
        if a.iter().all(|m| m.count_ones() == 1) {
            let answer: Vec<_> = a.iter().map(|m| m.trailing_zeros() as u8).collect();
            break if check_solution(p, &answer).is_ok() {
                State::Solved
            } else {
                State::Broken
            };
        }
        if work >= total_work {
            break State::Stuck;
        }
        let start = work;
        for tier in 1..=limits.max_tier.min(7) {
            let first = shapes.partition_point(|s| s.info.tier < tier);
            let last = shapes.partition_point(|s| s.info.tier <= tier);
            for shape in &mut shapes[first..last] {
                use techniques_impl::window::Outcome;
                match shape.apply(&a, &rs, &at, &mut work, total_work) {
                    Outcome::Unchanged => {}
                    Outcome::Broken => break 'outer State::Broken,
                    Outcome::Limit => break 'outer State::Stuck,
                    Outcome::Changed(b) => {
                        technique_updates[TECHNIQUES
                            .iter()
                            .position(|t| t.id == shape.info.id)
                            .unwrap()] += 1;
                        emit(
                            &mut steps,
                            &mut visible,
                            &b,
                            record(&a, &b, shape.info, shape.focus.clone(), vec![], 0),
                            &mut last_work,
                            work,
                        );
                        if first_tier1.is_none() && steps.last().is_some_and(|step| step.tier > 1) {
                            first_tier1 = Some(marked_count(p, &a));
                        }
                        a = b;
                        highest = highest.max(tier);
                        continue 'outer;
                    }
                }
            }
            if tier <= 2 {
                for r in &rs {
                    let id = geometry_technique(r, &a);
                    if id.tier != tier {
                        continue;
                    }

                    let mut b = a.clone();
                    match reduce(r, &mut b, &mut work) {
                        Err(_) => break 'outer State::Broken,
                        Ok(true) => {
                            let mut focus = r.focus.clone();
                            if matches!(id.id, "reflection" | "white_chain")
                                && extend_geometry(
                                    &Propagation {
                                        rs: &rs,
                                        at: &at,
                                        limit: total_work,
                                    },
                                    &a,
                                    &mut b,
                                    id,
                                    &mut focus,
                                    &mut work,
                                )
                                .is_err()
                            {
                                break 'outer State::Broken;
                            }
                            let display_id = display_geometry_technique(p, id, r, &a, &b);
                            if id.id == "black_corner" {
                                technique_updates[TECHNIQUES
                                    .iter()
                                    .position(|t| t.id == display_id.id)
                                    .unwrap()] += 1;
                            }
                            emit(
                                &mut steps,
                                &mut visible,
                                &b,
                                record(&a, &b, display_id, focus, vec![], 0),
                                &mut last_work,
                                work,
                            );
                            if tier > 1
                                && first_tier1.is_none()
                                && steps.last().is_some_and(|step| step.tier > 1)
                            {
                                first_tier1 = Some(marked_count(p, &a));
                            }
                            a = b;
                            highest = highest.max(tier);
                            continue 'outer;
                        }
                        _ => {}
                    }
                    if work >= total_work {
                        break 'outer State::Stuck;
                    }
                }
            } else if tier == 3 {
                for &(k, v, shared) in &pairs {
                    if work >= total_work {
                        break 'outer State::Stuck;
                    }
                    if let Some(b) = pair_support(&a, &rs[k], &rs[v], shared, &mut work, total_work)
                    {
                        if b.contains(&0) {
                            break 'outer State::Broken;
                        }
                        if b != a {
                            let mut focus = rs[k].focus.clone();
                            focus.extend(&rs[v].focus);
                            emit(
                                &mut steps,
                                &mut visible,
                                &b,
                                record(&a, &b, clue_technique(p, &rs[k]), focus, vec![], 0),
                                &mut last_work,
                                work,
                            );
                            if tier > 1
                                && first_tier1.is_none()
                                && steps.last().is_some_and(|step| step.tier > 1)
                            {
                                first_tier1 = Some(marked_count(p, &a));
                            }
                            a = b;
                            highest = highest.max(tier);
                            continue 'outer;
                        }
                    }
                }
            } else if tier >= 4 && (tier < 6 || limits.trial_work > 0) {
                let budget = if tier < 6 {
                    500_000
                } else if tier == 6 && limits.max_tier >= 7 {
                    limits.trial_work / 2
                } else {
                    limits.trial_work
                };
                let limit = total_work.min(start.saturating_add(budget));
                let mut trial = Trial {
                    p,
                    propagation: Propagation {
                        rs: &rs,
                        at: &at,
                        limit,
                    },
                    work: &mut work,
                };
                if let Some((b, id, i, v)) = trial.try_states(&a, tier, None) {
                    if b.contains(&0) {
                        break 'outer State::Broken;
                    }
                    let mut step = record(&a, &b, id, vec![i], vec![(i, v)], 0);
                    if tier <= 5
                        && (!step.white.is_empty()
                            || !step.triangles.is_empty()
                            || !step.shaded.is_empty())
                    {
                        let mut branch = a.clone();
                        branch[i] = 1 << v;
                        let mut proof_work = 0;
                        let proof = Propagation {
                            rs: &rs,
                            at: &at,
                            limit: u64::MAX,
                        };
                        let mut history = ReadHistory::default();
                        let _ = proof.run_tracked(
                            &mut branch,
                            &mut proof_work,
                            if tier == 4 { 1 } else { 3 },
                            &[i],
                            Some(&mut history),
                        );
                        step.rounds = history.rounds;
                        step.chain = history.chain;
                        step.focus.extend(history.focus);
                        step.focus.sort_unstable();
                        step.focus.dedup();
                    }
                    emit(&mut steps, &mut visible, &b, step, &mut last_work, work);
                    if tier > 1
                        && first_tier1.is_none()
                        && steps.last().is_some_and(|step| step.tier > 1)
                    {
                        first_tier1 = Some(marked_count(p, &a));
                    }
                    a = b;
                    highest = highest.max(tier);
                    continue 'outer;
                }
            }
        }
        break State::Stuck;
    };
    Solved {
        state,
        technique_updates,
        steps,
        initial_cells,
        initial_tier1: first_tier1.unwrap_or_else(|| marked_count(p, &a)),
        cells: a,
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
    pub technique_updates: Vec<usize>,
    pub technique_cells: Vec<usize>,
    pub tier_counts: [usize; 7],
    pub read_round_counts: [usize; 3],
    pub trials: usize,
    pub nested_trials: usize,
    pub work: u64,
    pub max_work: u64,
    pub w: usize,
    pub h: usize,
    pub cells: usize,
    pub black: usize,
    pub numbered: usize,
    pub numbers: [usize; 5],
    pub white: usize,
    pub initial_tier1: usize,
}
pub fn summary(p: &Puzzle, s: &Solved) -> Summary {
    let mut numbers = [0; 5];
    let mut black = 0;
    for c in p.clues() {
        if *c != Clue::None {
            black += 1
        }
        if let Clue::Number(n) = c {
            numbers[*n as usize] += 1
        }
    }
    let mut counts = vec![0; TECHNIQUES.len()];
    let mut cells = counts.clone();
    let mut tiers = [0; 7];
    let mut read_round_counts = [0; 3];
    for step in &s.steps {
        let i = TECHNIQUES
            .iter()
            .position(|t| t.id == step.technique)
            .unwrap();
        counts[i] += 1;
        cells[i] += step.white.len() + step.triangles.len() + step.shaded.len();
        tiers[step.tier as usize - 1] += 1;
        if (1..=3).contains(&step.rounds) {
            read_round_counts[step.rounds - 1] += 1;
        }
    }
    Summary {
        state: s.state,
        tier: s.tier,
        steps: s.steps.len(),
        technique_counts: counts,
        technique_updates: s.technique_updates.clone(),
        technique_cells: cells,
        tier_counts: tiers,
        read_round_counts,
        trials: tiers[5],
        nested_trials: tiers[6],
        work: s.work,
        max_work: s.steps.iter().map(|s| s.work).max().unwrap_or(0),
        w: p.w(),
        h: p.h(),
        cells: p.len(),
        black,
        numbered: numbers.iter().sum(),
        numbers,
        white: p.len() - black,
        initial_tier1: s.initial_tier1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn white_chain_corner() {
        let p = Puzzle::new(2, 2, vec![Clue::None; 4]).unwrap();
        let rs = rules(&p);
        let r = rs.iter().find(|r| r.kind == 3).unwrap();
        let mut masks = [31, 1, 3, 3];
        let mut work = 0;
        assert!(reduce(r, &mut masks, &mut work).unwrap());
        assert_eq!(masks, [11, 1, 1, 3]);
    }
}
