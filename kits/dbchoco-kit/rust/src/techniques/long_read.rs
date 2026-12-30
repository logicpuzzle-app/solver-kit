use super::*;

#[derive(Default)]
pub(in crate::solver) struct LongRead {
    pub nodes: u64,
    pub legacy_nodes: u64,
    pub catalog_units: u64,
    pub catalog_checks: u64,
    pub work: u64,
    pub ordering_work: u64,
    proof: Option<(Vec<bool>, u32)>,
    partial_proof: Option<Vec<Option<bool>>>,
    catalog: crate::moves::CatalogCache,
    bounded_cover_exhausted: bool,
}

impl LongRead {
    pub fn ready(&self, walls: &[Option<bool>]) -> bool {
        self.proof.is_some()
            || self.partial_proof.as_ref().is_some_and(|proof| {
                proof
                    .iter()
                    .zip(walls)
                    .any(|(a, b)| a.is_some() && b.is_none())
            })
    }

    // Propagation may prove several blocks' edges at once. Preserve
    // those deductions and present one connected block at a time.
    fn partial_step(
        &mut self,
        p: &Puzzle,
        walls: &[Option<bool>],
        anchor: Option<usize>,
    ) -> Option<Deduction> {
        let proof = self.partial_proof.as_ref()?;
        let state: Vec<_> = walls.iter().zip(proof).map(|(&a, &b)| a.or(b)).collect();
        let (ids, groups) = p.groups(|_, _, e| state[e] == Some(false));
        let mut marks = vec![Vec::new(); groups.len()];
        let mut complete = vec![true; groups.len()];
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            let (a, b) = (ids[a], ids[b]);
            if state[e].is_none() {
                complete[a] = false;
                complete[b] = false;
            }
            if walls[e].is_none() {
                if let Some(value) = proof[e] {
                    marks[a].push((e, value));
                    if a != b {
                        marks[b].push((e, value));
                    }
                }
            }
        }
        let k = anchor
            .map(|i| ids[i])
            .filter(|&k| !marks[k].is_empty())
            .or_else(|| {
                (0..groups.len())
                    .filter(|&k| !marks[k].is_empty())
                    .min_by_key(|&k| (!complete[k], groups[k].len(), groups[k][0]))
            });
        let Some(k) = k else {
            self.partial_proof = None;
            return None;
        };
        let mut focus = groups[k].clone();
        let mut selected = std::mem::take(&mut marks[k]);
        // A propagation proof may specify a connected run of boundary
        // edges without completing any of its blocks. Present that run
        // together; completed blocks still get their own step.
        if !complete[k] {
            let mut seen = vec![false; groups.len()];
            seen[k] = true;
            let mut next = 0;
            while next < selected.len() {
                let (e, wall) = selected[next];
                next += 1;
                if !wall {
                    continue;
                }
                let (a, b) = p.edges()[e];
                for i in [ids[a], ids[b]] {
                    if !complete[i] && !seen[i] {
                        seen[i] = true;
                        focus.extend(&groups[i]);
                        selected.append(&mut marks[i]);
                    }
                }
            }
            selected.sort_unstable();
            selected.dedup();
        }
        let mut d = Deduction::new("long_read", selected, focus);
        d.partial = true;
        d.depth = Some(1);
        d.proof_block = complete[k];
        Some(d)
    }

    fn proof_step(&mut self, p: &Puzzle, walls: &[Option<bool>]) -> Option<Deduction> {
        let (answer, depth) = self.proof.as_ref()?;
        let (ids, groups) = p.groups(|_, _, e| !answer[e]);
        let mut marks = vec![Vec::new(); groups.len()];
        let mut decided = vec![0usize; groups.len()];
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            let group = ids[a];
            if walls[e].is_none() {
                marks[group].push((e, answer[e]));
                if ids[b] != group {
                    marks[ids[b]].push((e, answer[e]));
                }
            } else {
                decided[group] += 1;
                if ids[b] != group {
                    decided[ids[b]] += 1;
                }
            }
        }
        let mut attached = vec![false; groups.len()];
        let mut neighbors = vec![std::collections::BTreeSet::new(); groups.len()];
        for &(a, b) in p.edges() {
            let (a, b) = (ids[a], ids[b]);
            if a != b {
                attached[a] |= marks[b].is_empty();
                attached[b] |= marks[a].is_empty();
                if !marks[b].is_empty() {
                    neighbors[a].insert(b);
                }
                if !marks[a].is_empty() {
                    neighbors[b].insert(a);
                }
            }
        }
        let mut order: Vec<_> = (0..groups.len())
            .filter(|&k| !marks[k].is_empty())
            .collect();
        order.sort_by_key(|&k| (!attached[k], decided[k] == 0, groups[k].len(), groups[k][0]));
        let first = *order.first()?;
        let mut ordering_work = 0;
        let k = if order.len() <= 8 {
            first
        } else {
            // When many blocks are still unsettled, compare how many
            // other blocks are finished by a short basic-technique pass.
            // Prefer a block attached to a finished part of the board,
            // and the smaller block among equally productive choices.
            let mut eligible = order.clone();
            let mut candidates: Vec<_> = eligible.iter().copied().take(6).collect();
            eligible.sort_by_key(|&k| {
                (
                    std::cmp::Reverse(neighbors[k].len()),
                    groups[k].len(),
                    groups[k][0],
                )
            });
            for k in eligible.into_iter().take(6) {
                if !candidates.contains(&k) {
                    candidates.push(k);
                }
            }
            candidates
                .into_iter()
                .min_by_key(|&k| {
                    let (completed, edges, work) = Self::basic_progress(p, walls, &marks, k);
                    ordering_work += work;
                    (
                        std::cmp::Reverse(completed),
                        std::cmp::Reverse(edges),
                        !attached[k],
                        decided[k] == 0,
                        groups[k].len(),
                        groups[k][0],
                    )
                })
                .unwrap_or(first)
        };
        self.ordering_work += ordering_work;
        let mut d = Deduction::new(
            "long_read",
            std::mem::take(&mut marks[k]),
            groups[k].clone(),
        );
        d.depth = Some(*depth);
        d.proof_block = true;
        Some(d)
    }

    fn basic_progress(
        p: &Puzzle,
        walls: &[Option<bool>],
        marks: &[Marks],
        k: usize,
    ) -> (usize, usize, u64) {
        let mut trial = walls.to_vec();
        for &(e, value) in &marks[k] {
            trial[e] = Some(value);
        }
        let mut budget = Budget {
            work: 0,
            limit: 50_000,
        };
        let mut cache = shape_list::Cache::new(p);
        let mut edges = 0;
        for _ in 0..12 {
            let result = direct(p, &trial, 2, &mut budget, &mut cache, false);
            let Ok(Some(d)) = result else {
                break;
            };
            for (e, value) in d.marks {
                if trial[e].is_none() {
                    trial[e] = Some(value);
                    edges += 1;
                }
            }
            if budget.exhausted() {
                break;
            }
        }
        let completed = marks
            .iter()
            .enumerate()
            .filter(|(i, m)| *i != k && !m.is_empty() && m.iter().all(|&(e, _)| trial[e].is_some()))
            .count();
        (completed, edges, budget.work)
    }

    fn edge(p: &Puzzle, e: usize, assumed: bool, depth: u32) -> Deduction {
        let (a, b) = p.edges()[e];
        let mut d = Deduction::new("long_read", vec![(e, !assumed)], vec![a, b]);
        d.assumed.push((e, assumed));
        d.depth = Some(depth);
        d
    }

    pub fn find(
        &mut self,
        p: &Puzzle,
        walls: &[Option<bool>],
        limits: &Limits,
        cache: &shape_list::Cache,
    ) -> Option<Deduction> {
        if let Some(mut d) = self
            .proof_step(p, walls)
            .or_else(|| self.partial_step(p, walls, None))
        {
            d.proof_reused = true;
            return Some(d);
        }
        if self.nodes >= limits.long_read_nodes || self.work >= limits.long_read_work {
            return None;
        }
        let before = (self.nodes, self.work);
        let mut found = self.prove(p, walls, limits, cache);
        if let Some(d) = found.as_mut() {
            d.search_nodes = self.nodes - before.0;
            d.search_work = self.work - before.1;
            if d.assumed.is_empty() {
                let (e, value) = d.marks[0];
                d.assumed.push((e, !value));
            }
        }
        found
    }

    // Large-board scans touch more memory and the overlap catalogs
    // carry longer lists. Charge their reading work at twice the rate.
    fn work_factor(p: &Puzzle) -> u64 {
        if p.len() > 160 {
            2
        } else {
            1
        }
    }

    fn count(
        &mut self,
        p: &Puzzle,
        walls: &[Option<bool>],
        max: usize,
        cap: u64,
        limits: &Limits,
    ) -> Option<crate::Count> {
        // The legacy enumerator counts visited subsets. Calibrate its
        // allowance against the heavier incidence and domain scans.
        let factor = Self::work_factor(p);
        let work_per_node = (if p.len() <= 160 { 128 } else { 48 }) * factor;
        let available = limits.long_read_work.saturating_sub(self.work);
        let setup = (p.len() as u64).saturating_mul(32 * factor);
        let n = cap
            .min(limits.long_read_nodes.saturating_sub(self.nodes))
            .min(available.saturating_sub(setup) / work_per_node);
        if n == 0 {
            return None;
        }
        let result = crate::search::legacy_count(p, walls, max, n);
        self.nodes += result.nodes;
        self.legacy_nodes += result.nodes;
        self.work += setup + work_per_node * result.nodes;
        Some(result)
    }

    fn symbolic(p: &Puzzle) -> bool {
        crate::moves::prefers_symbolic(p)
            && p.clues().iter().any(|c| c.size().is_some_and(|n| n >= 12))
    }

    fn cover(
        &mut self,
        p: &Puzzle,
        walls: &[Option<bool>],
        max: usize,
        nodes: u64,
        work: u64,
        limits: &Limits,
    ) -> Option<crate::moves::Reading> {
        let n = nodes.min(limits.long_read_nodes.saturating_sub(self.nodes));
        let factor = Self::work_factor(p);
        let w = work.min(limits.long_read_work.saturating_sub(self.work) / factor);
        if n == 0 || w == 0 || p.len() > 400 {
            return None;
        }
        let result = crate::moves::cover_search_with_mode(
            p,
            walls,
            max,
            n,
            w,
            Self::symbolic(p),
            Some(&mut self.catalog),
        );
        self.nodes += result.nodes;
        self.catalog_units += result.catalog_units;
        self.catalog_checks += result.catalog_checks;
        self.work += result.work * factor;
        Some(result)
    }

    fn prove(
        &mut self,
        p: &Puzzle,
        walls: &[Option<bool>],
        limits: &Limits,
        cache: &shape_list::Cache,
    ) -> Option<Deduction> {
        if p.len() > 400 {
            for cap in [500_000, 2_000_000, 5_000_000, 10_000_000, 20_000_000] {
                let count = self.count(p, walls, 2, cap, limits)?;
                if !count.exhausted {
                    if count.solutions == 1 {
                        self.proof = Some((count.first.unwrap(), count.depth));
                    }
                    return self.proof_step(p, walls);
                }
            }
            return None;
        }
        let large = p.len() > 160;
        if p.len() <= 400 {
            let cap = limits
                .long_read_nodes
                .saturating_sub(self.nodes)
                .min(3_000_000);
            let factor = Self::work_factor(p);
            let work = (limits.long_read_work.saturating_sub(self.work) / factor).min(200_000_000);
            let (proof, n, w, checks) =
                crate::moves::catalog_deduction(p, walls, cap, work, &mut self.catalog);
            self.nodes += n;
            self.catalog_units += n;
            self.catalog_checks += checks;
            self.work += w.min(work) * factor;
            if let Some(proof) = proof.filter(|_| w <= work) {
                let mut d = if let Some(state) = proof.state {
                    self.partial_proof = Some(state);
                    self.partial_step(p, walls, proof.focus.first().copied())?
                } else {
                    let mut d = Deduction::new("long_read", proof.marks, proof.focus);
                    d.proof_block = proof.complete;
                    d
                };
                d.depth = Some(1);
                d.candidates = Some(proof.candidates as u32);
                d.partial = true;
                return Some(d);
            }
        }
        // When a complete catalog is available, its exact cover can
        // prove the result directly without another subset enumeration.
        let mut example = None;
        if !self.catalog.has_complete() {
            let first = self.count(p, walls, 2, if large { 100_000 } else { 300_000 }, limits)?;
            if !first.exhausted {
                if first.solutions == 1 {
                    self.proof = Some((first.first.unwrap(), first.depth));
                }
                return self.proof_step(p, walls);
            }
            example = first.first;
        }
        let dense_large = Self::symbolic(p);
        let (cap, w) = if dense_large {
            (u64::MAX, u64::MAX)
        } else if large {
            (20_000_000, 20_000_000_000)
        } else {
            (5_000_000, 5_000_000_000)
        };
        if let Some(reading) = (!self.bounded_cover_exhausted)
            .then(|| self.cover(p, walls, 2, cap, w, limits))
            .flatten()
        {
            self.bounded_cover_exhausted = reading.exhausted;
            if !reading.exhausted {
                if reading.answers.len() == 1 {
                    self.proof = Some((reading.answers.into_iter().next().unwrap(), reading.depth));
                }
                return self.proof_step(p, walls);
            }
            if example.is_none() {
                example = reading.answers.into_iter().next();
            }
        }
        if let Some(reading) = self.cover(p, walls, 2, u64::MAX, u64::MAX, limits) {
            if !reading.exhausted {
                if reading.answers.len() == 1 {
                    self.proof = Some((reading.answers.into_iter().next().unwrap(), reading.depth));
                }
                return self.proof_step(p, walls);
            }
        }
        if self.nodes >= limits.long_read_nodes || self.work >= limits.long_read_work {
            return None;
        }
        if !large {
            let nodes = 50_000.min(limits.long_read_nodes.saturating_sub(self.nodes));
            let work = 200_000_000.min(limits.long_read_work.saturating_sub(self.work));
            let r = crate::moves::search(p, walls, 2, nodes, work);
            self.nodes += r.nodes;
            self.work += r.work;
            if !r.exhausted {
                if r.answers.len() == 1 {
                    self.proof = Some((r.answers.into_iter().next().unwrap(), r.depth));
                }
                return self.proof_step(p, walls);
            }
            if example.is_none() {
                example = r.answers.into_iter().next();
            }
        }
        // Fall back to individual edge assumptions when the complete
        // cover could not decide with its available allowance.
        let edge_order = read::order_full(p, walls, cache);
        let mut order: Vec<_> = edge_order
            .iter()
            .flat_map(|&e| [(e, true), (e, false)])
            .collect();
        if p.len() <= 400 {
            let g = crate::moves::Geometry::new(p);
            let factor = Self::work_factor(p);
            let limit = 5_000_000.min(limits.long_read_work.saturating_sub(self.work) / factor);
            let mut work = g.setup_work();
            let ranked = g.rank_assumptions(p, walls, &mut work, limit);
            self.work += work.min(limit) * factor;
            if !ranked.is_empty() {
                // Interleave domain support and the original local ordering.
                let mut combined = Vec::new();
                for (a, b) in ranked.into_iter().zip(order.iter().copied()) {
                    if !combined.contains(&a) {
                        combined.push(a);
                    }
                    if !combined.contains(&b) {
                        combined.push(b);
                    }
                }
                order = combined;
            }
        }
        let passes = if large {
            [(30_000, 12), (120_000, 6), (500_000, 3)]
        } else {
            [(30_000, 48), (120_000, 32), (500_000, 16)]
        };
        for (cap, take) in passes {
            let mut tested = 0;
            for &(e, value) in &order {
                if example.as_ref().is_some_and(|a| a[e] == value) {
                    continue;
                }
                if tested >= take {
                    break;
                }
                tested += 1;
                let mut branch = walls.to_vec();
                branch[e] = Some(value);
                let c = self.count(p, &branch, 1, cap, limits)?;
                if !c.exhausted && c.solutions == 0 {
                    return Some(Self::edge(p, e, value, c.depth.saturating_add(1)));
                }
                if example.is_none() {
                    example = c.first;
                }
            }
        }
        // Repeated local enumeration is much more expensive on large
        // boards than the overlap-cover search. Leave the final fallback
        // bounded even when the overall reading allowance is large.
        let tail = if large { 2_000_000 } else { 20_000_000 };
        let last = self.count(p, walls, 2, tail, limits)?;
        if !last.exhausted && last.solutions == 1 {
            self.proof = Some((last.first.unwrap(), last.depth));
        }
        self.proof_step(p, walls)
    }
}

#[cfg(test)]
#[test]
fn proved_blocks_are_single_steps_and_reused() {
    use crate::Clue;
    let p = Puzzle::new(
        4,
        1,
        vec![false, true, false, true],
        vec![Clue::Number(1), Clue::None, Clue::Number(1), Clue::None],
    )
    .unwrap();
    let answer = vec![false, true, false];
    let mut long = LongRead {
        nodes: 10,
        work: 100,
        ordering_work: 0,
        proof: Some((answer.clone(), 2)),
        ..LongRead::default()
    };
    let mut walls = vec![None; p.edge_count()];
    let step = long
        .find(&p, &walls, &Limits::default(), &shape_list::Cache::new(&p))
        .unwrap();
    assert!(step.proof_reused);
    assert_eq!(step.focus, vec![0, 1]);
    assert_eq!(step.marks, vec![(0, false), (1, true)]);
    assert!(step.assumed.is_empty());
    assert_eq!(step.search_nodes, 0);
    for (e, v) in step.marks {
        walls[e] = Some(v);
    }
    let step = long
        .find(&p, &walls, &Limits::default(), &shape_list::Cache::new(&p))
        .unwrap();
    assert_eq!(step.focus, vec![2, 3]);
    assert_eq!(step.marks, vec![(2, false)]);
    assert!(step.proof_reused);
}

#[cfg(test)]
#[test]
fn partial_propagation_keeps_other_block_marks() {
    use crate::Clue;
    let p = Puzzle::new(4, 1, vec![false, true, false, true], vec![Clue::None; 4]).unwrap();
    let mut long = LongRead {
        partial_proof: Some(vec![Some(false), Some(true), Some(false)]),
        ..LongRead::default()
    };
    let mut walls = vec![None; p.edge_count()];
    let first = long.partial_step(&p, &walls, Some(0)).unwrap();
    assert!(first.proof_block);
    assert_eq!(first.marks, vec![(0, false), (1, true)]);
    for (e, v) in first.marks {
        walls[e] = Some(v);
    }
    assert!(long.ready(&walls));
    let second = long
        .find(&p, &walls, &Limits::default(), &shape_list::Cache::new(&p))
        .unwrap();
    assert_eq!(second.marks, vec![(2, false)]);
    assert!(second.proof_reused);
    assert!(second.proof_block);
    assert_eq!(second.search_work, 0);
}

#[cfg(test)]
#[test]
fn partial_propagation_groups_connected_boundaries() {
    use crate::Clue;
    let p = Puzzle::new(4, 2, (0..8).map(|i| i >= 4).collect(), vec![Clue::None; 8]).unwrap();
    let mut proof = vec![None; p.edge_count()];
    proof[0] = Some(true);
    proof[1] = Some(true);
    let mut long = LongRead {
        partial_proof: Some(proof),
        ..LongRead::default()
    };
    let walls = vec![None; p.edge_count()];
    let step = long.partial_step(&p, &walls, Some(0)).unwrap();
    assert!(!step.proof_block);
    assert_eq!(step.marks, vec![(0, true), (1, true)]);
    assert_eq!(step.focus, vec![0, 1, 2]);
}
