//! 同じ局面の段階 8 の結論を、部屋の充填の手として使う。
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::reasons::{ROOM_PENALTY_BLACK, ROOM_PENALTY_WHITE};
use crate::techniques::room_patterns::Listing;

use super::{json_string, Move, Probe, Seed};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaximumSlack {
    Zero,
    One,
    All,
}

impl MaximumSlack {
    fn limit(self) -> i64 {
        match self {
            Self::Zero => 0,
            Self::One => 1,
            Self::All => i64::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaximumPosition {
    Early,
    Late,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RoomState {
    unknown: usize,
    needed: usize,
    slack: i64,
}

impl RoomState {
    pub(super) fn json(&self) -> String {
        format!(
            "{{\"unknown\":{},\"needed\":{},\"tau\":{}}}",
            self.unknown, self.needed, self.slack,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    state: RoomState,
    decided: usize,
    reasons: Vec<&'static str>,
}

impl Proof {
    pub(super) fn tau(&self) -> i64 {
        self.state.slack
    }

    pub(super) fn json(&self) -> String {
        let name = if self.state.slack == 0 {
            "大部屋の最大充填"
        } else {
            "余裕値の勘定(大部屋)"
        };
        let placements = if self.decided == self.state.unknown {
            "1"
        } else {
            "null"
        };
        let reasons = self
            .reasons
            .iter()
            .map(|reason| json_string(reason))
            .collect::<Vec<_>>();
        format!(
            ",\"hm\":{{\"name\":{},\"room_state\":{},\"decided\":{},\"placements\":{placements},\"reasons\":[{}]}}",
            json_string(name), self.state.json(), self.decided, reasons.join(","),
        )
    }
}

pub(super) fn next(
    board: &Board,
    answer: &AnswerModel,
    clues: &[(usize, i32)],
    slack: MaximumSlack,
    stage: usize,
) -> Probe {
    if !crate::work::spend((2 * board.cell_count() + 18 * clues.len() + 32) as u64) {
        return Ok(None);
    }
    let min = crate::tuning::rows_min();
    let mut eligible = clues
        .iter()
        .filter(|&&(room, _)| {
            board
                .room(room)
                .cells
                .iter()
                .filter(|&&cell| answer.is_unknown(cell))
                .take(min)
                .count()
                == min
        })
        .peekable();
    if eligible.peek().is_none() {
        return Ok(None);
    }
    let mut listing = Listing::new(board, answer)?;
    for &(room, _) in eligible {
        if crate::work::cut() {
            return Ok(None);
        }
        let Some((tau, unknown, needed, cells)) = listing.maximum_filling(room, slack.limit())?
        else {
            continue;
        };
        let mut reasons = Vec::new();
        for (colour, reason) in [
            (CellState::Black, ROOM_PENALTY_BLACK),
            (CellState::White, ROOM_PENALTY_WHITE),
        ] {
            if cells.iter().any(|&(_, state)| state == colour) {
                reasons.push(reason);
            }
        }
        let decided = cells.len();
        let mut step = Move::new(stage, decided, Seed::Room(room), cells);
        step.maximum = Some(Proof {
            state: RoomState {
                unknown,
                needed,
                slack: tau,
            },
            decided,
            reasons,
        });
        return Ok(Some(step));
    }
    Ok(None)
}
