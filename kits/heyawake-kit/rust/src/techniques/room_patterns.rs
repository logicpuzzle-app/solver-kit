//! 部屋の黒配置(段階 2 の小部屋、段階 5 の大部屋と部屋の外への結論、
//! 段階 8 のペナルティの勘定)。
//!
//! 数字のある部屋について、いまの盤面と両立する置き方を探し、どの置き方でも同じに
//! なるマスを確定させる。飛び石定理・3×3 クロス・起爆・砲台・天地開闢・方向転換機・
//! 寸断の黒・サソリの 4・四方固め・かたつむり定理などの「部屋の中が決まる」手筋は、
//! 名前ごとに実装しなくてもここから出る。
//!
//! 置き方として数えるのは次を全部満たすものだけ:
//!
//! - 黒がタテヨコに並ばない(部屋の外の確定黒とも)
//! - 黒のナナメ連なりが閉じない(ループ・二重アース。[`Earth`] で盤面全体を見る)
//! - 部屋の外側がもう白で埋まった 3 連続禁の窓に、黒が 1 つは入る
//!
//! どの条件も真の解を落とさないので、共通部分の確定は健全。
//!
//! ## 詰め込みの上界(格子点の勘定)
//!
//! 黒マスは四隅の格子点を使う。黒の連なりに閉路がないということは、「黒マスと格子点」を
//! 結んだ図が森だということで、森では 辺の数 = 点の数 − 成分の数。黒 1 マスが新しく
//! 使う格子点は、内側のマスで 3、辺のマスで 2、角のマスで 1 ぶんと数えられ、その合計は
//! 「使える格子点の数 − 1」を超えられない(外周は全体で 1 点、確定黒でつながった格子点も
//! まとめて 1 点)。中空の n×m に入る黒が ((n+1)(m+1)−1)/3 までなのはこの勘定で、
//! 21 in 7×7 が 1 通りに決まる(打ち上げ花火 21)のは 64 個の格子点を使い切るから。
//! 探索の枝刈りに使うので、詰まった大部屋ほど早く決まる。
//! 辺・角の安いマスは隣どうしを組にして「組には黒が 1 つまで」と数える(外周沿いの黒は
//! 1 つおき)。余りの少ない大部屋は、置き方を探す前に行ごとの部分列挙([`rows`])で調べる。
//!
//! 置き方は全部を並べない。マスごとに「黒になる置き方」「白になる置き方」が 1 つずつ
//! 見つかれば十分なので、見つかった置き方 1 つで部屋じゅうのマスに印を付け、印の
//! 付かなかったマスだけを、そのマスの色を決め打ちして探し直す。置き方が何万通りある
//! 大部屋でも、確定の出ない部屋は数回の探索で終わる。

use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::earth::Earth;
use crate::reasons::{
    ROOM_ALL_BLACK, ROOM_ALL_WHITE, ROOM_LARGE_BLACK, ROOM_LARGE_WHITE, ROOM_OUTSIDE_BLACK,
    ROOM_OUTSIDE_WHITE, ROOM_PENALTY_BLACK, ROOM_PENALTY_WHITE,
};
use crate::status::Status;

mod memo;
mod penalty;
pub(crate) use penalty::{penalty_rooms, RoomLedger};
mod rows;
pub(crate) mod u23;
pub(crate) use memo::CaseRooms;

/// 検証用: 使い回しの回数と、探索し直した結果と食い違った回数。
#[cfg(feature = "shadow")]
pub fn shadow_counts() -> (usize, usize) {
    memo::shadow::counts()
}

/// 探索の広さ。小部屋と大部屋で段階を分け、仮置きの中では小さい方だけを回す。
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// 未確定マスがこれより多い部屋は見ない。
    pub max_cells: usize,
    /// 未確定マスがこれ以下の部屋は見ない(下の段階が済ませている)。
    pub min_cells: usize,
    /// 1 回の探索(置き方を 1 つ探す)の上限ノード数。超えたらそのマスは保留。
    pub per_search: usize,
    /// 1 部屋ぶんの合計の上限ノード数。
    pub per_room: usize,
    /// 置き方をこの数まで数え上げてみる。数えきれたら共通部分がそのまま答え。
    /// 置き方の少ない(詰め込みの上限に近い)部屋は、マスごとに証人を探すより
    /// 全部並べるほうがずっと安い。0 なら数え上げない。
    pub listing: usize,
    /// 部屋のすぐ外のマスも決める(どの置き方でも黒の隣になるマスは白、など)。
    pub outside: bool,
    /// 詰まった大部屋を、行ごとの部分列挙(ペナルティの勘定)で先に調べる。
    /// 0 は調べない、1 は手間を抑えて(仮置き・場合分けの内側)、2 はしっかり、
    /// 3 は列挙だけ(探索はしない)。
    pub rows: u8,
}

/// 段階 2。目で数えられる大きさの部屋。
pub const SMALL: Reach = Reach {
    max_cells: 9,
    min_cells: 0,
    per_search: 2_000,
    per_room: 20_000,
    listing: 16,
    outside: false,
    rows: 0,
};

/// 大部屋の中だけを見る探索(分割充填法にあたる)。段階としては `room_outside` が
/// 同じ探索を含むので、はしごには入れていない。テストで使う。
pub const LARGE: Reach = Reach {
    max_cells: usize::MAX,
    min_cells: 9,
    per_search: 20_000,
    per_room: 200_000,
    listing: 128,
    outside: false,
    rows: 0,
};

pub fn room_patterns(answer: &mut AnswerMethods<'_>) -> Status {
    apply(answer, SMALL, ROOM_ALL_BLACK, ROOM_ALL_WHITE)
}

pub fn large_rooms(answer: &mut AnswerMethods<'_>) -> Status {
    apply(answer, LARGE, ROOM_LARGE_BLACK, ROOM_LARGE_WHITE)
}

/// 段階 8。詰め込みの上限に近い大部屋を、行ごとの部分列挙(ペナルティの勘定)で決める。
/// 置き方の探索(段階 5)では予算が尽きる、盤面いっぱいの大部屋が対象。
///
/// 格子点の余り(MX 値でいうペナルティの残り)が少ない部屋だけを見る。置き方の全体は
/// 並べず、1 行ずつ「黒の並び・黒の数・つながり方」ごとの状態だけを持って進むので、
/// 置き方が何万通りある部屋でも、盤面いっぱいの 1 部屋でも調べられる([`rows`])。
pub fn room_rows(answer: &mut AnswerMethods<'_>) -> Status {
    apply(answer, ROWS, ROOM_PENALTY_BLACK, ROOM_PENALTY_WHITE)
}

pub const ROWS: Reach = Reach {
    max_cells: usize::MAX,
    min_cells: 0,
    per_search: 0,
    per_room: 0,
    listing: 0,
    outside: false,
    rows: 3,
};

/// 段階 5。大部屋の中と、部屋のすぐ外のマスを、部屋の置き方から決める。
///
/// - どの置き方でも黒の隣になる外のマスは白(腹の白・足下の白・端の肩の白)
/// - そこが白だと部屋の置き方がなくなる外のマスは黒(窓の黒を部屋の外に押し出す形)
///
/// 部屋の大きさは問わない。外のマスを黒・白と決め打ちして置き方を 1 つ探すだけなので、
/// 置き方を並べて場合分けするより安い。
pub fn room_outside(answer: &mut AnswerMethods<'_>) -> Status {
    apply(answer, OUTSIDE, ROOM_LARGE_BLACK, ROOM_LARGE_WHITE)
}

pub(crate) fn outside_cached(answer: &mut AnswerMethods<'_>, cache: &mut CaseRooms) -> Status {
    apply_cached(
        answer,
        OUTSIDE,
        ROOM_LARGE_BLACK,
        ROOM_LARGE_WHITE,
        Some(cache),
        false,
    )
}

/// 仮置き・場合分けの内側で回すぶん。行ごとの列挙は手間を抑える。
pub fn room_outside_inner(answer: &mut AnswerMethods<'_>) -> Status {
    inner(answer, None)
}

pub(super) fn inner(answer: &mut AnswerMethods<'_>, cache: Option<&mut CaseRooms>) -> Status {
    let reach = Reach {
        rows: crate::tuning::inner_rows() as u8,
        ..OUTSIDE
    };
    apply_cached(
        answer,
        reach,
        ROOM_LARGE_BLACK,
        ROOM_LARGE_WHITE,
        cache,
        false,
    )
}

pub const OUTSIDE: Reach = Reach {
    max_cells: usize::MAX,
    min_cells: 0,
    per_search: 20_000,
    per_room: 200_000,
    listing: 128,
    outside: true,
    rows: 0,
};

/// 仮置きの中で、基本手筋が止まったときだけ回す大部屋ぶん。
pub fn large_rooms_in_trial(answer: &mut AnswerMethods<'_>) -> Status {
    let reach = Reach {
        max_cells: usize::MAX,
        min_cells: crate::tuning::quick_cells(),
        per_search: crate::tuning::trial_search(),
        per_room: crate::tuning::trial_room(),
        listing: crate::tuning::trial_listing(),
        outside: crate::tuning::quick_outside() > 0,
        rows: crate::tuning::trial_rows() as u8,
    };
    apply(answer, reach, ROOM_ALL_BLACK, ROOM_ALL_WHITE)
}

pub fn room_patterns_quick(answer: &mut AnswerMethods<'_>) -> Status {
    quick(answer, None, false)
}

pub(super) fn quick(
    answer: &mut AnswerMethods<'_>,
    cache: Option<&mut CaseRooms>,
    cut: bool,
) -> Status {
    let reach = Reach {
        max_cells: crate::tuning::quick_cells(),
        min_cells: 0,
        per_search: crate::tuning::quick_search(),
        per_room: crate::tuning::quick_room(),
        listing: crate::tuning::quick_listing(),
        outside: crate::tuning::quick_outside() > 0,
        rows: 0,
    };
    apply_cached(answer, reach, ROOM_ALL_BLACK, ROOM_ALL_WHITE, cache, cut)
}

fn apply(
    answer: &mut AnswerMethods<'_>,
    reach: Reach,
    black_reason: &'static str,
    white_reason: &'static str,
) -> Status {
    apply_cached(answer, reach, black_reason, white_reason, None, false)
}

fn apply_cached(
    answer: &mut AnswerMethods<'_>,
    reach: Reach,
    black_reason: &'static str,
    white_reason: &'static str,
    mut cache: Option<&mut CaseRooms>,
    cut: bool,
) -> Status {
    let board = answer.board;
    if !crate::work::spend((7 * board.cell_count()) as u64) {
        return Status::Stopped;
    }
    let Some(mut earth) = Earth::build(board, answer.answer) else {
        return Status::Broken;
    };
    let mut black: Vec<bool> = (0..board.cell_count())
        .map(|index| answer.answer.is_black(index))
        .collect();
    let mut result = Status::Stopped;
    if cut {
        // 縦横とも 2 以上なら、マスを 1 個抜いた長方形はつながっている。
        // 従ってそのマスを黒にして分かれる各部分は既存の黒に接し、そこには
        // 既に隣接禁で確定した白がある。分断禁は閉路の検査と一致する。
        for i in 0..board.cell_count() {
            if answer.answer.is_unknown(i) && earth.would_cycle(board, i, |j| black[j]) {
                result = merge_status(result, answer.set_white(i, crate::reasons::CUT_WHITE));
            }
        }
    }
    for (room_id, want) in board.clue_rooms() {
        if crate::work::cut() {
            break;
        }
        let cached = if let Some(cache) = cache.as_deref_mut() {
            let mut unknown = 0;
            let mut placed = 0;
            for &cell in &board.room(room_id).cells {
                unknown += answer.answer.is_unknown(cell) as usize;
                placed += answer.answer.is_black(cell) as i32;
            }
            if placed > want || placed + (unknown as i32) < want {
                return Status::Broken;
            }
            if unknown <= reach.min_cells || unknown > reach.max_cells {
                continue;
            }
            cache.lookup(board, answer.answer, &earth, room_id)
        } else {
            None
        };
        let forced = if let Some(found) = cached {
            #[cfg(feature = "shadow")]
            memo::shadow::check(
                room_id,
                &found,
                RoomSearch::new(
                    board,
                    answer.answer,
                    &mut earth,
                    &mut black,
                    room_id,
                    want,
                    reach,
                )
                .map(|search| search.map(RoomSearch::forced)),
            );
            found
        } else {
            let search = match RoomSearch::new(
                board,
                answer.answer,
                &mut earth,
                &mut black,
                room_id,
                want,
                reach,
            ) {
                Err(()) => return Status::Broken,
                Ok(None) => continue,
                Ok(Some(search)) => search,
            };
            match search.forced() {
                Err(()) => return Status::Broken,
                Ok(forced) => {
                    if crate::work::cut() {
                        break;
                    }
                    if let Some(cache) = cache.as_deref_mut() {
                        cache.remember(&forced);
                    }
                    forced
                }
            }
        };
        let mut wrote_room = false;
        for (index, state) in forced {
            let outside = board.room_id(index) != room_id;
            let reason = match (state == CellState::Black, outside) {
                (true, false) => black_reason,
                (false, false) => white_reason,
                (true, true) => ROOM_OUTSIDE_BLACK,
                (false, true) => ROOM_OUTSIDE_WHITE,
            };
            let before = answer.answer.is_unknown(index);
            result = merge_status(result, answer.set(index, state, reason));
            if result == Status::Broken {
                return Status::Broken;
            }
            if before {
                wrote_room = true;
            }
            if before && state == CellState::Black {
                if !earth.add_black(board, index, |other| black[other])
                {
                    return Status::Broken;
                }
                black[index] = true;
            }
        }
        if wrote_room {
            if let Some(seed) = answer.recorder.as_mut().and_then(|rec| rec.borrow.as_mut()) {
                *seed = crate::human::driver::Seed::Room(room_id);
                return Status::Advanced;
            }
        }
    }
    result
}

/// 1 部屋の記録用の読み直し。探索と確定は通常の RoomSearch を使う。
pub(crate) fn forced_for_room(
    board: &Board,
    answer: &AnswerModel,
    room_id: usize,
    reach: Reach,
) -> Result<Option<RoomEvidence>, ()> {
    if !crate::work::spend((7 * board.cell_count()) as u64) {
        return Ok(None);
    }
    let mut earth = Earth::build(board, answer).ok_or(())?;
    let mut black = answer.cells().iter().map(|&cell| cell == CellState::Black).collect();
    let want = board.room(room_id).clue.ok_or(())?;
    let Some(search) = RoomSearch::new(board, answer, &mut earth, &mut black, room_id, want, reach)?
    else {
        return Ok(None);
    };
    let mut placements = None;
    let forced = search.forced_with_count(&mut placements)?;
    Ok(Some(RoomEvidence { forced, placements }))
}

pub(crate) struct RoomEvidence {
    pub forced: Vec<(usize, CellState)>,
    pub placements: Option<usize>,
}

/// 部屋の置き方をすべて並べる。`limit` を超えるか探索が打ち切られたら `None`。
/// 置き方は(マス, 黒か)の組で、部屋の未確定マス全部の色を含む。
pub fn list_patterns(
    board: &Board,
    answer: &AnswerModel,
    room_id: usize,
    want: i32,
    limit: usize,
    budget: usize,
) -> Result<Option<Vec<Vec<(usize, CellState)>>>, ()> {
    Listing::new(board, answer)?.patterns(room_id, want, limit, budget)
}

/// 同じ盤面の部屋を順に列挙するとき、盤面全体の黒と連結を準備するのは 1 回でよい。
pub(crate) struct Listing<'a> {
    board: &'a Board,
    answer: &'a AnswerModel,
    earth: Earth,
    black: Vec<bool>,
}

impl<'a> Listing<'a> {
    pub(crate) fn new(board: &'a Board, answer: &'a AnswerModel) -> Result<Self, ()> {
        Self::prepare(board, answer, true)
    }

    pub(crate) fn new_local(board: &'a Board, answer: &'a AnswerModel) -> Result<Self, ()> {
        Self::prepare(board, answer, false)
    }

    fn prepare(board: &'a Board, answer: &'a AnswerModel, connected: bool) -> Result<Self, ()> {
        if !crate::work::spend((7 * board.cell_count()) as u64) {
            return Err(());
        }
        let earth = if connected {
            Earth::build(board, answer).ok_or(())?
        } else {
            Earth::empty(board)
        };
        let black = answer
            .cells()
            .iter()
            .map(|&c| c == CellState::Black)
            .collect();
        Ok(Self {
            board,
            answer,
            earth,
            black,
        })
    }

    pub(crate) fn forced(
        &mut self,
        room_id: usize,
        reach: Reach,
    ) -> Result<Option<RoomEvidence>, ()> {
        let want = self.board.room(room_id).clue.ok_or(())?;
        let Some(search) = RoomSearch::new(
            self.board, self.answer, &mut self.earth, &mut self.black, room_id, want, reach,
        )? else {
            return Ok(None);
        };
        let mut placements = None;
        let forced = search.forced_with_count(&mut placements)?;
        Ok(Some(RoomEvidence { forced, placements }))
    }

    /// 列挙できた置き方と矛盾だけを使う human の枝用。
    pub(crate) fn forced_listed_or_broken(
        &mut self, room: usize, reach: Reach,
    ) -> Result<Option<RoomEvidence>, ()> {
        debug_assert_eq!(reach.rows, 0);
        let want = self.board.room(room).clue.ok_or(())?;
        let Some(search) = RoomSearch::new(
            self.board, self.answer, &mut self.earth, &mut self.black, room, want, reach,
        )? else {
            return Ok(None);
        };
        let mut placements = None;
        let forced = search.forced_with_count_mode(&mut placements, true)?;
        Ok(Some(RoomEvidence { forced, placements }))
    }

    /// human 用。段階 8 と同じ部屋探索に余りの上限を加える。
    pub(crate) fn maximum_filling(
        &mut self, room: usize, max_slack: i64,
    ) -> Result<Option<(i64, usize, usize, Vec<(usize, CellState)>)>, ()> {
        let want = self.board.room(room).clue.ok_or(())?;
        let Some(mut search) = RoomSearch::new(
            self.board, self.answer, &mut self.earth, &mut self.black, room, want, ROWS,
        )? else {
            return Ok(None);
        };
        let unknown = search.cells.len();
        let needed = search.need;
        let Some(slack) = search.corner_slack(0, needed) else {
            return Ok(None);
        };
        if slack > max_slack {
            return Ok(None);
        }
        let forced = rows::for_human(|| search.forced())?;
        Ok((!forced.is_empty()).then_some((slack, unknown, needed, forced)))
    }

    /// 置き場所での黒数の上界。隣接と格子点の必要条件を両方使う。
    /// 呼び出し側はまだ色を置いていない盤面を渡す。
    pub(crate) fn black_capacity(&mut self, room_id: usize) -> Result<Option<usize>, ()> {
        debug_assert_eq!(self.answer.unknown_count(), self.board.cell_count());
        let Some(mut search) = RoomSearch::new(
            self.board, self.answer, &mut self.earth, &mut self.black, room_id, 0, OUTSIDE,
        )? else {
            return Ok(None);
        };
        let mut low = 0;
        let mut high = search.capacity(0);
        if search.connected {
            while low < high {
                let mid = low + (high - low).div_ceil(2);
                if search.corners_suffice(0, mid) {
                    low = mid;
                } else {
                    high = mid - 1;
                }
            }
        }
        Ok(Some(high))
    }

    pub(crate) fn forced_listed(
        &mut self,
        room_id: usize,
        reach: Reach,
    ) -> Result<Option<(usize, Vec<(usize, CellState)>)>, ()> {
        let want = self.board.room(room_id).clue.ok_or(())?;
        let Some(mut search) = RoomSearch::new(
            self.board, self.answer, &mut self.earth, &mut self.black, room_id, want, reach,
        )? else {
            return Ok(None);
        };
        let mut count = None;
        match search.forced_by_listing(&mut count) {
            Some(forced) => Ok(Some((count.unwrap(), forced?))),
            None => Ok(None),
        }
    }

    pub(crate) fn patterns(
        &mut self,
        room_id: usize,
        want: i32,
        limit: usize,
        budget: usize,
    ) -> Result<Option<Vec<Vec<(usize, CellState)>>>, ()> {
        self.enumerate(room_id, want, limit, budget, true).map(|(patterns, _)| patterns)
    }

    /// HC counts placements before checking windows and white connectivity.
    pub(crate) fn local_patterns(
        &mut self,
        room_id: usize,
        want: i32,
        limit: usize,
        budget: usize,
    ) -> Result<Option<Vec<Vec<(usize, CellState)>>>, ()> {
        self.enumerate(room_id, want, limit, budget, false).map(|(patterns, _)| patterns)
    }

    fn enumerate(
        &mut self,
        room_id: usize,
        want: i32,
        limit: usize,
        budget: usize,
        full_rules: bool,
    ) -> Result<(Option<Vec<Vec<(usize, CellState)>>>, bool), ()> {
        let reach = Reach {
            max_cells: usize::MAX,
            min_cells: 0,
            per_search: budget,
            per_room: budget,
            listing: 0,
            outside: false,
            rows: 0,
        };
        let Some(mut search) = RoomSearch::with_rules(
            self.board,
            self.answer,
            &mut self.earth,
            &mut self.black,
            room_id,
            want,
            reach,
            full_rules,
            full_rules,
        )?
        else {
            return Ok((None, false));
        };
        search.collect = Some(limit);
        let found = search.search(Force::Nothing);
        if found == Found::Budget {
            return Ok((None, search.patterns.len() == limit && search.nodes <= search.limit));
        }
        let cells = &search.cells;
        let patterns: Vec<Vec<(usize, CellState)>> = std::mem::take(&mut search.patterns)
            .into_iter()
            .map(|pattern| {
                cells
                    .iter()
                    .zip(pattern)
                    .map(|(&index, is_black)| {
                        let state = if is_black {
                            CellState::Black
                        } else {
                            CellState::White
                        };
                        (index, state)
                    })
                    .collect()
            })
            .collect();
        if patterns.is_empty() {
            return Err(());
        }
        Ok((Some(patterns), false))
    }
}

pub(super) struct RowChoices {
    pub cells: Vec<Option<usize>>,
    /// (前の行の状態番号、この行の黒の並び、次の状態番号)。
    pub words: Vec<(u32, u64, u32)>,
}

/// 大部屋を横切る各行で、格子点の勘定と連結の両方を満たす並びを渡す。
/// 部屋を単独で調べ、盤面の途中の色は全盤の列挙側で突き合わせる。
pub(super) fn packed_rows(board: &Board, transpose: bool) -> Option<Vec<RowChoices>> {
    let (id, n) = board.clue_rooms().into_iter().max_by_key(|&(_, n)| n)?;
    let room = board.room(id);
    let b = room.bounds;
    if (b.max_x - b.min_x > b.max_y - b.min_y) != transpose {
        return None;
    }
    let model = AnswerModel::new(board);
    let mut earth = Earth::build(board, &model)?;
    let mut black = vec![false; board.cell_count()];
    RoomSearch::new(board, &model, &mut earth, &mut black, id, n, ROWS)
        .ok()??
        .row_masks()
}

/// 調査用: 部屋ごとの (未確定マス数, あと要る黒, 組の数による上界, 格子点の余り)。
pub fn room_bounds(
    board: &Board,
    answer: &AnswerModel,
) -> Vec<(usize, usize, usize, usize, Option<i64>)> {
    let Some(mut earth) = Earth::build(board, answer) else {
        return Vec::new();
    };
    let mut black: Vec<bool> = (0..board.cell_count())
        .map(|index| answer.is_black(index))
        .collect();
    let reach = Reach {
        max_cells: usize::MAX,
        min_cells: 0,
        per_search: 0,
        per_room: 0,
        listing: 0,
        outside: false,
        rows: 0,
    };
    let mut out = Vec::new();
    for (room_id, want) in board.clue_rooms() {
        if let Ok(Some(mut search)) =
            RoomSearch::new(board, answer, &mut earth, &mut black, room_id, want, reach)
        {
            let need = search.need;
            let capacity = search.capacity(0);
            let slack = search.corner_slack(0, need);
            for (relaxed, connect) in [(true, false), (false, true), (true, true)] {
                rows::STEPS.store(0, std::sync::atomic::Ordering::Relaxed);
                rows::STATES.store(0, std::sync::atomic::Ordering::Relaxed);
                let outcome = match search.forced_by_rows(
                    crate::tuning::rows_slack() as i64,
                    crate::tuning::rows_budget(),
                    crate::tuning::rows_connect_budget(),
                    relaxed,
                    connect,
                ) {
                    rows::Rows::Skipped => "skipped".to_string(),
                    rows::Rows::Broken => "broken".to_string(),
                    rows::Rows::Forced(forced) => format!("forced={}", forced.len()),
                };
                eprintln!(
                    "ROWS\t{room_id}\trelaxed={relaxed}\tconnect={connect}\t{outcome}\tsteps={}\tstates={}",
                    rows::STEPS.load(std::sync::atomic::Ordering::Relaxed),
                    rows::STATES.load(std::sync::atomic::Ordering::Relaxed),
                );
            }
            out.push((room_id, search.cells.len(), need, capacity, slack));
        }
    }
    out
}

/// 部屋のマスごとの四隅の格子点を、つながりでまとめた番号(部屋の中での通し番号)で返す。
///
/// 外周の格子点は全部で 1 点。確定黒の角になっている格子点は、その黒の連なりごとに
/// 1 点(外周に届いている連なりは外周と同じ点)。同じ点が四隅に 2 回現れるのは外周に
/// 沿った並びだけで(それ以外は置くと閉路になり、置けるマスから外してある)、1 回に数える。
fn corner_classes(
    board: &Board,
    earth: &Earth,
    black: &[bool],
    cells: &[usize],
) -> (Vec<Vec<usize>>, Vec<bool>) {
    let lattice = (board.cols + 1) as usize;
    let free_base = board.cell_count() + 1;
    let mut keys: Vec<usize> = Vec::new();
    // 大部屋では既出の格子点を線形に探し続けると面積の二乗になる。
    let mut classes = if cells.len() >= 32 && board.cell_count() / cells.len() < 32 {
        vec![usize::MAX; free_base + lattice * (board.rows as usize + 1)]
    } else {
        Vec::new()
    };
    let corners = cells
        .iter()
        .map(|&index| {
            let (x, y) = board.position(index);
            let mut mine: Vec<usize> = Vec::with_capacity(4);
            for (vx, vy) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                let key = if vx == 0 || vy == 0 || vx == board.cols || vy == board.rows {
                    earth.border_root()
                } else {
                    [(vx - 1, vy - 1), (vx, vy - 1), (vx - 1, vy), (vx, vy)]
                        .into_iter()
                        .map(|(cx, cy)| board.index(cx, cy))
                        .find(|&cell| black[cell])
                        .map(|cell| earth.root(cell))
                        .unwrap_or(free_base + vy as usize * lattice + vx as usize)
                };
                let class = if classes.is_empty() {
                    keys.iter()
                        .position(|&known| known == key)
                        .unwrap_or_else(|| {
                            keys.push(key);
                            keys.len() - 1
                        })
                } else {
                    if classes[key] == usize::MAX {
                        classes[key] = keys.len();
                        keys.push(key);
                    }
                    classes[key]
                };
                if !mine.contains(&class) {
                    mine.push(class);
                }
            }
            mine
        })
        .collect();
    // 外周と確定黒の連なり(はじめからまとまっている点)かどうか。
    let anchored = keys.iter().map(|&key| key < free_base).collect();
    (corners, anchored)
}

/// 探索の決め打ち。
#[derive(Clone, Copy)]
enum Force {
    Nothing,
    /// 部屋のマス(`cells` の添字)を黒・白に。
    Black(usize),
    White(usize),
    /// 部屋のすぐ外のマス(`halo` の添字)を黒・白に。
    OutsideBlack(usize),
    OutsideWhite(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Found {
    Yes,
    No,
    Budget,
}

const UNDECIDED: u8 = 0;
const BLACK: u8 = 1;
const WHITE: u8 = 2;

struct RoomSearch<'a> {
    board: &'a Board,
    earth: &'a mut Earth,
    /// 盤面全体の黒(確定黒 + 探索で置いた黒)。探索が終われば元に戻っている。
    black: &'a mut Vec<bool>,
    connected: bool,
    /// 部屋の未確定マス。行優先。
    cells: Vec<usize>,
    /// 部屋の未確定マスのタテヨコ隣(`cells` の添字)。部屋のすぐ外の未確定マスには
    /// `cells.len()` から続く添字を振ってある。外のマスは部屋の黒の隣になると白に決まり、
    /// それで外の窓が詰むことがある(黒を置くのはこの部屋ではないので、分岐はしない)。
    adjacent: Vec<Vec<usize>>,
    /// `cells[i + 1]` が `cells[i]` のすぐ右なら真。詰め込める数の上界に使う。
    run_continues: Vec<bool>,
    /// すぐ下の未確定マス(`cells` の添字)。同じく上界に使う。
    below: Vec<Option<usize>>,
    /// 黒を置けるマス。確定黒の隣と、置くと黒の連なりが閉じるマスは偽。
    placeable: Vec<bool>,
    /// 黒が 1 つは要る窓(部屋の外側がもう白)。`cells` の添字の集まり。
    covers: Vec<Vec<usize>>,
    cell_covers: Vec<Vec<usize>>,
    need: usize,
    reach: Reach,
    /// マスの四隅の格子点。確定黒・外周でつながった格子点は 1 つにまとめた番号。
    corners: Vec<Vec<usize>>,
    /// まとめた格子点が、外周か確定黒の連なりか(そうでなければただの 1 点)。
    corner_anchored: Vec<bool>,
    /// 黒または未決のマスが触れている格子点。白の出し入れだけで更新できる。
    corner_touch: Vec<u32>,
    available: usize,
    open: usize,
    cheap: Vec<usize>,
    cell_stamp: Vec<u32>,
    cell_mark: u32,
    /// 置いた黒の「四隅の数 − 1」の合計。森なら触れた格子点数から成分数を引いた値。
    spread: usize,
    placed: usize,

    state: Vec<u8>,
    /// 窓ごとの「まだ白と決まっていないマス」の数と、置いた黒の数。
    cover_open: Vec<u32>,
    cover_black: Vec<u32>,
    /// 窓ごとの、まだ白と決まっていない外のマスの数。残っていれば黒は外に置ける。
    cover_outside: Vec<u32>,
    trail: Vec<usize>,
    nodes: usize,
    limit: usize,
    spent: usize,
    can_black: Vec<bool>,
    can_white: Vec<bool>,
    /// 部屋のすぐ外の未確定マス(盤面の添字)と、その隣にある部屋のマス(`cells` の添字)。
    halo: Vec<usize>,
    halo_adjacent: Vec<Vec<usize>>,
    /// 外のマスが黒でいられる置き方(隣に黒を置かない置き方)が見つかったか。
    halo_can_black: Vec<bool>,
    /// 外のマスが白でも窓が詰まない置き方が見つかったか。
    halo_can_white: Vec<bool>,
    /// `Some(n)` なら置き方を n 個まで集める(場合分け用)。
    collect: Option<usize>,
    patterns: Vec<Vec<bool>>,
}

impl<'a> RoomSearch<'a> {
    /// 調べる必要のない部屋は `None`、いまの時点で置き方がないと分かれば `Err`。
    fn new(
        board: &'a Board,
        answer: &AnswerModel,
        earth: &'a mut Earth,
        black: &'a mut Vec<bool>,
        room_id: usize,
        want: i32,
        reach: Reach,
    ) -> Result<Option<Self>, ()> {
        Self::with_rules(board, answer, earth, black, room_id, want, reach, true, true)
    }

    fn with_rules(
        board: &'a Board,
        answer: &AnswerModel,
        earth: &'a mut Earth,
        black: &'a mut Vec<bool>,
        room_id: usize,
        want: i32,
        reach: Reach,
        windows: bool,
        connected: bool,
    ) -> Result<Option<Self>, ()> {
        let room = board.room(room_id);
        if !crate::work::spend((4 + room.cells.len()) as u64) {
            return Ok(None);
        }
        let placed = room
            .cells
            .iter()
            .filter(|&&index| answer.is_black(index))
            .count() as i32;
        let cells: Vec<usize> = room
            .cells
            .iter()
            .copied()
            .filter(|&index| answer.is_unknown(index))
            .collect();
        let need = want - placed;
        if need < 0 || need > cells.len() as i32 {
            return Err(());
        }
        if cells.is_empty() {
            return Ok(None);
        }
        if cells.len() > reach.max_cells || cells.len() <= reach.min_cells {
            return Ok(None);
        }
        if !crate::work::spend((96 * cells.len() + 64) as u64) {
            return Ok(None);
        }
        let local = |index: usize| cells.binary_search(&index).ok();

        let mut halo: Vec<usize> = cells
            .iter()
            .flat_map(|&index| board.neighbours(index).iter().copied())
            .filter(|&next| answer.is_unknown(next) && local(next).is_none())
            .collect();
        halo.sort_unstable();
        halo.dedup();
        let count = cells.len();
        let slot = |index: usize| {
            local(index).or_else(|| halo.binary_search(&index).ok().map(|at| count + at))
        };
        let adjacent: Vec<Vec<usize>> = cells
            .iter()
            .map(|&index| {
                board
                    .neighbours(index)
                    .iter()
                    .filter_map(|&next| slot(next))
                    .collect()
            })
            .collect();
        let run_continues: Vec<bool> = (0..cells.len())
            .map(|at| {
                at + 1 < cells.len()
                    && cells[at + 1] == cells[at] + 1
                    && board.position(cells[at]).1 == board.position(cells[at + 1]).1
            })
            .collect();
        let below: Vec<Option<usize>> = cells
            .iter()
            .map(|&index| {
                let (x, y) = board.position(index);
                board
                    .neighbours(index)
                    .iter()
                    .copied()
                    .find(|&next| board.position(next) == (x, y + 1))
                    .and_then(local)
            })
            .collect();
        let placeable: Vec<bool> = cells
            .iter()
            .map(|&index| {
                (!board.neighbours(index).iter().any(|&next| black[next]))
                    && (!connected || !earth.would_cycle(board, index, |other| black[other]))
            })
            .collect();

        let mut window_ids: Vec<usize> = cells
            .iter()
            .chain(halo.iter())
            .filter(|_| windows)
            .flat_map(|&index| board.cell_windows(index).iter().copied())
            .collect();
        if !crate::work::spend((8 * halo.len() + 6 * window_ids.len()) as u64) {
            return Ok(None);
        }
        window_ids.sort_unstable();
        window_ids.dedup();
        let mut covers: Vec<Vec<usize>> = Vec::new();
        for id in window_ids {
            let window = &board.windows()[id];
            if window.iter().any(|&index| answer.is_black(index)) {
                continue;
            }
            // 部屋とそのすぐ外より遠くに未確定が残る窓は、この部屋の置き方では詰まない。
            if window
                .iter()
                .any(|&index| answer.is_unknown(index) && slot(index).is_none())
            {
                continue;
            }
            let inside: Vec<usize> = window.iter().filter_map(|&index| slot(index)).collect();
            if inside.is_empty() {
                return Err(());
            }
            covers.push(inside);
        }
        let mut cell_covers = vec![Vec::new(); count + halo.len()];
        for (id, cover) in covers.iter().enumerate() {
            for &at in cover {
                cell_covers[at].push(id);
            }
        }

        let (corners, corner_anchored) = corner_classes(board, earth, black, &cells);
        let mut corner_touch = vec![0; corner_anchored.len()];
        for &corner in corners.iter().flatten() {
            corner_touch[corner] += 1;
        }
        let cheap = (0..count).filter(|&at| corners[at].len() < 4).collect();

        let total = count + halo.len();
        let mut halo_adjacent = vec![Vec::new(); halo.len()];
        for (at, neighbours) in adjacent.iter().enumerate() {
            for &n in neighbours {
                if n >= count {
                    halo_adjacent[n - count].push(at);
                }
            }
        }
        let mut search = Self {
            board,
            earth,
            black,
            connected,
            adjacent,
            run_continues,
            below,
            placeable,
            cover_open: covers.iter().map(|cover| cover.len() as u32).collect(),
            cover_black: vec![0; covers.len()],
            cover_outside: covers
                .iter()
                .map(|cover| cover.iter().filter(|&&at| at >= count).count() as u32)
                .collect(),
            covers,
            cell_covers,
            need: need as usize,
            reach,
            corners,
            corner_anchored,
            available: corner_touch.len(),
            corner_touch,
            open: count,
            cheap,
            cell_stamp: vec![0; total],
            cell_mark: 0,
            spread: 0,
            placed: 0,
            state: vec![UNDECIDED; total],
            trail: Vec::new(),
            nodes: 0,
            limit: reach.per_search,
            spent: 0,
            can_black: vec![false; count],
            can_white: vec![false; count],
            halo_adjacent,
            halo_can_black: vec![false; halo.len()],
            halo_can_white: vec![false; halo.len()],
            halo,
            collect: None,
            patterns: Vec::new(),
            cells,
        };
        // 黒を置けないマスは最初から白として扱う。
        for at in 0..count {
            if !search.placeable[at] && !search.fix_white(at) {
                return Err(());
            }
        }
        Ok(Some(search))
    }

    /// 取り消さない白。窓が黒を置けなくなったら偽。
    fn fix_white(&mut self, at: usize) -> bool {
        if self.state[at] == WHITE {
            return true;
        }
        let ok = self.set_white(at);
        self.trail.pop();
        ok
    }

    fn set_white(&mut self, at: usize) -> bool {
        self.state[at] = WHITE;
        self.trail.push(at);
        let outside = at >= self.cells.len();
        if !outside {
            self.open -= 1;
            for &corner in &self.corners[at] {
                self.corner_touch[corner] -= 1;
                self.available -= (self.corner_touch[corner] == 0) as usize;
            }
        }
        let mut ok = true;
        for &cover in &self.cell_covers[at] {
            if outside {
                self.cover_outside[cover] -= 1;
            }
            self.cover_open[cover] -= 1;
            if self.cover_open[cover] == 0 && self.cover_black[cover] == 0 {
                ok = false;
            }
        }
        ok
    }

    fn set_black(&mut self, at: usize) -> bool {
        let index = self.cells[at];
        let black = &*self.black;
        if self.connected && !self
            .earth
            .add_black(self.board, index, |other| black[other])
        {
            return false;
        }
        self.black[index] = true;
        self.state[at] = BLACK;
        self.trail.push(at);
        for &cover in &self.cell_covers[at] {
            self.cover_black[cover] += 1;
        }
        self.open -= 1;
        self.spread += self.corners[at].len() - 1;
        self.placed += 1;
        for i in 0..self.adjacent[at].len() {
            let next = self.adjacent[at][i];
            match self.state[next] {
                BLACK => return false,
                UNDECIDED => {
                    if !self.set_white(next) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    fn undo(&mut self, trail_mark: usize, earth_mark: usize) {
        while self.trail.len() > trail_mark {
            let at = self.trail.pop().unwrap();
            if self.state[at] == BLACK {
                self.black[self.cells[at]] = false;
                for &cover in &self.cell_covers[at] {
                    self.cover_black[cover] -= 1;
                }
                self.open += 1;
                self.spread -= self.corners[at].len() - 1;
                self.placed -= 1;
            } else {
                let outside = at >= self.cells.len();
                if !outside {
                    self.open += 1;
                    for &corner in &self.corners[at] {
                        self.available += (self.corner_touch[corner] == 0) as usize;
                        self.corner_touch[corner] += 1;
                    }
                }
                for &cover in &self.cell_covers[at] {
                    if outside {
                        self.cover_outside[cover] += 1;
                    }
                    self.cover_open[cover] += 1;
                }
            }
            self.state[at] = UNDECIDED;
        }
        self.earth.undo_to(earth_mark);
    }

    /// `from` 以降の未決マスに置ける黒の上界。
    ///
    /// 隣り合う未決マスの組には黒が 1 つまでしか入らないので、重ならない組を k 個
    /// 作れれば上界は「未決マスの数 − k」。組は右隣を先に、なければ下隣と作る
    /// (横の並びごとに 1 つおき、より弱くならない。縦に細い部屋でも効く)。
    fn capacity(&mut self, from: usize) -> usize {
        self.cell_mark += 1;
        let mark = self.cell_mark;
        let mut open = 0;
        let mut pairs = 0;
        for at in from..self.cells.len() {
            if self.state[at] != UNDECIDED {
                continue;
            }
            open += 1;
            if self.cell_stamp[at] == mark {
                continue;
            }
            let right = at + 1;
            let partner = if self.run_continues[at]
                && self.state[right] == UNDECIDED
                && self.cell_stamp[right] != mark
            {
                Some(right)
            } else {
                self.below[at]
                    .filter(|&down| self.state[down] == UNDECIDED && self.cell_stamp[down] != mark)
            };
            if let Some(partner) = partner {
                self.cell_stamp[at] = mark;
                self.cell_stamp[partner] = mark;
                pairs += 1;
            }
        }
        open - pairs
    }

    /// 格子点の勘定で、あと `need` 個の黒が入りうるか。
    fn corners_suffice(&mut self, from: usize, need: usize) -> bool {
        self.available > self.spread + 3 * need
            || (!self.cheap.is_empty()
                && self
                    .corner_slack(from, need)
                    .is_some_and(|slack| slack >= 0))
    }

    /// 格子点の余り(ペナルティに使える数)。マスが足りなければ `None`。
    ///
    /// 余りは「使われない格子点の数 + (黒と格子点の木の数 − 1)」として消費される。
    /// 0 なら、残りの格子点を 1 つも無駄にできない。
    fn corner_slack(&mut self, from: usize, need: usize) -> Option<i64> {
        // dfs は未決の先頭からしか進まない。従って白を除いた格子点の総数は、
        // 置いた黒が触れた分と、これから使える分を重複なしに足したものになる。
        debug_assert!(!self.state[..from].contains(&UNDECIDED));
        if self.open < need {
            return None;
        }
        let base = self.available as i64 - (self.spread + 3 * need + 1) as i64;
        if self.cheap.is_empty() {
            return Some(base);
        }
        self.cell_mark += 1;
        let mark = self.cell_mark;
        // 黒 1 つは格子点をふつう 3 つ使う(四隅 4 つ − 自分のぶん 1)。四隅のうちいくつかが
        // 同じ点(外周、同じ黒の連なり)なら、そのぶん安い。安いマスは外周沿いに並ぶので、
        // 隣どうしを組にして「組には黒が 1 つまで」と数える(MX 値の「辺に置ける黒は
        // 1 つおき」にあたる)。`by_saving[k]` は、k 個安くなる「マスか組」の数。
        if !crate::work::spend(self.cheap.len().div_ceil(2) as u64) {
            return None;
        }
        let mut by_saving = [0usize; 4];
        for &at in &self.cheap {
            if self.state[at] != UNDECIDED {
                continue;
            }
            let saving = 4 - self.corners[at].len();
            if saving == 0 || self.cell_stamp[at] == mark {
                continue;
            }
            let cheap = |search: &Self, other: usize| {
                search.state[other] == UNDECIDED
                    && search.cell_stamp[other] != mark
                    && search.corners[other].len() < 4
            };
            let right = at + 1;
            let partner = if self.run_continues[at] && cheap(self, right) {
                Some(right)
            } else {
                self.below[at].filter(|&down| cheap(self, down))
            };
            match partner {
                Some(partner) => {
                    self.cell_stamp[at] = mark;
                    self.cell_stamp[partner] = mark;
                    by_saving[saving.max(4 - self.corners[partner].len())] += 1;
                }
                None => by_saving[saving] += 1,
            }
        }
        let mut left = need;
        let mut saved = 0;
        for saving in (1..4).rev() {
            let take = left.min(by_saving[saving]);
            saved += take * saving;
            left -= take;
        }
        Some(base + saved as i64)
    }

    fn dfs(&mut self, mut at: usize, need: usize) -> Found {
        self.nodes += 1;
        if self.nodes > self.limit || !crate::work::spend(14) {
            return Found::Budget;
        }
        if need == 0 {
            // 残りは全部白。黒の入らない窓が残るなら置き方ではない。
            for cover in 0..self.covers.len() {
                if self.cover_black[cover] == 0 && self.cover_outside[cover] == 0 {
                    if !crate::work::spend(cover.div_ceil(2) as u64) {
                        return Found::Budget;
                    }
                    return Found::No;
                }
            }
            if let Some(limit) = self.collect {
                if self.patterns.len() >= limit {
                    return Found::Budget;
                }
            }
            // 見つかった置き方は、すべてのマスの証人になる。
            let count = self.cells.len();
            if !crate::work::spend((2 * count + 6 * self.halo.len() + self.covers.len().div_ceil(2)) as u64) {
                return Found::Budget;
            }
            for i in 0..count {
                if self.state[i] == BLACK {
                    self.can_black[i] = true;
                } else {
                    self.can_white[i] = true;
                }
            }
            for at in 0..self.halo.len() {
                let slot = count + at;
                let free = self.state[slot] != WHITE;
                if free && !self.halo_can_black[at] {
                    // 隣に黒がなくても、置くと黒の連なりが輪になるなら黒にはできない。
                    let black = &*self.black;
                    let index = self.halo[at];
                    if !self.connected || !self.earth.would_cycle(self.board, index, |other| black[other])
                    {
                        self.halo_can_black[at] = true;
                    }
                }
                if !self.halo_can_white[at] {
                    let own = free as u32;
                    self.halo_can_white[at] = self.cell_covers[slot].iter().all(|&cover| {
                            self.cover_black[cover] > 0 || self.cover_outside[cover] > own
                        });
                }
            }
            if self.collect.is_some() {
                self.patterns.push(
                    self.state[..count]
                        .iter()
                        .map(|&state| state == BLACK)
                        .collect(),
                );
                return Found::No;
            }
            return Found::Yes;
        }
        while at < self.cells.len() && self.state[at] != UNDECIDED {
            at += 1;
        }
        if at == self.cells.len()
            || self.open < need
            || (self.connected && !self.corners_suffice(at, need))
            // 隣り合う組をどう取っても、組数は未決マスの半分以下。
            || (self.open < 2 * need - 1 && self.capacity(at) < need)
        {
            return Found::No;
        }
        let cover = self.open_cover(need);
        if crate::work::cut() {
            return Found::Budget;
        }
        let Ok(cover) = cover else {
            return Found::No;
        };
        let trail_mark = self.trail.len();
        let earth_mark = self.earth.mark();
        let Some(cover) = cover else {
            // 黒のない窓が残っていなければ、行優先で詰める。
            let placed = self.set_black(at);
            let found = if placed {
                self.dfs(at + 1, need - 1)
            } else {
                Found::No
            };
            self.undo(trail_mark, earth_mark);
            if found != Found::No {
                return found;
            }
            let kept = self.set_white(at);
            let found = if kept {
                self.dfs(at + 1, need)
            } else {
                Found::No
            };
            self.undo(trail_mark, earth_mark);
            return found;
        };
        // 黒のない窓のうち空きの少ないものを選び、どのマスに黒を置くかで分ける。
        // 「k 番目のマスが最初の黒」で分けるので、同じ置き方を二度は数えない。
        let mut result = Found::No;
        for i in 0..self.covers[cover].len() {
            let cell = self.covers[cover][i];
            if self.state[cell] != UNDECIDED {
                continue;
            }
            let inner_trail = self.trail.len();
            let inner_earth = self.earth.mark();
            let found = if self.set_black(cell) {
                self.dfs(at, need - 1)
            } else {
                Found::No
            };
            self.undo(inner_trail, inner_earth);
            if found != Found::No {
                result = found;
                break;
            }
            if !self.set_white(cell) {
                break;
            }
        }
        self.undo(trail_mark, earth_mark);
        result
    }

    /// 黒のまだない窓のうち、空きマスのいちばん少ないもの。なければ `None`。
    /// 互いに重ならない「黒のない窓」が `need` より多ければ、黒が足りないので `Err`。
    fn open_cover(&mut self, need: usize) -> Result<Option<usize>, ()> {
        self.cell_mark += 1;
        let mut disjoint = 0;
        let mut best: Option<(u32, usize)> = None;
        let mut active = 0;
        for cover in 0..self.covers.len() {
            if self.cover_black[cover] != 0 || self.cover_outside[cover] != 0 {
                continue;
            }
            active += self.covers[cover].len() + 3;
            let open = self.cover_open[cover];
            if best.map_or(true, |(least, _)| open < least) {
                best = Some((open, cover));
            }
            let mut fresh = true;
            for &cell in &self.covers[cover] {
                if self.state[cell] == UNDECIDED && self.cell_stamp[cell] == self.cell_mark {
                    fresh = false;
                    break;
                }
            }
            if fresh {
                disjoint += 1;
                if disjoint > need {
                    crate::work::spend((cover.div_ceil(2) + active) as u64);
                    return Err(());
                }
                for &cell in &self.covers[cover] {
                    self.cell_stamp[cell] = self.cell_mark;
                }
            }
        }
        if !crate::work::spend((self.covers.len().div_ceil(2) + active) as u64) {
            return Err(());
        }
        Ok(best.map(|(_, cover)| cover))
    }

    /// 置き方を 1 つ探す。`force` があれば、そのマスの色を決め打ちして探す。
    fn search(&mut self, force: Force) -> Found {
        self.nodes = 0;
        let trail_mark = self.trail.len();
        let earth_mark = self.earth.mark();
        let mut need = self.need;
        let ready = match force {
            Force::Nothing => true,
            Force::Black(at) => {
                if need == 0 || self.state[at] != UNDECIDED {
                    false
                } else {
                    need -= 1;
                    self.set_black(at)
                }
            }
            Force::White(at) => self.state[at] == WHITE || self.set_white(at),
            // 外のマスが黒: 隣にある部屋のマスは全部白。黒の連なりにも加える。
            Force::OutsideBlack(at) => {
                let whites = (0..self.halo_adjacent[at].len()).all(|i| {
                    let cell = self.halo_adjacent[at][i];
                    self.state[cell] == WHITE || self.set_white(cell)
                });
                let index = self.halo[at];
                let black = &*self.black;
                let joined = whites
                    && (!self.connected
                        || self.earth.add_black(self.board, index, |other| black[other]));
                if joined {
                    self.black[index] = true;
                }
                joined
            }
            // 外のマスが白: その分だけ窓の黒を部屋の中でまかなう。
            Force::OutsideWhite(at) => {
                let slot = self.cells.len() + at;
                self.state[slot] == WHITE || self.set_white(slot)
            }
        };
        let found = if ready { self.dfs(0, need) } else { Found::No };
        self.undo(trail_mark, earth_mark);
        if let Force::OutsideBlack(at) = force {
            self.black[self.halo[at]] = false;
        }
        self.spent += self.nodes;
        found
    }

    /// 置き方を数え上げ、数えきれたら共通部分を返す。数えきれなければ `None`。
    fn forced_by_listing(&mut self, placements: &mut Option<usize>) -> Option<Result<Vec<(usize, CellState)>, ()>> {
        if self.reach.listing == 0 {
            return None;
        }
        self.collect = Some(self.reach.listing);
        self.limit = self.reach.per_room;
        let found = self.search(Force::Nothing);
        self.collect = None;
        self.limit = self.reach.per_search;
        self.spent = 0;
        let patterns = std::mem::take(&mut self.patterns);
        if found != Found::No {
            return None;
        }
        *placements = Some(patterns.len());
        let Some(first) = patterns.first() else {
            return Some(Err(()));
        };
        let mut forced: Vec<(usize, CellState)> = (0..self.cells.len())
            .filter(|&at| patterns.iter().all(|pattern| pattern[at] == first[at]))
            .map(|at| {
                let state = if first[at] {
                    CellState::Black
                } else {
                    CellState::White
                };
                (self.cells[at], state)
            })
            .collect();
        if self.reach.outside {
            // 置き方は全部並んだので、証人のない外のマスはそのまま確定。
            for at in 0..self.halo.len() {
                match (self.halo_can_black[at], self.halo_can_white[at]) {
                    (false, false) => return Some(Err(())),
                    (false, true) => forced.push((self.halo[at], CellState::White)),
                    (true, false) => forced.push((self.halo[at], CellState::Black)),
                    (true, true) => {}
                }
            }
        }
        Some(Ok(forced))
    }

    /// どの置き方でも同じ色になるマス。置き方が 1 つもなければ `Err`。
    fn forced(self) -> Result<Vec<(usize, CellState)>, ()> {
        self.forced_with_count(&mut None)
    }

    fn forced_with_count(self, placements: &mut Option<usize>) -> Result<Vec<(usize, CellState)>, ()> {
        self.forced_with_count_mode(placements, false)
    }

    fn forced_with_count_mode(
        mut self, placements: &mut Option<usize>, listed_only: bool,
    ) -> Result<Vec<(usize, CellState)>, ()> {
        if self.reach.rows > 0
            && self.connected
            && crate::tuning::rows() > 0
            && self.cells.len() >= crate::tuning::rows_min()
        {
            // 予算と部屋の幅に応じ、勘定だけの列挙とつながりまで見る列挙を使い分ける。
            let slack = crate::tuning::rows_slack() as i64;
            let (budget, connect_budget) = if self.reach.rows > 1 {
                (
                    crate::tuning::rows_budget(),
                    crate::tuning::rows_connect_budget(),
                )
            } else {
                (
                    crate::tuning::rows_light_budget(),
                    crate::tuning::rows_light_budget(),
                )
            };
            match self.forced_by_rows(
                slack,
                budget,
                connect_budget,
                true,
                crate::tuning::rows() > 1,
            ) {
                rows::Rows::Broken => return Err(()),
                rows::Rows::Forced(forced) if !forced.is_empty() => return Ok(forced),
                _ => {}
            }
        }
        if self.reach.rows == 3 {
            return Ok(Vec::new());
        }
        if let Some(listed) = self.forced_by_listing(placements) {
            return listed;
        }
        if listed_only && self.reach.listing > 0 && self.reach.per_room >= self.reach.per_search {
            // 列挙は最初の証人までは通常探索と同じ。より長い列挙で証人に届かなければ
            // 短い探索も予算切れで、証人があれば短い探索が「置き方なし」とはならない。
            let witnessed = self.can_black.iter().chain(&self.can_white).any(|&can| can);
            // 後続の仮置きが矛盾を返す箇所は、白を確定して窓が空になる所だけ。
            // すでに黒の証人があるマスは白に確定しないので、その窓は空にならない。
            let all_windows_covered = self.covers.iter().all(|cover| {
                cover.iter().any(|&at| {
                    if at < self.cells.len() {
                        self.can_black[at]
                    } else {
                        self.halo_can_black[at - self.cells.len()]
                    }
                })
            });
            if !witnessed || all_windows_covered {
                return Ok(Vec::new());
            }
        }
        let first = self.search(Force::Nothing);
        match first {
            Found::No => return Err(()),
            Found::Budget => return Ok(Vec::new()),
            Found::Yes => {}
        }
        let mut forced = Vec::new();
        for at in 0..self.cells.len() {
            if self.spent > self.reach.per_room {
                break;
            }
            if !self.can_black[at] {
                // 置けないマスは最初から白にしてあるので、探すまでもない。
                let found = if self.state[at] == WHITE {
                    Found::No
                } else {
                    self.search(Force::Black(at))
                };
                if found == Found::No {
                    forced.push((self.cells[at], CellState::White));
                    self.can_black[at] = true; // 二度調べない
                    if !self.fix_white(at) {
                        return Err(());
                    }
                    continue;
                }
            }
            if !self.can_white[at] && self.search(Force::White(at)) == Found::No {
                forced.push((self.cells[at], CellState::Black));
            }
        }
        if self.reach.outside {
            for at in 0..self.halo.len() {
                if self.spent > self.reach.per_room {
                    break;
                }
                if !self.halo_can_black[at] && self.search(Force::OutsideBlack(at)) == Found::No {
                    forced.push((self.halo[at], CellState::White));
                    self.halo_can_black[at] = true;
                    let slot = self.cells.len() + at;
                    if !self.fix_white(slot) {
                        return Err(());
                    }
                    continue;
                }
                if !self.halo_can_white[at] && self.search(Force::OutsideWhite(at)) == Found::No {
                    forced.push((self.halo[at], CellState::Black));
                }
            }
        }
        Ok(forced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer_model::AnswerModel;
    use crate::board::Board;

    /// 1 部屋を盤面の中に置く。`(x, y, w, h)` の矩形が数字 `clue` の部屋、残りは 1 部屋
    /// (部屋が盤面全体なら 1 部屋だけ)。
    fn board_with_room(
        cols: i32,
        rows: i32,
        (x0, y0, w, h): (i32, i32, i32, i32),
        clue: i32,
    ) -> Board {
        let inside = |x: i32, y: i32| x >= x0 && x < x0 + w && y >= y0 && y < y0 + h;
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
        let whole = w == cols && h == rows;
        let clues = if whole {
            vec![Some(clue)]
        } else if inside(0, 0) {
            vec![Some(clue), None]
        } else {
            vec![None, Some(clue)]
        };
        Board::new(cols, rows, vertical, horizontal, clues).unwrap()
    }

    /// 2 in 1×3(飛び石定理)。黒白黒に一意確定する。
    #[test]
    fn stepping_stone_room_is_forced() {
        let board = Board::new(3, 1, vec![false, false], vec![], vec![Some(2)]).unwrap();
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_black(0) && model.is_white(1) && model.is_black(2));
    }

    /// 天地開闢: 辺に長辺を接した 3 in 2×3 は、市松 2 通りの片方が
    /// 「上辺中央の白が孤立する」ので消え、部屋が一意確定する。
    #[test]
    fn heaven_and_earth_room_is_forced() {
        let board = board_with_room(5, 3, (1, 0, 3, 2), 3);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_black(board.index(2, 0)));
        assert!(model.is_black(board.index(1, 1)) && model.is_black(board.index(3, 1)));
        assert!(model.is_white(board.index(1, 0)) && model.is_white(board.index(3, 0)));
        assert!(model.is_white(board.index(2, 1)));
    }

    /// 外の確定黒に隣接する置き方は数えない。
    #[test]
    fn respects_black_neighbours_outside_the_room() {
        let board = Board::new(3, 1, vec![true, false], vec![], vec![None, Some(1)]).unwrap();
        let mut model = AnswerModel::new(&board);
        model.set(0, CellState::Black).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_white(1) && model.is_black(2));
    }

    /// 砲台: 角の 2 in 2×2 は、角を切り離す置き方が分断禁で消えて一意になる。
    #[test]
    fn corner_two_by_two_room_is_forced() {
        let board = board_with_room(4, 4, (0, 0, 2, 2), 2);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_black(board.index(0, 0)) && model.is_black(board.index(1, 1)));
        assert!(model.is_white(board.index(1, 0)) && model.is_white(board.index(0, 1)));
    }

    /// 置けない数字は矛盾。
    #[test]
    fn an_impossible_room_is_broken() {
        let board = Board::new(2, 1, vec![false], vec![], vec![Some(2)]).unwrap();
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Broken);
    }

    /// 3×3 クロス: 5 in 3×3 は四隅と中央。
    #[test]
    fn five_in_three_by_three_is_a_cross() {
        let board = board_with_room(5, 5, (1, 1, 3, 3), 5);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        for (x, y) in [(1, 1), (3, 1), (2, 2), (1, 3), (3, 3)] {
            assert!(model.is_black(board.index(x, y)));
        }
        for (x, y) in [(2, 1), (1, 2), (3, 2), (2, 3)] {
            assert!(model.is_white(board.index(x, y)));
        }
    }

    /// 四方固め: 4 in 3×3 の辺の中央 4 マスは白(黒にすると中央が囲まれる)。
    #[test]
    fn four_in_three_by_three_keeps_its_edge_centres_white() {
        let board = board_with_room(5, 5, (1, 1, 3, 3), 4);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        for (x, y) in [(2, 1), (1, 2), (3, 2), (2, 3)] {
            assert!(model.is_white(board.index(x, y)));
        }
        assert!(model.is_unknown(board.index(1, 1)) && model.is_unknown(board.index(2, 2)));
    }

    /// 角の白十字: 角の 4 in 3×3 は四隅に確定する。
    #[test]
    fn corner_four_in_three_by_three_is_forced() {
        let board = board_with_room(5, 5, (0, 0, 3, 3), 4);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        for (x, y) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
            assert!(model.is_black(board.index(x, y)));
        }
        assert!(model.is_white(board.index(1, 1)));
    }

    /// 前倒しの 1: 部屋の 1 列の両外側が白なら、その列に黒が要るので他は白。
    #[test]
    fn a_one_room_keeps_its_black_in_the_squeezed_row() {
        // 4×2。中央 2×2 が数字 1 の部屋、左右の列は別々の部屋(計 3 部屋)。
        let vertical = vec![true, false, true, true, false, true];
        let horizontal = vec![false, false, false, false];
        let board = Board::new(4, 2, vertical, horizontal, vec![None, Some(1), None]).unwrap();
        let mut model = AnswerModel::new(&board);
        model.set(board.index(0, 0), CellState::White).unwrap();
        model.set(board.index(3, 0), CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_white(board.index(1, 1)) && model.is_white(board.index(2, 1)));
        assert!(model.is_unknown(board.index(1, 0)) && model.is_unknown(board.index(2, 0)));
    }

    /// 打ち上げ花火 21: 中空の 21 in 7×7 は一意に決まる。大部屋の段階で出る。
    #[test]
    fn twenty_one_in_seven_by_seven_is_forced() {
        let board = board_with_room(9, 9, (1, 1, 7, 7), 21);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Stopped);
        // 行ごとの列挙が先に一部を決め、残りは次の周で探索が決める。
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(large_rooms(&mut methods), Status::Advanced);
        loop {
            let mut methods = AnswerMethods::new(&board, &mut model, None);
            match large_rooms(&mut methods) {
                Status::Advanced => {}
                Status::Stopped => break,
                Status::Broken => panic!("置き方がなくなった"),
            }
        }
        let rows = [
            "#.#.#.#", ".#...#.", "#.#.#.#", "...#...", "#.#.#.#", ".#...#.", "#.#.#.#",
        ];
        for (y, row) in rows.iter().enumerate() {
            for (x, mark) in row.chars().enumerate() {
                let index = board.index(x as i32 + 1, y as i32 + 1);
                assert_eq!(model.is_black(index), mark == '#', "({x}, {y})");
                assert!(!model.is_unknown(index), "({x}, {y})");
            }
        }
    }

    /// 二段梯子: 中空の 7 in 3×5 は四隅が黒、その間と中段の両端・中央が白。
    #[test]
    fn seven_in_three_by_five_fixes_its_corners() {
        let board = board_with_room(7, 5, (1, 1, 5, 3), 7);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(large_rooms(&mut methods), Status::Advanced);
        for (x, y) in [(1, 1), (5, 1), (1, 3), (5, 3)] {
            assert!(model.is_black(board.index(x, y)));
        }
        for (x, y) in [(2, 1), (4, 1), (1, 2), (3, 2), (5, 2), (2, 3), (4, 3)] {
            assert!(model.is_white(board.index(x, y)));
        }
    }

    /// 部屋のすぐ外が白になって詰む窓。上の段は 1 マス部屋が 4 つ並び、(1,0) は白。
    /// 下の段の 2 in 1×4 を「黒白黒白」に置くと (0,0) と (2,0) がどちらも黒の隣で白になり、
    /// (0,0)〜(2,0) の窓に黒が置けなくなる。残る 2 通りはどちらも右端が黒。
    #[test]
    fn a_placement_that_starves_a_window_outside_is_dropped() {
        let board = Board::new(
            4,
            2,
            vec![true, true, true, false, false, false],
            vec![true, true, true, true],
            vec![None, None, None, None, Some(2)],
        )
        .unwrap();
        let mut model = AnswerModel::new(&board);
        model.set(board.index(1, 0), CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_patterns(&mut methods), Status::Advanced);
        assert!(model.is_black(board.index(3, 1)));
        assert!(model.is_white(board.index(2, 1)));
        assert!(model.is_unknown(board.index(0, 1)));
    }

    /// 縦に細い部屋でも詰め込みの上界が効く。3 in 1×5(縦)は 1 つおきの 1 通り。
    #[test]
    fn a_vertical_strip_is_forced() {
        let board = board_with_room(3, 5, (0, 0, 1, 5), 3);
        let model = AnswerModel::new(&board);
        let patterns = list_patterns(&board, &model, 0, 3, 4, 50).unwrap().unwrap();
        assert_eq!(patterns.len(), 1);
    }

    /// 腹の白: 中空の 3 in 2×3 は市松の 2 通りで、どちらでも長辺の中央の外が黒の隣になる。
    /// 置き方で分けなくても、外のマスを黒と決め打ちして置き方を探せば分かる。
    #[test]
    fn the_belly_of_a_checkerboard_room_is_white() {
        let board = board_with_room(7, 6, (2, 2, 3, 2), 3);
        let mut model = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_outside(&mut methods), Status::Advanced);
        assert!(model.is_white(board.index(3, 1)) && model.is_white(board.index(3, 4)));
        assert!(model.is_unknown(board.index(2, 1)));
        assert!(model.is_unknown(board.index(3, 2)));
    }

    /// 窓の黒を外に押し出す形。2 in 1×3(縦)は中央が白。その右の 1 マス部屋 (2,2) が
    /// 白だと、(1,2)〜(3,2) の窓に黒が入らないので、(2,2) は黒。
    #[test]
    fn an_outside_cell_that_must_carry_the_window_is_black() {
        let label = |x: i32, y: i32| match (x, y) {
            (1, 1..=3) => 1,
            (2, 2) => 2,
            (3, 2) => 3,
            _ => 0,
        };
        let (cols, rows) = (4, 5);
        let mut vertical = Vec::new();
        for y in 0..rows {
            for x in 0..cols - 1 {
                vertical.push(label(x, y) != label(x + 1, y));
            }
        }
        let mut horizontal = Vec::new();
        for y in 0..rows - 1 {
            for x in 0..cols {
                horizontal.push(label(x, y) != label(x, y + 1));
            }
        }
        let board = Board::new(
            cols,
            rows,
            vertical,
            horizontal,
            vec![None, Some(2), None, None],
        )
        .unwrap();
        let mut model = AnswerModel::new(&board);
        model.set(board.index(3, 2), CellState::White).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut model, None);
        assert_eq!(room_outside(&mut methods), Status::Advanced);
        assert!(model.is_black(board.index(2, 2)));
    }

    /// 行ごとの部分列挙を、置き方の総当たりと突き合わせる。確定したマスの数を返す。
    ///
    /// どの列挙も正しい置き方を落とさない(確定はどの置き方でも同じ色)。`exact` なら
    /// 3 連続禁の窓がかからない部屋なので、つながりも持つ列挙は共通部分とちょうど一致する。
    fn check_rows(board: &Board, model: &AnswerModel, exact: bool, label: &str) -> Option<usize> {
        let (room_id, want) = board.clue_rooms()[0];
        let Ok(Some(patterns)) = list_patterns(board, model, room_id, want, 3_000, 3_000_000)
        else {
            return None;
        };
        let mut earth = Earth::build(board, model).unwrap();
        let mut black: Vec<bool> = (0..board.cell_count())
            .map(|index| model.is_black(index))
            .collect();
        let reach = Reach { rows: 2, ..LARGE };
        let Ok(Some(mut search)) =
            RoomSearch::new(board, model, &mut earth, &mut black, room_id, want, reach)
        else {
            return None;
        };
        let open: Vec<usize> = (0..search.cells.len())
            .filter(|&at| search.state[at] == UNDECIDED)
            .map(|at| search.cells[at])
            .collect();
        search.check_frontier(&patterns, exact, label);
        let mut decided = 0;
        for (relaxed, connect) in [(true, false), (false, true), (true, true)] {
            match search.forced_by_rows(i64::MAX, 5_000_000, 5_000_000, relaxed, connect) {
                rows::Rows::Skipped => {}
                rows::Rows::Broken => {
                    assert!(
                        patterns.is_empty(),
                        "{label} {connect}: 置き方があるのに破綻"
                    );
                }
                rows::Rows::Forced(forced) => {
                    decided += forced.len();
                    if exact && connect && !relaxed && !patterns.is_empty() {
                        let common = patterns[0]
                            .iter()
                            .enumerate()
                            .filter(|(at, entry)| {
                                open.contains(&entry.0)
                                    && patterns.iter().all(|other| other[*at].1 == entry.1)
                            })
                            .count();
                        assert_eq!(forced.len(), common, "{label}: 共通部分と合わない");
                    }
                    for (index, state) in forced {
                        for pattern in &patterns {
                            let found = pattern.iter().find(|entry| entry.0 == index).unwrap();
                            assert_eq!(found.1, state, "{label} {relaxed} {connect} cell {index}");
                        }
                    }
                }
            }
        }
        Some(patterns.len() * 1_000_000 + decided)
    }

    #[test]
    fn wide_sparse_rows_match_full_enumeration() {
        // 片方の対角線の黒が外周につながる場合も含め、行の途中の合流を検査する。
        let board = board_with_room(10, 11, (0, 0, 10, 11), 5);
        let mut model = AnswerModel::new(&board);
        let open = [
            (0, 0),
            (1, 1),
            (2, 1),
            (2, 2),
            (3, 3),
            (4, 2),
            (4, 4),
            (5, 5),
            (6, 4),
            (8, 6),
            (8, 9),
            (9, 10),
        ];
        for i in 0..board.cell_count() {
            if !open.contains(&board.position(i)) {
                model.set(i, CellState::White).unwrap();
            }
        }
        let result = check_rows(&board, &model, true, "幅 10 の部屋").unwrap();
        assert!(result >= 1_000_000);
    }

    #[test]
    fn row_enumeration_never_drops_a_real_placement() {
        let mut checked = 0;
        let mut decided = 0;
        for (cols, rows, room) in [
            (5, 5, (0, 0, 5, 5)),
            (6, 5, (0, 0, 6, 5)),
            (7, 4, (0, 0, 7, 4)),
            (7, 7, (1, 1, 5, 5)),
            (6, 7, (0, 1, 5, 5)),
            (6, 6, (0, 0, 5, 5)),
            (8, 6, (1, 0, 6, 4)),
            (7, 7, (0, 0, 7, 7)),
        ] {
            let cells = room.2 * room.3;
            for clue in (1..=cells).rev() {
                let board = board_with_room(cols, rows, room, clue);
                let model = AnswerModel::new(&board);
                // 部屋が盤面全体なら 3 連続禁の窓がかからず、列挙の条件は探索と同じになる。
                let exact = room.2 == cols && room.3 == rows;
                let label = format!("{cols}x{rows} {room:?} {clue}");
                let Some(outcome) = check_rows(&board, &model, exact, &label) else {
                    continue;
                };
                checked += 1;
                decided += outcome % 1_000_000;
                if outcome / 1_000_000 > 2_000 {
                    break; // 置き方が多くなったら、その先(もっと少ない数字)は見ない
                }
            }
        }
        assert!(checked > 20, "{checked}");
        assert!(decided > 50, "{decided}");
    }

    /// 確定黒・確定白が混じった途中の盤面でも同じ(確定黒の連なりごとのつながりを追う)。
    #[test]
    fn row_enumeration_agrees_with_listing_on_partly_filled_boards() {
        let mut checked = 0;
        for (cols, rows, clue) in [
            (6, 6, 12),
            (6, 6, 11),
            (7, 6, 14),
            (7, 7, 17),
            (7, 7, 16),
            (8, 5, 14),
            (6, 8, 16),
        ] {
            let board = board_with_room(cols, rows, (0, 0, cols, rows), clue);
            let empty = AnswerModel::new(&board);
            let Ok(Some(patterns)) = list_patterns(&board, &empty, 0, clue, 5_000, 20_000_000)
            else {
                continue;
            };
            // いくつかの置き方から、とびとびのマスをその色で先に決めておく。
            let step = (patterns.len() / 12).max(1);
            for (seed, pattern) in patterns.iter().enumerate().step_by(step).take(12) {
                for stride in [3, 4, 5, 7] {
                    let mut model = AnswerModel::new(&board);
                    for (at, &(index, state)) in pattern.iter().enumerate() {
                        if (at + seed) % stride == 0 {
                            let mut methods = AnswerMethods::new(&board, &mut model, None);
                            methods.set(index, state, "test");
                        }
                    }
                    let label = format!("{cols}x{rows} {clue} seed {seed} stride {stride}");
                    if check_rows(&board, &model, true, &label).is_some() {
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 40, "{checked}");
    }

    /// 置き方を並べる。3 in 2×3 は中空なら市松の 2 通り。
    #[test]
    fn lists_both_checkerboards() {
        let board = board_with_room(5, 4, (1, 1, 3, 2), 3);
        let model = AnswerModel::new(&board);
        let patterns = list_patterns(&board, &model, 1, 3, 4, 10_000)
            .unwrap()
            .unwrap();
        assert_eq!(patterns.len(), 2);
    }
}
