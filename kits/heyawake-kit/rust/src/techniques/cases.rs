//! 場合分け(段階 6・7)。「どっちにしても作戦」の一般形。
//!
//! へやわけでは「この中のどれかは必ず成り立つ」という小さな選択肢がよく現れる。
//!
//! - **部屋の置き方**が 2〜数通りに絞れている(n in 2×n の市松 2 通りなど)
//! - **3 連続禁の窓**に黒を置けるマスが 2〜3 個しか残っていない(渡り廊下)
//!
//! 選択肢を 1 つずつ置いて基本手筋で進め、**どれを選んでも同じ色になるマス**を確定する。
//! 破綻した選択肢は数えない。腹の白・足下の白・端の肩の白・重隅定理・城壁・Y の字定理・
//! 渡り廊下・数字系どっちにしても・押し出しの 1 は、名前ごとに実装しなくてもこの形で出る。
//!
//! 1 マスを黒か白に仮定する仮置き(単純仮定)と違い、盤面に現れている選択肢だけを
//! 場合分けの種にする。

use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::reasons::{ROOM_CASES, ROOM_SWEEP, WINDOW_CASES};
use crate::solution::validate_solution;
use crate::status::Status;
use crate::techniques::black_adjacent::black_adjacent;
use crate::techniques::clue::clue;
use crate::techniques::cut_white::cut_white;
use crate::techniques::room_patterns::{inner, quick, room_patterns_quick, CaseRooms, Listing};
use crate::techniques::three_in_line::three_in_line;

/// 置き方を並べるときの探索ノード数の上限。
const LIST_BUDGET: usize = 5_000;
/// 置き方の総当たりで見る置き方の数は、盤面が広いほど絞る(置き方 1 つごとに盤面全体を
/// 進めるので、手間は 置き方の数 × マス数 に比例する)。上限は `tuning` にある。
const SWEEP_MIN: usize = 50;

type Technique = fn(&mut AnswerMethods<'_>) -> Status;

/// 同じ問題でも、探索の予算や行の列挙の有無が違う呼び出しは混ぜない。
#[derive(Default)]
pub(crate) struct CaseCache {
    pub(crate) outside: CaseRooms,
    quick: CaseRooms,
    inner: CaseRooms,
}

/// 場合分け・仮置きの中で回す基本手筋。
pub const BASIC: [Technique; 5] = [
    clue,
    black_adjacent,
    three_in_line,
    cut_white,
    room_patterns_quick,
];

/// 基本手筋を、進まなくなるか破綻するまで回す。
pub fn settle(board: &Board, answer: &mut AnswerModel) -> Status {
    settle_with(board, answer, false, &mut CaseCache::default())
}

/// 大部屋の置き方と部屋の外への結論まで回す版。
pub fn settle_deep(board: &Board, answer: &mut AnswerModel) -> Status {
    settle_with(board, answer, true, &mut CaseCache::default())
}

/// `deep` なら大部屋の置き方と部屋の外への結論も見る。総当たりの中で、隣の大部屋が
/// 詰むのを拾う。
fn settle_with(
    board: &Board,
    answer: &mut AnswerModel,
    deep: bool,
    cache: &mut CaseCache,
) -> Status {
    loop {
        if answer.is_complete() {
            return if validate_solution(board, answer).is_empty() {
                Status::Stopped
            } else {
                Status::Broken
            };
        }
        let mut advanced = false;
        for technique in [clue as Technique, black_adjacent] {
            let mut methods = AnswerMethods::new(board, answer, None);
            match technique(&mut methods) {
                Status::Broken => return Status::Broken,
                Status::Advanced => advanced = true,
                Status::Stopped => {}
            }
        }
        let mut methods = AnswerMethods::new(board, answer, None);
        let windows = three_in_line(&mut methods);
        if windows == Status::Broken {
            return Status::Broken;
        }
        advanced |= windows == Status::Advanced;
        // 黒の隣がすべて白のときだけ、次の部屋探索と分断禁の判定を共用できる。
        let by_earth = windows == Status::Stopped && board.cols > 1 && board.rows > 1;
        if !by_earth {
            match cut_white(&mut methods) {
                Status::Broken => return Status::Broken,
                Status::Advanced => advanced = true,
                Status::Stopped => {}
            }
        }
        match quick(&mut methods, Some(&mut cache.quick), by_earth) {
            Status::Broken => return Status::Broken,
            Status::Advanced => advanced = true,
            Status::Stopped => {}
        }
        if !advanced && deep && answer.unknown_count() > 0 {
            let mut methods = AnswerMethods::new(board, answer, None);
            match inner(&mut methods, Some(&mut cache.inner)) {
                Status::Broken => return Status::Broken,
                Status::Advanced => advanced = true,
                Status::Stopped => {}
            }
        }
        if !advanced {
            return Status::Stopped;
        }
    }
}

/// 選択肢のどれかは必ず成り立つとき、生き残った選択肢すべてで同じ色になるマス。
/// 全部の選択肢が破綻したら `Err`。
fn common_with(
    board: &Board,
    answer: &AnswerModel,
    cases: &[Vec<(usize, CellState)>],
    deep: bool,
    cache: &mut CaseCache,
) -> Result<Vec<(usize, CellState)>, ()> {
    let mut shared: Option<Vec<CellState>> = None;
    for at in scattered(cases.len(), deep) {
        let case = &cases[at];
        let mut trial = answer.clone_for_trial();
        if case
            .iter()
            .any(|&(index, state)| trial.set(index, state).is_err())
        {
            continue;
        }
        if settle_with(board, &mut trial, deep, cache) == Status::Broken {
            continue;
        }
        match &mut shared {
            None => shared = Some(trial.cells().to_vec()),
            Some(cells) => {
                for (cell, &other) in cells.iter_mut().zip(trial.cells()) {
                    if *cell != other {
                        *cell = CellState::Unknown;
                    }
                }
            }
        }
        // 共通部分がもう空なら、残りの選択肢を見ても確定は出ない。
        if let Some(cells) = &shared {
            let any = (0..board.cell_count())
                .any(|index| answer.is_unknown(index) && cells[index] != CellState::Unknown);
            if !any {
                return Ok(Vec::new());
            }
        }
    }
    let Some(cells) = shared else {
        return Err(());
    };
    Ok((0..board.cell_count())
        .filter(|&index| answer.is_unknown(index) && cells[index] != CellState::Unknown)
        .map(|index| (index, cells[index]))
        .collect())
}

/// 0..n を、隣り合う番号が離れるように並べ替える。
///
/// 置き方は探索の順に並んでいて、隣どうしはよく似ている。似たものから見ていくと
/// 共通部分がなかなか減らず、確定が出ない部屋でも最後まで調べることになる。
fn scattered(n: usize, scatter: bool) -> impl Iterator<Item = usize> {
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    // 黄金比に近い歩幅で、n と互いに素なもの。
    let mut step = if scatter && n > 2 { n * 618 / 1000 } else { 1 };
    while step > 1 && gcd(step, n) != 1 {
        step -= 1;
    }
    let step = step.max(1);
    (0..n).map(move |i| i * step % n)
}

fn write(
    answer: &mut AnswerMethods<'_>,
    decided: Vec<(usize, CellState)>,
    reason: &'static str,
) -> Status {
    let mut result = Status::Stopped;
    for (index, state) in decided {
        result = merge_status(result, answer.set(index, state, reason));
        if result == Status::Broken {
            return result;
        }
    }
    result
}

/// 部屋の置き方での場合分け。確定の出た最初の部屋で戻る(安い手筋を先に回し直すため)。
pub fn room_cases(answer: &mut AnswerMethods<'_>) -> Status {
    room_cases_cached(answer, &mut CaseCache::default())
}

pub(crate) fn room_cases_cached(answer: &mut AnswerMethods<'_>, cache: &mut CaseCache) -> Status {
    let board = answer.board;
    let mut seeds: Vec<Vec<Vec<(usize, CellState)>>> = Vec::new();
    let Ok(mut listing) = Listing::new(board, answer.answer) else {
        return Status::Broken;
    };
    for (room_id, want) in board.clue_rooms() {
        match listing.patterns(room_id, want, crate::tuning::room_cases(), LIST_BUDGET) {
            Err(()) => return Status::Broken,
            Ok(Some(patterns)) if patterns.len() >= 2 => seeds.push(patterns),
            Ok(_) => {}
        }
    }
    // 選択肢の少ない部屋から。
    seeds.sort_by_key(|patterns| patterns.len());
    for cases in seeds {
        match common_with(board, answer.answer, &cases, false, cache) {
            Err(()) => return Status::Broken,
            Ok(decided) if !decided.is_empty() => return write(answer, decided, ROOM_CASES),
            Ok(_) => {}
        }
    }
    Status::Stopped
}

/// 部屋の置き方の総当たり(段階 9)。
///
/// 数字が詰め込みの上限に近い大部屋は、置き方が数十〜数千通りに絞れている。置き方を
/// 1 つずつ盤面に置いて基本手筋で進め、破綻しないものだけを残して共通部分を取る。
/// 部屋単体では決まらず、隣の部屋・窓・黒の連なりとの噛み合わせで決まる大部屋
/// (限界線の攻防)がここで出る。
pub fn room_sweep(answer: &mut AnswerMethods<'_>) -> Status {
    room_sweep_cached(answer, &mut CaseCache::default())
}

pub(crate) fn room_sweep_cached(answer: &mut AnswerMethods<'_>, cache: &mut CaseCache) -> Status {
    let board = answer.board;
    let limit = (crate::tuning::sweep_work() / board.cell_count())
        .clamp(SWEEP_MIN, crate::tuning::sweep_max());
    let mut seeds: Vec<Vec<Vec<(usize, CellState)>>> = Vec::new();
    let Ok(mut listing) = Listing::new(board, answer.answer) else {
        return Status::Broken;
    };
    for (room_id, want) in board.clue_rooms() {
        match listing.patterns(room_id, want, limit, limit * 200) {
            Err(()) => return Status::Broken,
            Ok(Some(patterns)) if patterns.len() > crate::tuning::room_cases() => {
                seeds.push(patterns)
            }
            Ok(_) => {}
        }
    }
    seeds.sort_by_key(|patterns| patterns.len());
    for cases in seeds {
        match common_with(
            board,
            answer.answer,
            &cases,
            crate::tuning::sweep_deep() > 0,
            cache,
        ) {
            Err(()) => return Status::Broken,
            Ok(decided) if !decided.is_empty() => return write(answer, decided, ROOM_SWEEP),
            Ok(_) => {}
        }
    }
    Status::Stopped
}

/// 3 連続禁の窓での場合分け。
pub fn window_cases(answer: &mut AnswerMethods<'_>) -> Status {
    window_cases_cached(answer, &mut CaseCache::default())
}

pub(crate) fn window_cases_cached(answer: &mut AnswerMethods<'_>, cache: &mut CaseCache) -> Status {
    let board = answer.board;
    for window in board.windows() {
        if window.iter().any(|&index| answer.answer.is_black(index)) {
            continue;
        }
        let open: Vec<usize> = window
            .iter()
            .copied()
            .filter(|&index| answer.answer.is_unknown(index))
            .collect();
        if open.len() < 2 || open.len() > crate::tuning::window_cases() {
            continue;
        }
        let cases: Vec<Vec<(usize, CellState)>> = open
            .iter()
            .map(|&index| vec![(index, CellState::Black)])
            .collect();
        match common_with(board, answer.answer, &cases, false, cache) {
            Err(()) => return Status::Broken,
            Ok(decided) if !decided.is_empty() => return write(answer, decided, WINDOW_CASES),
            Ok(_) => {}
        }
    }
    Status::Stopped
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 腹の白: 中空の 3 in 2×3 は市松の 2 通りで、長辺の中央の外(腹)はどちらでも白。
    #[test]
    fn the_belly_of_a_checkerboard_room_is_white() {
        // 7×6。中央に 3 in 2×3 (x=2..4, y=2..3)。残りは 1 部屋。
        let inside = |x: i32, y: i32| (2..=4).contains(&x) && (2..=3).contains(&y);
        let (cols, rows) = (7, 6);
        let mut vertical = Vec::new();
        for y in 0..rows {
            for x in 0..cols - 1 {
                vertical.push(inside(x, y) != inside(x + 1, y));
            }
        }
        let mut horizontal = Vec::new();
        for y in 0..rows - 1 {
            for x in 0..cols {
                horizontal.push(inside(x, y) != inside(x, y + 1));
            }
        }
        let board = Board::new(cols, rows, vertical, horizontal, vec![None, Some(3)]).unwrap();
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_cases(&mut methods), Status::Advanced);
        assert!(model.is_white(board.index(3, 1)) && model.is_white(board.index(3, 4)));
        assert!(model.is_unknown(board.index(2, 1)));
    }

    /// 渡り廊下(直接型): 廊下の白の両脇はどちらかが黒。どちらが黒でも、既にある黒と
    /// 合わせて外周から外周へのナナメの壁を閉じてしまうマスは白。
    #[test]
    fn a_cell_cut_by_either_window_choice_is_white() {
        // 5×5。(2,0)〜(2,2) が廊下、残りは 1 部屋。廊下の上下 (2,0)・(2,2) と左下
        // (0,4) が黒。廊下の中央 (2,1) は白なので、両脇 (1,1)・(3,1) のどちらかが黒で、
        // どちらでも (2,0)−脇−(2,2) が外周からつながる。(1,3) を黒にすると (0,4) まで
        // 壁が通る。
        let inside = |x: i32, y: i32| x == 2 && y <= 2;
        let mut vertical = Vec::new();
        for y in 0..5 {
            for x in 0..4 {
                vertical.push(inside(x, y) != inside(x + 1, y));
            }
        }
        let mut horizontal = Vec::new();
        for y in 0..4 {
            for x in 0..5 {
                horizontal.push(inside(x, y) != inside(x, y + 1));
            }
        }
        let board = Board::new(5, 5, vertical, horizontal, vec![None, None]).unwrap();
        let mut model = AnswerModel::new(&board);
        for (x, y) in [(2, 0), (2, 2), (0, 4)] {
            model.set(board.index(x, y), CellState::Black).unwrap();
        }
        model.set(board.index(2, 1), CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(window_cases(&mut methods), Status::Advanced);
        assert!(model.is_white(board.index(1, 3)));
    }
}
