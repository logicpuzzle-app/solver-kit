use crate::answer_methods::Recorder;
use crate::answer_model::AnswerModel;
use crate::board::Board;
use crate::reasons::{BAND, LINKED_BANDS, WHOLE_BOARD};
use crate::techniques::{packing, room_patterns::Listing};

use super::{json_string, Seed};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Detail {
    display: String,
    room_slack: Option<i64>,
    board_slack: Option<i64>,
    placements: Option<usize>,
    widths: Vec<usize>,
}

impl Detail {
    pub fn new(
        board: &Board,
        answer: &AnswerModel,
        seed: Seed,
        level: u8,
        reason: &str,
        recorder: Option<&Recorder>,
    ) -> Self {
        let mut detail = Self {
            display: String::new(),
            room_slack: None,
            board_slack: None,
            placements: recorder
                .and_then(|r| r.case_steps.first())
                .map(|step| step.option_count()),
            widths: recorder.map_or_else(Vec::new, |r| r.borrow_band_widths.clone()),
        };
        if matches!(level, 5 | 8 | 9 | 10) {
            detail.board_slack = packing::slack(board, answer);
            if let Seed::Room(room) = seed {
                let clue = board.room(room).clue.unwrap();
                let empty = AnswerModel::new(board);
                detail.room_slack = Listing::new(board, &empty)
                    .ok()
                    .and_then(|mut listing| listing.black_capacity(room).ok().flatten())
                    .map(|limit| limit as i64 - i64::from(clue));
            }
        }
        let description = match (level, reason) {
            (5 | 8 | 9 | 10, _)
                if detail.room_slack.is_some_and(|n| n <= 3)
                    || detail.board_slack.is_some_and(|n| n <= 10) =>
            {
                detail.display = "余裕値の勘定".to_owned();
                return detail;
            }
            (_, WHOLE_BOARD) => "全盤の列挙".to_owned(),
            (_, BAND) => format!("幅 {} の帯の列挙", detail.widths[0]),
            (_, LINKED_BANDS) => {
                let widths: Vec<_> = detail.widths.iter().map(usize::to_string).collect();
                format!("幅 {} の帯の列挙と照合", widths.join("・"))
            }
            (8, _) => "行の列挙".to_owned(),
            (9, _) => detail.placements.map_or_else(
                || "部屋の置き方の総当たり".to_owned(),
                |n| format!("置き方 {n} 通りの総当たり"),
            ),
            (10, _) => "盤面の格子点の勘定".to_owned(),
            (2 | 5, _) => "部屋の置き方の探索".to_owned(),
            (6, _) => "部屋の置き方の場合分け".to_owned(),
            (7, _) => "窓の黒の位置の場合分け".to_owned(),
            (_, reason) => reason.to_owned(),
        };
        detail.display = format!("機械読み({description})");
        detail
    }

    pub fn json(&self) -> String {
        let number =
            |value: Option<i64>| value.map_or_else(|| "null".to_owned(), |n| n.to_string());
        let widths: Vec<_> = self.widths.iter().map(usize::to_string).collect();
        format!(
            ",\"display\":{},\"room_slack\":{},\"board_slack\":{},\"placements\":{},\"band_widths\":[{}]",
            json_string(&self.display),
            number(self.room_slack),
            number(self.board_slack),
            number(self.placements.map(|n| n as i64)),
            widths.join(","),
        )
    }
}
