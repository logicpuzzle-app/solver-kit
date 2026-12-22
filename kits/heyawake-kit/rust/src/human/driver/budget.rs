use crate::{profile, work};

use super::{Options, Probe};

/// The inexpensive HM pass has its own allowance after the puzzle limit.
const CHEAP_HM_WORK: u64 = 2_000_000;

pub(super) struct Budget {
    puzzle: Option<u64>,
    per_move: Option<u64>,
    remaining_move: Option<u64>,
    cheap_hm: u64,
    profiling: bool,
    move_number: usize,
    pub first_cut: Option<usize>,
    pub move_cuts: Vec<usize>,
    pub units: Vec<(&'static str, u64)>,
    pub total: u64,
}

impl Budget {
    pub fn new(options: Options) -> Self {
        Self {
            puzzle: options.budget,
            per_move: options.move_budget,
            remaining_move: options.move_budget,
            cheap_hm: CHEAP_HM_WORK,
            profiling: profile::enabled(),
            move_number: 1,
            first_cut: None,
            move_cuts: Vec::new(),
            units: Vec::new(),
            total: 0,
        }
    }

    pub fn start_move(&mut self, number: usize) {
        self.move_number = number;
        self.remaining_move = self.per_move;
    }

    pub fn current_move(&self) -> usize {
        self.move_number
    }

    pub fn cheap_hm(&mut self, run: impl FnOnce() -> Probe) -> Probe {
        if self.cheap_hm == 0 {
            return Ok(None);
        }
        let (result, units, cut) =
            profile::measure("HM-cheap", || work::measure(Some(self.cheap_hm), run));
        self.cheap_hm -= units;
        self.record("HM-cheap", units);
        if cut {
            Ok(None)
        } else {
            result
        }
    }

    pub fn probe(&mut self, name: &'static str, run: impl FnOnce() -> Probe) -> Probe {
        if self.first_cut.is_some() || self.move_cuts.last() == Some(&self.move_number) {
            return Ok(None);
        }
        let limit = match (self.puzzle, self.remaining_move) {
            (Some(puzzle), Some(per_move)) => Some(puzzle.min(per_move)),
            (puzzle, per_move) => puzzle.or(per_move),
        };
        if limit.is_none() && !self.profiling {
            return profile::probe(name, run);
        }
        let mut spent = 0;
        let mut cut = false;
        let result = profile::probe(name, || {
            if limit == Some(0) {
                cut = true;
                return Ok(None);
            }
            let (result, units, interrupted) = work::measure(limit, run);
            spent = units;
            cut = interrupted;
            if cut {
                Ok(None)
            } else {
                result
            }
        });
        self.total += spent;
        self.record(name, spent);
        if let Some(left) = &mut self.puzzle {
            *left -= spent;
            if cut && *left == 0 {
                self.first_cut = Some(self.move_number);
            }
        }
        if let Some(left) = &mut self.remaining_move {
            *left -= spent;
            if cut && *left == 0 {
                self.move_cuts.push(self.move_number);
            }
        }
        result
    }

    fn record(&mut self, name: &'static str, units: u64) {
        if self.profiling {
            if let Some((_, total)) = self.units.iter_mut().find(|(stage, _)| *stage == name) {
                *total += units;
            } else {
                self.units.push((name, units));
            }
        }
    }
}
