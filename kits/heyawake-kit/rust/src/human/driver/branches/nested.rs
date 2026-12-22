use std::collections::VecDeque;

use crate::work;

use super::{room_seed, shared, window_seed, Branch, Cases, Listing, Search};
use crate::human::driver::{colours_json, difference, Colours, Move, Probe, Seed, H8N};
use crate::{
    answer_model::{AnswerModel, CellState},
    board::Board,
};

pub(in crate::human::driver) const LEGACY_WORK_PER_PUZZLE: usize = 18_000;
pub(in crate::human::driver) const WORK_PER_PUZZLE: usize = 144_000;

#[derive(Clone, Copy)]
pub(in crate::human::driver) struct Budget {
    remaining: usize,
    pub cutoffs: usize,
}

impl Budget {
    pub fn new(remaining: usize) -> Self {
        Self {
            remaining,
            cutoffs: 0,
        }
    }

    fn spend(&mut self, board: &Board) -> Result<(), Cutoff> {
        let weight = board.cell_count().div_ceil(100);
        self.remaining = self.remaining.checked_sub(weight).ok_or(Cutoff)?;
        Ok(())
    }
}

struct Cutoff;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::human::driver) struct Proof {
    splits: Vec<SplitProof>,
    end: Option<(&'static str, Colours)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SplitProof {
    seed: Seed,
    before: Colours,
    branches: Vec<ChoiceProof>,
    common: Colours,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ChoiceProof {
    assumption: Colours,
    writes: Colours,
    rounds: usize,
    broken: Option<&'static str>,
}

impl Proof {
    pub fn amount(&self) -> usize {
        self.splits.len()
    }

    pub fn json(&self, board: &Board) -> String {
        let splits: Vec<_> =
            self.splits
                .iter()
                .map(|split| {
                    let branches: Vec<_> = split
                        .branches
                        .iter()
                        .map(|branch| {
                            format!(
                    "{{\"assumption\":[{}],\"writes\":[{}],\"rounds\":{},\"broken\":{}}}",
                    colours_json(board, &branch.assumption),
                    colours_json(board, &branch.writes),
                    branch.rounds,
                    branch.broken.map_or("null".to_owned(), crate::human::attribute::json_string),
                )
                        })
                        .collect();
                    format!(
                        "{{\"seed\":{},\"before\":[{}],\"branches\":[{}],\"common\":[{}]}}",
                        split.seed.json(board),
                        colours_json(board, &split.before),
                        branches.join(","),
                        colours_json(board, &split.common),
                    )
                })
                .collect();
        let mut json = format!(",\"nested\":[{}]", splits.join(","));
        if let Some((reason, writes)) = &self.end {
            json.push_str(&format!(
                ",\"nested_end\":{},\"nested_end_writes\":[{}]",
                crate::human::attribute::json_string(reason),
                colours_json(board, writes),
            ));
        }
        json
    }
}

impl Search<'_, '_> {
    pub(in crate::human::driver) fn nested(
        &mut self,
        budget: &mut Budget,
        recent: &Colours,
    ) -> Probe {
        match self.search_nested(budget, recent) {
            Ok(step) => Ok(step),
            Err(Cutoff) if work::cut() => Ok(None),
            Err(Cutoff) => {
                budget.cutoffs += 1;
                budget.remaining = 0;
                Ok(None)
            }
        }
    }

    fn search_nested(
        &mut self,
        budget: &mut Budget,
        recent: &Colours,
    ) -> Result<Option<Move>, Cutoff> {
        let mut cells: Vec<_> = (0..self.board.cell_count())
            .filter(|&cell| self.answer.is_unknown(cell))
            .collect();
        if !recent.is_empty() {
            let origins: Vec<_> = recent
                .iter()
                .map(|&(cell, _)| self.board.position(cell))
                .collect();
            if !work::spend(2 * cells.len() as u64 * origins.len() as u64) {
                return Err(Cutoff);
            }
            cells.sort_by_cached_key(|&cell| {
                let (x, y) = self.board.position(cell);
                origins
                    .iter()
                    .map(|&(a, b)| x.abs_diff(a) + y.abs_diff(b))
                    .min()
                    .unwrap()
            });
        }
        for cell in cells {
            for (state, inverse) in [
                (CellState::Black, CellState::White),
                (CellState::White, CellState::Black),
            ] {
                let mut trial =
                    Branch::new(self.answer, vec![(cell, state)]).map_err(|_| Cutoff)?;
                self.propagate(&mut trial, budget)?;
                if trial.broken.is_some() || !trial.settled || trial.trial.is_complete() {
                    continue;
                }
                if let Some(proof) = self.inner_proof(trial, budget)? {
                    let mut step =
                        Move::new(H8N, proof.amount(), Seed::Cell(cell), vec![(cell, inverse)]);
                    step.assumption.push((cell, state));
                    step.nested = Some(proof);
                    return Ok(Some(step));
                }
            }
        }
        Ok(None)
    }

    fn inner_proof(
        &mut self,
        mut outer: Branch,
        budget: &mut Budget,
    ) -> Result<Option<Proof>, Cutoff> {
        let mut splits = Vec::new();
        for _ in 0..2 {
            let before = difference(self.answer, &outer.trial);
            let mut picked = None;
            for Cases(seed, choices) in
                nearby_cases(self.board, &outer.trial, &self.rooms.clues, &before, budget)?
            {
                let mut branches = Vec::with_capacity(choices.len());
                let mut rounds = Vec::with_capacity(choices.len());
                for choice in choices {
                    let mut branch = Branch::new(&outer.trial, choice).map_err(|_| Cutoff)?;
                    rounds.push(self.propagate(&mut branch, budget)?);
                    branches.push(branch);
                }
                let common = match shared(&outer.trial, &branches) {
                    Ok(cells) if cells.is_empty() => continue,
                    common => common,
                };
                let proof = SplitProof {
                    seed,
                    before: before.clone(),
                    branches: branches
                        .into_iter()
                        .zip(rounds)
                        .map(|(branch, rounds)| ChoiceProof {
                            writes: difference(&outer.trial, &branch.trial),
                            assumption: branch.assumption,
                            broken: branch.broken_reason,
                            rounds,
                        })
                        .collect(),
                    common: common.as_ref().cloned().unwrap_or_default(),
                };
                splits.push(proof);
                match common {
                    Ok(cells) => picked = Some(cells),
                    Err(()) => return Ok(Some(Proof { splits, end: None })),
                }
                break;
            }
            let Some(common) = picked else {
                break;
            };
            for (cell, colour) in common {
                outer.trial.set(cell, colour).unwrap();
            }
            outer.settled = false;
            outer.decided = outer.unknown_after_assumption - outer.trial.unknown_count();
            self.propagate(&mut outer, budget)?;
            if let Some(reason) = outer.broken_reason {
                return Ok(Some(Proof {
                    splits,
                    end: Some((reason, difference(self.answer, &outer.trial))),
                }));
            }
            if !outer.settled || outer.trial.is_complete() {
                break;
            }
        }
        Ok(None)
    }

    fn propagate(&mut self, branch: &mut Branch, budget: &mut Budget) -> Result<usize, Cutoff> {
        for round in 1..=self.options.rounds {
            budget.spend(self.board)?;
            self.advance(branch, round, self.options.branch);
            if work::cut() {
                return Err(Cutoff);
            }
            if branch.broken.is_some() || branch.settled {
                return Ok(round);
            }
        }
        Ok(self.options.rounds)
    }
}

fn nearby_cases(
    board: &Board,
    answer: &AnswerModel,
    clues: &[(usize, i32)],
    changes: &Colours,
    budget: &mut Budget,
) -> Result<Vec<Cases>, Cutoff> {
    if !work::spend((board.cell_count() * 3 + board.windows().len() * 8) as u64) {
        return Err(Cutoff);
    }
    let mut distance = vec![u8::MAX; board.cell_count()];
    let mut frontier = VecDeque::new();
    for &(cell, _) in changes {
        distance[cell] = 0;
        frontier.push_back(cell);
    }
    while let Some(cell) = frontier.pop_front() {
        let next = distance[cell] + 1;
        if next > 3 {
            continue;
        }
        for &neighbour in board.neighbours(cell) {
            if distance[neighbour] > next {
                distance[neighbour] = next;
                frontier.push_back(neighbour);
            }
        }
    }
    let nearby = |cell: usize| distance[cell] <= 3 && answer.is_unknown(cell);
    let mut cases = Vec::new();
    budget.spend(board)?;
    for (id, window) in board.windows().iter().enumerate() {
        if window.iter().copied().any(nearby) {
            if let Some(seed) = window_seed(board, answer, id) {
                cases.push(seed);
            }
        }
    }
    if let Ok(mut listing) = Listing::new(board, answer) {
        for &(room, want) in clues {
            if board.room(room).cells.iter().copied().any(nearby) {
                budget.spend(board)?;
                if work::cut() {
                    return Err(Cutoff);
                }
                if let Ok(Some(seed)) = room_seed(board, answer, &mut listing, room, want, 3) {
                    cases.push(seed);
                }
            }
        }
    }
    cases.sort_by_key(|Cases(seed, choices)| {
        (
            choices.len(),
            matches!(seed, Seed::Room(_)),
            seed.origin(board),
        )
    });
    Ok(cases)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::shape_table::rectangle_board;

    #[test]
    fn window_cases_cover_every_open_cell_of_a_window_requiring_black() {
        let board = Board::new(
            3,
            2,
            vec![true, true, false, false],
            vec![true; 3],
            vec![None; 4],
        )
        .unwrap();
        let mut answer = AnswerModel::new(&board);
        let id = board
            .windows()
            .iter()
            .position(|window| window.as_slice() == [0, 1, 2])
            .unwrap();
        for open in [vec![0, 1, 2], vec![0, 2]] {
            if open.len() == 2 {
                answer.set(1, CellState::White).unwrap();
            }
            let Cases(_, choices) = window_seed(&board, &answer, id).unwrap();
            assert_eq!(
                choices,
                open.iter()
                    .map(|&cell| vec![(cell, CellState::Black)])
                    .collect::<Vec<_>>()
            );
            for mask in 1u8..8 {
                if mask & (mask << 1) != 0 || open.len() == 2 && mask & 2 != 0 {
                    continue;
                }
                assert!(choices.iter().any(|choice| mask & (1 << choice[0].0) != 0));
            }
        }
        answer.set(0, CellState::Black).unwrap();
        assert!(window_seed(&board, &answer, id).is_none());
    }

    #[test]
    fn room_cases_cover_every_placement_and_reject_an_incomplete_listing() {
        let (board, room) = rectangle_board(6, 4, (1, 1), (3, 1), 1);
        let mut answer = AnswerModel::new(&board);
        let room_cells = &board.room(room).cells;
        for open in [room_cells.to_vec(), vec![room_cells[0], room_cells[2]]] {
            if open.len() == 2 {
                answer.set(room_cells[1], CellState::White).unwrap();
            }
            let mut listing = Listing::new(&board, &answer).unwrap();
            let Cases(_, mut cases) = room_seed(&board, &answer, &mut listing, room, 1, 3)
                .unwrap()
                .unwrap();
            let mut expected: Vec<Colours> = open
                .iter()
                .map(|&black| {
                    open.iter()
                        .map(|&cell| {
                            (
                                cell,
                                if cell == black {
                                    CellState::Black
                                } else {
                                    CellState::White
                                },
                            )
                        })
                        .collect()
                })
                .collect();
            let order = |choice: &Colours| {
                choice
                    .iter()
                    .find(|&&(_, state)| state == CellState::Black)
                    .unwrap()
                    .0
            };
            cases.sort_by_key(order);
            expected.sort_by_key(order);
            assert_eq!(cases, expected);
            assert!(
                room_seed(&board, &answer, &mut listing, room, 1, open.len() - 1)
                    .unwrap()
                    .is_none()
            );
        }
    }
}
