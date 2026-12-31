use super::*;
use std::collections::{BTreeMap, BTreeSet};

// Each assumption starts from synchronized domains and reach. Only changes
// after its checkpoint are logged; nested assumptions use the same journal.
enum Undo {
    Owner(usize),
    List(usize, Vec<Rect>),
}

struct Trial<'a> {
    p: &'a Puzzle,
    d: &'a mut Domains,
    cache: &'a mut Incremental,
    journal: Vec<Undo>,
    saved_lists: Vec<BTreeSet<usize>>,
}

impl Trial<'_> {
    fn apply(&mut self, cells: &[(usize, usize)]) -> Outcome<()> {
        for &(i, id) in cells {
            match self.d.owner[i] {
                Some(other) if other != id => return Err(Stop::Placement),
                Some(_) => {}
                None => {
                    self.journal.push(Undo::Owner(i));
                    self.d.owner[i] = Some(id);
                    self.d.assigned.push((i, id));
                }
            }
        }
        Ok(())
    }

    fn remember_list(&mut self, id: usize, old: Vec<Rect>) {
        // A checkpoint needs the original list only once, even if the
        // same clue loses candidates in several propagation rounds.
        if self.saved_lists.last_mut().unwrap().insert(id) {
            self.journal.push(Undo::List(id, old));
        }
    }

    fn exclude(&mut self, cells: &[(usize, usize)], b: &mut Budget) -> Outcome<()> {
        b.charge(cells.iter().map(|&(_, id)| self.d.rects[id].len()).sum())?;
        for &(i, id) in cells {
            let old = std::mem::take(&mut self.d.rects[id]);
            self.d.rects[id] = old
                .iter()
                .copied()
                .filter(|r| !r.contains(i, self.p.w()))
                .collect();
            self.d.dirty.insert(id);
            self.remember_list(id, old);
        }
        Ok(())
    }

    fn refresh(&mut self, b: &mut Budget) -> Outcome<()> {
        #[cfg(test)]
        let (mut reference, mut reference_budget) = (
            self.d.clone(),
            Budget {
                used: b.used,
                limit: b.limit,
            },
        );
        let result = (|| {
            let updates = self.cache.prepare(self.p, self.d, b)?;
            let cells = self.d.assigned.iter().map(|&(i, _)| i).collect();
            for (id, old) in self
                .cache
                .replace_lists(self.p, self.d, updates, cells, false)
            {
                self.remember_list(id, old);
            }
            self.d.dirty.clear();
            self.d.assigned.clear();
            self.cache.consistent(self.p)
        })();
        #[cfg(test)]
        {
            let expected = super::super::refresh(self.p, &mut reference, &mut reference_budget);
            assert_eq!(b.used, reference_budget.used);
            assert_eq!(result, expected.as_ref().map(|_| ()).map_err(|e| *e));
            if let Ok(reach) = expected {
                assert_eq!(self.d.rects, reference.rects);
                assert_eq!(self.cache.reach.by_cell, reach.by_cell);
                assert_eq!(self.cache.reach.by_clue, reach.by_clue);
                let cells: Vec<_> = basic(self.p, &reference, &reach)
                    .into_iter()
                    .flat_map(|m| m.cells)
                    .collect();
                assert_eq!(self.cache.basic_cells(), cells);
            }
        }
        result
    }

    fn rollback(&mut self, checkpoint: usize) {
        let mut cells = BTreeSet::new();
        let mut lists = BTreeMap::new();
        while self.journal.len() > checkpoint {
            match self.journal.pop().unwrap() {
                Undo::Owner(i) => {
                    self.d.owner[i] = None;
                    cells.insert(i);
                }
                Undo::List(id, list) => {
                    lists.insert(id, list);
                }
            }
        }
        self.cache
            .replace_lists(self.p, self.d, lists.into_iter().collect(), cells, false);
        self.d.dirty.clear();
        self.d.assigned.clear();
    }

    fn rounds(&mut self, b: &mut Budget, max: usize, rounds: &mut usize) -> Outcome<()> {
        for round in 1..=max {
            *rounds = round;
            self.refresh(b)?;
            let changes = self.cache.basic_cells();
            if changes.is_empty() {
                return Ok(());
            }
            self.apply(&changes)?;
            if round == max {
                self.refresh(b)?;
                return Ok(());
            }
        }
        Ok(())
    }

    fn search(
        &mut self,
        b: &mut Budget,
        tier: u8,
        near: Option<usize>,
    ) -> Outcome<Option<Deduction>> {
        let max_rounds = match tier {
            4 => 1,
            5 => 3,
            _ => usize::MAX,
        };
        let candidates = if near.is_none() {
            self.cache.targets()
        } else {
            targets(self.p, self.d, &self.cache.reach, near)
        };
        #[cfg(test)]
        assert_eq!(candidates, targets(self.p, self.d, &self.cache.reach, near));
        for i in candidates {
            let owners = self.cache.reach.by_cell[i].clone();
            let mut common: Option<Vec<(usize, usize)>> = None;
            let mut failed = Vec::new();
            let mut failure = Stop::Placement;
            let mut rounds = 0;
            for &id in &owners {
                // The reference charged for copying ownership and every
                // candidate before each assumption.
                b.charge(self.p.len() + self.cache.candidate_count())?;
                let checkpoint = self.journal.len();
                self.saved_lists.push(BTreeSet::new());
                let mut branch_rounds = 0;
                #[cfg(test)]
                let (before, before_reach) = (self.d.clone(), self.cache.reach.clone());
                let run = (|| {
                    self.apply(&[(i, id)])?;
                    self.rounds(b, max_rounds, &mut branch_rounds)?;
                    if tier == 7 {
                        loop {
                            self.refresh(b)?;
                            let Some(next) = self.search(b, 6, Some(i))? else {
                                break;
                            };
                            self.exclude(&next.excluded, b)?;
                            self.apply(&next.cells)?;
                            self.rounds(b, usize::MAX, &mut branch_rounds)?;
                        }
                    }
                    Ok(())
                })();
                if run.is_ok() {
                    if let Some(shared) = common.as_mut() {
                        shared.retain(|&(j, id)| self.d.owner[j] == Some(id));
                    } else {
                        // Only new ownership can enter the result, so the
                        // intersection never needs a board-sized copy.
                        let mut new = Vec::new();
                        for undo in &self.journal[checkpoint..] {
                            if let Undo::Owner(j) = *undo {
                                new.push((j, self.d.owner[j].unwrap()));
                            }
                        }
                        new.sort_unstable();
                        common = Some(new);
                    }
                }
                self.rollback(checkpoint);
                self.saved_lists.pop();
                #[cfg(test)]
                {
                    assert_eq!(self.d.owner, before.owner);
                    assert_eq!(self.d.rects, before.rects);
                    assert_eq!(self.cache.reach, before_reach);
                }
                match run {
                    Err(Stop::Budget) => return Err(Stop::Budget),
                    Err(e) => {
                        failed.push((i, id));
                        failure = e;
                        rounds = rounds.max(branch_rounds);
                    }
                    Ok(()) => {}
                }
            }
            let common = common.ok_or(failure)?;
            let cells = if tier <= 5 {
                if failed.len() + 1 == owners.len() {
                    common.into_iter().filter(|&(j, _)| j == i).collect()
                } else {
                    vec![]
                }
            } else {
                common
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
                    owners.iter().map(|&id| (i, id)).collect()
                } else {
                    failed.clone()
                };
                return Ok(Some(Deduction {
                    reason,
                    cells,
                    focus: std::iter::once(i)
                        .chain(owners.iter().map(|&id| self.p.numbers()[id].0))
                        .collect(),
                    assumed,
                    rounds: (tier <= 5).then_some(rounds.max(1).min(max_rounds) as u8),
                    excluded: failed,
                }));
            }
        }
        Ok(None)
    }
}

pub(in crate::solver) fn trial(
    p: &Puzzle,
    d: &mut Domains,
    cache: &mut Incremental,
    b: &mut Budget,
    tier: u8,
) -> Outcome<Option<Deduction>> {
    let mut trial = Trial {
        p,
        d,
        cache,
        journal: Vec::new(),
        saved_lists: Vec::new(),
    };
    let result = trial.search(b, tier, None);
    debug_assert!(trial.journal.is_empty());
    result
}
