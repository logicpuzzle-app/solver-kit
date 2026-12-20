//! 調査用。仮置きで出た確定が「どの強さの伝播で破綻するか」を標準エラーに書き出す。
//! `HW_TRACE_TRIAL=1` のときだけ働く。手筋を取り出すための材料で、解き方は変えない。

use crate::answer_methods::AnswerMethods;
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::status::Status;
use crate::techniques::black_adjacent::black_adjacent;
use crate::techniques::clue::clue;
use crate::techniques::cut_white::cut_white;
use crate::techniques::cases::{room_cases, room_sweep, window_cases};
use crate::techniques::room_patterns::{room_outside, room_patterns_quick};
use crate::techniques::three_in_line::three_in_line;

type Technique = fn(&mut AnswerMethods<'_>) -> Status;

pub fn enabled() -> bool {
    crate::tuning::trace_trial() > 0
}

const NAMED: [(&str, Technique); 5] = [
    ("clue", clue),
    ("black_adjacent", black_adjacent),
    ("three_in_line", three_in_line),
    ("cut_white", cut_white),
    ("room_small", room_patterns_quick),
];

/// 伝播して、破綻させた手筋の名前を返す。破綻しなければ `None`。
fn probe(board: &Board, answer: &mut AnswerModel, level: usize) -> Option<&'static str> {
    let basic = if level == 0 { 4 } else { 5 };
    loop {
        let before = answer.unknown_count();
        for (name, technique) in &NAMED[..basic] {
            let mut methods = AnswerMethods::new(board, answer, None);
            if technique(&mut methods) == Status::Broken {
                return Some(name);
            }
        }
        if answer.unknown_count() != before {
            continue;
        }
        if answer.unknown_count() == 0 {
            return None;
        }
        // 基本手筋が止まったときだけ、強い手筋を弱い順に 1 つ回す。
        let extra: [(usize, &'static str, Technique); 4] = [
            (2, "room_outside", room_outside),
            (3, "room_cases", room_cases),
            (3, "window_cases", window_cases),
            (4, "room_sweep", room_sweep),
        ];
        let mut advanced = false;
        for (from, name, technique) in extra {
            if level < from {
                break;
            }
            let mut methods = AnswerMethods::new(board, answer, None);
            match technique(&mut methods) {
                Status::Broken => return Some(name),
                Status::Advanced => {
                    advanced = true;
                    break;
                }
                Status::Stopped => {}
            }
        }
        if advanced {
            continue;
        }
        return None;
    }
}

/// `index` を `assumed` にすると破綻する、という確定を分類して 1 行書く。
pub fn contradiction(board: &Board, base: &AnswerModel, index: usize, assumed: CellState) {
    let (x, y) = board.position(index);
    let colour = if assumed == CellState::Black { "B" } else { "W" };
    let room = board.room(board.room_id(index));
    let own_unknown = room
        .cells
        .iter()
        .filter(|&&cell| base.is_unknown(cell))
        .count();
    let own_clue = room
        .clue
        .filter(|&clue| clue >= 0)
        .map_or("-".to_string(), |clue| clue.to_string());
    // 仮定したマスの隣にある、数字つき部屋の未確定マス数の最大(腹の白の型かどうか)。
    let beside = board
        .neighbours(index)
        .iter()
        .filter(|&&next| board.room_id(next) != board.room_id(index))
        .filter_map(|&next| {
            let other = board.room(board.room_id(next));
            other.clue.filter(|&clue| clue >= 0).map(|_| {
                other
                    .cells
                    .iter()
                    .filter(|&&cell| base.is_unknown(cell))
                    .count()
            })
        })
        .max()
        .unwrap_or(0);
    for level in 0..5 {
        let mut trial = base.clone_for_trial();
        if trial.set(index, assumed).is_err() {
            return;
        }
        let Some(breaker) = probe(board, &mut trial, level) else {
            continue;
        };
        let mut chain = 0;
        let mut span = 0;
        let mut rooms: Vec<usize> = Vec::new();
        for cell in 0..board.cell_count() {
            if cell != index && base.is_unknown(cell) && !trial.is_unknown(cell) {
                chain += 1;
                let (cx, cy) = board.position(cell);
                span = span.max((cx - x).abs().max((cy - y).abs()));
                rooms.push(board.room_id(cell));
            }
        }
        rooms.sort_unstable();
        rooms.dedup();
        eprintln!(
            "TRIAL\tC\t{x},{y}\t{colour}\tL{level}\t{breaker}\tchain={chain}\tspan={span}\trooms={}\town={own_clue}/{own_unknown}\tbeside={beside}\tleft={}",
            rooms.len(),
            base.unknown_count()
        );
        return;
    }
    eprintln!(
        "TRIAL\tC\t{x},{y}\t{colour}\tL5\tnested\tchain=0\tspan=0\trooms=0\town={own_clue}/{own_unknown}\tbeside={beside}\tleft={}",
        base.unknown_count()
    );
}

pub fn agreement(board: &Board, base: &AnswerModel, index: usize, decided: usize) {
    let (x, y) = board.position(index);
    eprintln!(
        "TRIAL\tA\t{x},{y}\t-\t-\tagree\tdecided={decided}\tleft={}",
        base.unknown_count()
    );
}
