//! Bounded replay of the existing ladder for new named moves.
use super::{river, virtual_rooms, AnswerModel, Board, Driver, Move, Options, HX};

const STEP_WORK: u64 = 12_000_000;
pub(super) const PUZZLE_WORK: u64 = 90_000_000;
const REPLAY_MOVES: usize = 8;
const MAX_READING: u8 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Reading {
    level: u8,
    reached: bool,
    work: u64,
}

impl Reading {
    pub(super) fn json(self) -> String {
        format!(
            ",\"replaced_reading\":{{\"level\":{},\"reached\":{},\"work\":{}}}",
            self.level, self.reached, self.work
        )
    }
}

pub(super) fn assign(
    board: &Board,
    options: Options,
    answer: &AnswerModel,
    step: &mut Move,
    recent: &super::Colours,
    budget: &mut u64,
) {
    let (base, shape) = if step.region_penalty.is_some() {
        let shape = step.level.expect("region penalty level");
        (shape, shape)
    } else if let Some((base, _, _)) = virtual_rooms::display(step.stage).or_else(|| river::display(step.stage)) {
        (base, river::shape_level(step.stage, base, step.context))
    } else {
        return;
    };
    let reading = crate::profile::measure("replaced_reading", || {
        replay(
            board,
            options,
            answer,
            step,
            recent,
            (*budget).min(STEP_WORK),
        )
    });
    *budget = budget.saturating_sub(reading.work);
    step.replaced_reading = Some(reading);
    step.level = Some(if reading.reached {
        shape.max(base).max(reading.level.saturating_sub(1))
    } else {
        shape
    });
}

fn replay(
    board: &Board,
    options: Options,
    answer: &AnswerModel,
    target: &Move,
    recent: &super::Colours,
    work: u64,
) -> Reading {
    if work == 0 {
        return Reading {
            level: MAX_READING,
            reached: false,
            work: 0,
        };
    }
    let mut old = Driver::new(
        board,
        Options {
            budget: Some(work),
            move_budget: None,
            region_penalty: super::RegionOptions::Off,
            ..options
        },
    );
    old.recent.clone_from(recent);
    let mut state = answer.clone();
    let mut level = 1;
    for index in 1..=REPLAY_MOVES {
        old.work.start_move(index);
        let Ok(Some(step)) = old.select(&state, HX) else {
            break;
        };
        if old.work.first_cut.is_some() {
            break;
        }
        let step_level = step.rated_technique(board).0;
        level = level.max(step_level.min(MAX_READING));
        if step.cells.iter().any(|cell| target.cells.contains(cell)) {
            return Reading {
                level,
                reached: true,
                work: old.work.total,
            };
        }
        if level == MAX_READING || step.apply(&mut state).is_err() {
            break;
        }
        old.recent = step.cells;
    }
    Reading {
        level: MAX_READING,
        reached: false,
        work: old.work.total,
    }
}

#[cfg(test)]
mod tests {
    use super::super::Seed;
    use super::*;
    use crate::answer_model::CellState::White;

    #[test]
    fn replay_distinguishes_a_reached_cell_from_a_cutoff_or_missing_clue() {
        let options = crate::rating::human_options();
        for clue in [Some(0), None] {
            let board = Board::new(3, 2, vec![false; 4], vec![false; 3], vec![clue]).unwrap();
            let answer = AnswerModel::new(&board);
            let step = river::Context {
                length: 2,
                ..river::Context::default()
            }
            .attach(Move::new(
                river::TRANSVERSE,
                2,
                Seed::Cell(2),
                vec![(0, White)],
            ));
            let reading = replay(&board, options, &answer, &step, &Vec::new(), STEP_WORK);
            assert_eq!(reading.reached, clue.is_some());
            assert_eq!(reading.level, if clue.is_some() { 1 } else { MAX_READING });
            let cutoff = replay(&board, options, &answer, &step, &Vec::new(), 0);
            assert_eq!(
                cutoff,
                Reading {
                    level: MAX_READING,
                    reached: false,
                    work: 0
                }
            );
            let mut move_at_cutoff = step.clone();
            assign(
                &board,
                options,
                &answer,
                &mut move_at_cutoff,
                &Vec::new(),
                &mut 0,
            );
            assert_eq!(move_at_cutoff.level, Some(4));
            assert!(answer.is_unknown(0));
        }
    }
}
