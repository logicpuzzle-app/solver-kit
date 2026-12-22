//! 部屋をまたぐ帯の部分列挙。
//!
//! 1 マス進むごとに、境界に残る黒の斜め連結・白の直線が既に越えた仕切り・
//! 途中の部屋の黒数が同じ置き方を 1 状態にまとめる。最後から辺を逆にたどり、
//! 最後まで行ける道で色が一致するマスだけを使う。盤面全体も 1 本の帯とみなせる。
//! 部分領域のときは外の制約を緩める。切り口を外周にしたり、そこで白の
//! 連結を要求したりはしない。途中で打ち切った列挙からは一切確定しない。

use super::packing::numbered;
use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::profile::time;
use crate::reasons::{BAND, WHOLE_BOARD};
use crate::status::Status;
mod budget;
use budget::Budget;

mod counts;
mod links;
use counts::Counter;

const MAX_WIDTH: usize = 26;
const MAX_LAYER: usize = 500_000;

/// 盤面上の長方形。向きを選んで幅 w、高さ h の順に読む。
#[derive(Debug, Clone, Copy)]
struct Band {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    transpose: bool,
    reverse: bool,
}

impl Band {
    fn whole(board: &Board, transpose: bool) -> Self {
        let (w, h) = if transpose {
            (board.rows, board.cols)
        } else {
            (board.cols, board.rows)
        };
        Self {
            x: 0,
            y: 0,
            w: w as usize,
            h: h as usize,
            transpose,
            reverse: false,
        }
    }

    fn cell(self, board: &Board, col: usize, row: usize) -> usize {
        let r = if self.reverse { self.h - 1 - row } else { row } as i32;
        let c = col as i32;
        let (dx, dy) = if self.transpose { (r, c) } else { (c, r) };
        board.index(self.x + dx, self.y + dy)
    }

    fn cells(self, board: &Board) -> Vec<usize> {
        (0..self.h)
            .flat_map(|row| (0..self.w).map(move |col| self.cell(board, col, row)))
            .collect()
    }
}

/// 同じ部屋の途中にも仕切りがありうるので実際の辺を見る。
fn border(board: &Board, a: usize, b: usize) -> bool {
    let (x, y) = board.position(a);
    let (u, v) = board.position(b);
    if y == v {
        board.has_vertical_border(x.min(u), y)
    } else {
        board.has_horizontal_border(x, y.min(v))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct State {
    // 下位から左、…、右上、上、左上の順に 4 ビットずつ。
    // 0 は白、1 は外周とつながる黒、2 以上はまだ外周に届かない黒の木。
    groups: u128,
    counts: u64,
    // 各列と、今読んでいる行の白の末尾が 1 本の仕切りを越えたか。
    crossed: u32,
    // 数字の大きな部屋の行列挙で、ここまでの色を読んで着いた状態。
    partial: u32,
}

struct Step {
    cell: usize,
    x: usize,
    w: usize,
    arcs: u8,
    // ここを白にしたとき、直前も白なら越える仕切り。
    borders: u32,
    // この先にもう仕切りがない直線の情報は捨てる。
    keep: u32,
    counter: Counter,
    colour: CellState,
    free: bool,
    // 境界を離れる左上・上が数字部屋のマスか。
    numbered_out: [bool; 2],
    // 先読み用の遷移表。空のときは部屋の状態を変えない。
    prefix: Vec<[u32; 2]>,
}

fn steps(board: &Board, model: &AnswerModel, band: Band) -> Option<Vec<Step>> {
    let w = band.w;
    let cells = band.cells(board);
    let counters = counts::prepare(board, model, &cells, w)?;
    let mut future = 0u32;
    let mut steps = Vec::new();
    for (i, &cell) in cells.iter().enumerate().rev() {
        let (x, y) = (i % w, i / w);
        let mut borders = 0;
        if x > 0 && border(board, cell, cells[i - 1]) {
            borders |= 1 << w;
        }
        if y > 0 && border(board, cell, cells[i - w]) {
            borders |= 1 << x;
        }
        steps.push(Step {
            cell,
            x,
            w,
            arcs: board.border_arcs(cell),
            borders,
            keep: future,
            counter: counters[i],
            colour: model.state(cell),
            free: !numbered(board, cell),
            numbered_out: [
                x > 0 && y > 0 && numbered(board, cells[i - w - 1]),
                y > 0 && numbered(board, cells[i - w]),
            ],
            prefix: Vec::new(),
        });
        future |= borders;
        if x == 0 {
            future &= !(1 << w);
        }
    }
    steps.reverse();
    Some(steps)
}

/// ある行の並びを選んだとき、次の行で選べる並びも制限される。
/// 部屋単独の行の遷移を、全盤を 1 マスずつ進むときの白・黒の遷移に直す。
/// 部屋に入る前は初期状態 0。行末で次の行の開始状態に移る。
fn guide(board: &Board, band: Band, steps: &mut [Step]) {
    if band.reverse || band.w > 20 || crate::tuning::rows() < 2 {
        return;
    }
    let Some(lines) = crate::techniques::room_patterns::packed_rows(board, band.transpose) else {
        return;
    };
    let mut order = vec![0; board.cell_count()];
    for (i, s) in steps.iter().enumerate() {
        order[s.cell] = i;
    }
    let mut tables = vec![Vec::<[u32; 2]>::new(); steps.len()];
    let mut seen = None;
    let mut space = 0;
    for line in lines {
        let keep: Vec<_> = line
            .cells
            .iter()
            .enumerate()
            .filter_map(|(j, c)| c.map(|c| (j, order[c])))
            .collect();
        if keep.is_empty() || line.words.is_empty() {
            return;
        }
        for &(_, i) in &keep {
            if seen.is_some_and(|s| s >= i) {
                return;
            }
            seen = Some(i);
        }
        if crate::tuning::band_trace() > 0 {
            eprintln!(
                "GUIDE\trow={}\tedges={}",
                keep[0].1 / band.w,
                line.words.len()
            );
        }
        let mut words = line.words;
        for (k, (bit, i)) in keep.iter().copied().enumerate() {
            let size = 1 + words.iter().map(|w| w.0).max().unwrap() as usize;
            space += size;
            if space > 6_000_000 {
                return;
            }
            tables[i].resize(size, [u32::MAX; 2]);
            let mut next = 0;
            for (from, mask, to) in &mut words {
                let dest = &mut tables[i][*from as usize][((*mask >> bit) & 1) as usize];
                if k + 1 == keep.len() {
                    if *dest != u32::MAX && *dest != *to {
                        return;
                    }
                    *dest = *to;
                } else if *dest == u32::MAX {
                    *dest = next;
                    next += 1;
                }
                *from = *dest;
            }
        }
    }
    for (step, table) in steps.iter_mut().zip(tables) {
        step.prefix = table;
    }
}

fn label(groups: u128, at: usize) -> u8 {
    ((groups >> (at * 4)) & 15) as u8
}

/// 成分名は境界で初めに現れる順に詰め直す。境界の黒は同じ行で隣り合わず、
/// 幅 26 以下では古い左上を残しても、上段と下段合わせて黒は 14 個以下。
fn normalize(groups: u128, mut parent: [u8; 16]) -> u128 {
    let mut input = groups & !15;
    let mut output = groups & 15;
    // 新しく置いた黒が外周から独立なら既に 2 を割り当ててある。
    let mut next = if output == 2 { 3 } else { 2 };
    while input != 0 {
        let shift = input.trailing_zeros() & !3;
        let old = ((input >> shift) & 15) as usize;
        let name = &mut parent[old];
        if *name == 0 {
            *name = next;
            next += 1;
        }
        output |= u128::from(*name) << shift;
        input &= !(15u128 << shift);
    }
    output
}

impl Step {
    /// 白の直線の仕切りと、黒の木の合流を調べる。
    fn advance(
        &self,
        state: State,
        black: bool,
        packing: Option<(&[u128], bool)>,
    ) -> Option<(State, i32)> {
        let (x, w) = (self.x, self.w);
        let last = x + 1 == w;
        let mut partial = state.partial;
        if !self.prefix.is_empty() {
            partial = self.prefix.get(partial as usize)?[black as usize];
            if partial == u32::MAX {
                return None;
            }
        }
        let g = state.groups;
        let left = x > 0 && g & 15 != 0;
        let up = label(g, w - 1) != 0;
        let ul = label(g, w);
        let mut crossed = state.crossed;
        let mut parent = [0u8; 16];
        parent[1] = 1;
        let mut new = 0u8;
        let along = 1 << w;
        let down = 1 << x;
        if black {
            if self.colour == CellState::White || left || up || self.arcs > 1 {
                return None;
            }
            let ur = if last { 0 } else { label(g, w - 2) };
            // 左上・右上・外周の同じ木に 2 回つないだら白が分断される。
            if (ul != 0 && ul == ur) || (self.arcs != 0 && (ul == 1 || ur == 1)) {
                return None;
            }
            new = if self.arcs != 0 || ul == 1 || ur == 1 {
                1
            } else {
                2
            };
            for old in [ul, ur] {
                if old != 0 {
                    parent[old as usize] = new;
                }
            }
            crossed &= !(down | along);
        } else {
            if self.colour == CellState::Black {
                return None;
            }
            let add = self.borders & !((left as u32) << w | (up as u32) << x);
            if crossed & add != 0 {
                return None;
            }
            crossed |= add;
        }
        let counts = self.counter.advance(state.counts, black)?;
        let mut groups =
            ((g << 4) | u128::from(new)) & ((1u128 << (4 * (w + usize::from(!last)))) - 1);
        let mut cost = 0;
        if let Some((tests, all)) = packing {
            if black {
                cost = 3 * i32::from(all && self.free);
            } else {
                cost = tests.iter().filter(|&&mask| g & mask == 0).count() as i32;
                // 行末なら左上と上が同時に境界を離れるが、黒は高々 1 個。
                // 全盤の木が閉じ、最後の黒が対象内なら、対象だけに制限しても
                // 少なくとも 1 本は外周に届かない木がある。別の木と重複しない。
                let lost = if last && up { label(g, w - 1) } else { ul };
                if lost > 1
                    && (all || self.numbered_out[usize::from(last && up)])
                    && !(0..=w).any(|i| label(groups, i) == lost)
                {
                    cost += 1;
                }
            }
        }
        // 白では列の先頭に 0 が入り、末尾が落ちるだけ。残った成分の初出順も
        // 番号も変わらないので、黒の木が増えたり合流したりするときだけ振り直す。
        if black && (new != 1 || ul > 1 || (!last && label(g, w - 2) > 1)) {
            groups = normalize(groups, parent);
        }
        Some((
            State {
                groups,
                counts,
                crossed: crossed & self.keep,
                partial,
            },
            cost,
        ))
    }
}

/// 1 層だけの索引。同じ大きな状態を表にも複製せず、通し番号で次の層を参照する。
/// ハッシュが衝突したときは必ず状態全体を照合する。
#[derive(Default)]
struct LayerIndex {
    slots: Vec<u32>,
}

impl LayerIndex {
    fn clear(&mut self, count: usize) {
        // 各節点から出る辺は 2 本以下。必ず空きが残るようにする。
        let len = (3 * count).next_power_of_two();
        self.slots.clear();
        self.slots.resize(len, 0);
    }

    #[inline]
    fn add(&mut self, next: &mut Vec<(State, i32)>, child: State, cost: i32) -> u32 {
        let a = (child.groups as u64).wrapping_mul(0x9e3779b97f4a7c15);
        let b = ((child.groups >> 64) as u64 ^ child.counts.rotate_left(27))
            .wrapping_mul(0xc2b2ae3d27d4eb4f);
        let c = ((child.crossed as u64) | ((child.partial as u64) << 32))
            .wrapping_mul(0x165667b19e3779f9);
        let h = a ^ b ^ c;
        let mask = self.slots.len() - 1;
        let mut pos = ((h ^ (h >> 32)) as usize) & mask;
        loop {
            let name = self.slots[pos];
            if name == 0 {
                next.push((child, cost));
                let name = next.len() as u32;
                self.slots[pos] = name;
                return name;
            }
            let (known, best) = &mut next[name as usize - 1];
            if *known == child {
                *best = (*best).min(cost);
                return name;
            }
            pos = (pos + 1) & mask;
        }
    }
}

#[cfg(test)]
mod tests;

enum ResultBand {
    Skipped,
    Broken,
    Done(Vec<(usize, CellState)>),
}

/// 逆向きには、行先が生きているかだけが要る。状態本体を残すのは直近の 2 層だけ。
fn enumerate(board: &Board, model: &AnswerModel, band: Band, work: &mut usize) -> ResultBand {
    scan(board, model, band, work, None)
}

fn scan(
    board: &Board,
    model: &AnswerModel,
    band: Band,
    work: &mut usize,
    diagram: Option<&mut links::Diagram>,
) -> ResultBand {
    if band.w > MAX_WIDTH || band.w == 0 || band.h == 0 {
        return ResultBand::Skipped;
    }
    let Some(mut steps) = steps(board, model, band) else {
        return ResultBand::Skipped;
    };
    let full = steps.len() == board.cell_count() && band.w >= 2 && band.h >= 2;
    let packing = if full {
        let all = Budget::new(board, &steps, true);
        let numbered = Budget::new(board, &steps, false);
        let best = if numbered.limit < all.limit && !board.clue_rooms().is_empty() {
            numbered
        } else {
            all
        };
        if crate::tuning::band_trace() > 0 {
            eprintln!("COST\tall={}\tslack={}", best.all, best.limit);
        }
        if best.limit < 0 {
            return ResultBand::Broken;
        }
        (best.limit <= 40).then_some(best)
    } else {
        None
    };
    let limit = packing.as_ref().map_or(i64::MAX, |p| p.limit);
    if limit <= 4 && band.w >= 14 && board.rooms.iter().any(|room| room.cells.len() >= 140) {
        guide(board, band, &mut steps);
    }
    let mut nodes = vec![(State::default(), 0)];
    let mut edges = Vec::new();
    let mut index = LayerIndex::default();
    let mut next: Vec<(State, i32)> = Vec::new();
    let mut peak = 0;
    for (at, step) in steps.iter().enumerate() {
        if nodes.len() > MAX_LAYER || nodes.len() > *work {
            if crate::tuning::band_trace() != 0 {
                eprintln!("LIMIT\t{band:?}\tat={at}\tpeak={peak}\tleft={work}");
            }
            return ResultBand::Skipped;
        }
        *work -= nodes.len();
        index.clear(nodes.len());
        next.clear();
        let mut layer = Vec::with_capacity(nodes.len());
        let checks = packing.as_ref().map(|p| (p.tests[at].as_slice(), p.all));
        for &(state, penalty) in &nodes {
            let mut children = [0u32; 2];
            for black in [false, true] {
                let Some((child, cost)) = step.advance(state, black, checks) else {
                    continue;
                };
                let value = penalty + cost;
                if i64::from(value) > limit {
                    continue;
                }
                children[black as usize] = index.add(&mut next, child, value);
            }
            layer.push(children);
        }
        if next.is_empty() {
            return ResultBand::Broken;
        }
        peak = peak.max(next.len());
        edges.push(layer);
        std::mem::swap(&mut nodes, &mut next);
    }
    if let Some(graph) = diagram {
        graph.reduce(&band.cells(board), edges, nodes.len());
        return ResultBand::Done(Vec::new());
    }
    let mut live = vec![true; nodes.len() + 1];
    live[0] = false;
    let mut forced = Vec::new();
    for (step, layer) in steps.iter().zip(edges).rev() {
        let mut before = Vec::with_capacity(layer.len() + 1);
        before.push(false);
        let mut white = false;
        let mut black = false;
        for [a, b] in layer {
            let (wa, bb) = (live[a as usize], live[b as usize]);
            white |= wa;
            black |= bb;
            before.push(wa || bb);
        }
        if step.colour == CellState::Unknown && white != black {
            forced.push((
                step.cell,
                if black {
                    CellState::Black
                } else {
                    CellState::White
                },
            ));
        }
        live = before;
    }
    forced.reverse();
    if crate::tuning::band_trace() != 0 {
        let first = forced
            .first()
            .map(|&(cell, value)| (board.position(cell), value));
        eprintln!(
            "BAND\t{band:?}\tpeak={peak}\tleft={work}\tforced={}\t{first:?}",
            forced.len()
        );
    }
    ResultBand::Done(forced)
}

fn write(
    answer: &mut AnswerMethods<'_>,
    cells: Vec<(usize, CellState)>,
    reason: &'static str,
) -> Status {
    let mut status = Status::Stopped;
    for (cell, state) in cells {
        status = merge_status(status, answer.set(cell, state, reason));
        if status == Status::Broken {
            break;
        }
    }
    status
}

fn record_widths(answer: &mut AnswerMethods<'_>, widths: &[usize]) {
    if let Some(recorder) = answer.recorder.as_mut().filter(|r| r.borrow.is_some()) {
        recorder.borrow_band_widths.extend_from_slice(widths);
        recorder.borrow_band_widths.sort_unstable();
        recorder.borrow_band_widths.dedup();
    }
}

/// 縦横の帯を少しずつ重ねる。直前の帯で得た色は次の帯でそのまま使える。
fn strips(answer: &mut AnswerMethods<'_>, width: usize, mut budget: usize) -> Status {
    let board = answer.board;
    let mut status = Status::Stopped;
    for transpose in [false, true] {
        let full = Band::whole(board, transpose);
        if full.w <= width {
            continue;
        }
        let end = full.w - width;
        let mut offsets = vec![0, end];
        offsets.extend((1..end).filter(|i| i % (width / 3).max(1) == 0));
        for offset in offsets {
            let band = Band {
                x: if transpose { 0 } else { offset as i32 },
                y: if transpose { offset as i32 } else { 0 },
                w: width,
                ..full
            };
            let limit = budget.min(if width > 6 && crate::tuning::bands() >= 4 {
                1_250_000
            } else {
                300_000
            });
            if limit == 0 {
                return status;
            }
            let mut work = limit;
            match enumerate(board, answer.answer, band, &mut work) {
                ResultBand::Broken => return Status::Broken,
                ResultBand::Done(forced) => {
                    let written = write(answer, forced, BAND);
                    if written == Status::Advanced {
                        record_widths(answer, &[width]);
                    }
                    status = merge_status(status, written);
                    if status == Status::Broken {
                        return status;
                    }
                }
                ResultBand::Skipped => {}
            }
            budget -= limit - work;
        }
    }
    status
}

/// 幅 6 の帯。
pub fn narrow_bands(answer: &mut AnswerMethods<'_>) -> Status {
    if crate::tuning::bands() < 2 {
        return Status::Stopped;
    }
    let budget = crate::tuning::band_work().min(2_000_000);
    time("band_6", || strips(answer, 6, budget))
}

/// 盤面全体を 1 本の帯として数える。数え切れなければ `None`。
fn whole(answer: &mut AnswerMethods<'_>, band: Band, name: &'static str) -> Option<Status> {
    let mut counted = false;
    let status = time(name, || {
        let mut work = crate::tuning::band_work();
        match enumerate(answer.board, answer.answer, band, &mut work) {
            ResultBand::Skipped => Status::Stopped,
            ResultBand::Broken => {
                counted = true;
                Status::Broken
            }
            ResultBand::Done(forced) => {
                counted = true;
                write(answer, forced, WHOLE_BOARD)
            }
        }
    });
    counted.then_some(status)
}

/// 盤面全体、幅の広い帯、帯どうしの候補の受け渡しを、軽い順に調べる。
pub fn wide_bands(answer: &mut AnswerMethods<'_>) -> Status {
    let mode = crate::tuning::bands();
    if mode == 0 || mode == 2 {
        return Status::Stopped;
    }
    let board = answer.board;
    // 全盤の幅が同じなら、大部屋の行の遷移表を使える向きから読む。
    let mut transpose = board.cols > board.rows;
    if board.cols == board.rows {
        if let Some((id, _)) = board.clue_rooms().into_iter().max_by_key(|&(_, n)| n) {
            let room = board.room(id);
            let b = room.bounds;
            if room.cells.len() >= 140 {
                transpose = b.max_x - b.min_x > b.max_y - b.min_y;
            }
        }
    }
    let band = Band::whole(board, transpose);
    // 数え切れたなら、確定がなくてもここで終える(幅の広い帯は全盤より弱い)。
    if let Some(status) = whole(answer, band, "board") {
        return status;
    }
    if mode >= 4 {
        // 全盤が打ち切られ、未確定が多い盤面では、幅の広い帯も途中で
        // 打ち切られやすい。先に狭い帯をつなぎ、進まなければ広い帯も調べる。
        let early = mode >= 7
            && band.w <= MAX_WIDTH
            && answer.answer.unknown_count() >= board.cell_count() - board.cell_count() / 4;
        if early {
            let status = time("linked", || links::linked_bands(answer));
            if status != Status::Stopped {
                return status;
            }
        }
        let mut result = time("band_10", || strips(answer, 10, 14_000_000));
        if result == Status::Stopped {
            result = time("band_8", || strips(answer, 8, 8_000_000));
        }
        if result != Status::Stopped {
            return result;
        }
        for transpose in [!band.transpose, band.transpose] {
            let other = Band {
                reverse: transpose == band.transpose,
                ..Band::whole(board, transpose)
            };
            if let Some(status) = whole(answer, other, "board_other") {
                return status;
            }
        }
        return if mode >= 5 && !early {
            time("linked", || links::linked_bands(answer))
        } else {
            Status::Stopped
        };
    }
    if mode >= 3 {
        return strips(answer, 8, crate::tuning::band_work());
    }
    Status::Stopped
}

/// 調査用。向きごとに、どの幅から確定が出るかを記録する。解答は変更しない。
pub fn survey(board: &Board, model: &AnswerModel, max_width: usize, budget: usize) {
    for transpose in [false, true] {
        let full = Band::whole(board, transpose);
        for w in 2..=full.w.min(MAX_WIDTH).min(max_width) {
            for offset in 0..=full.w - w {
                let x = if transpose { 0 } else { offset as i32 };
                let y = if transpose { offset as i32 } else { 0 };
                let mut band = Band { x, y, w, ..full };
                let mut work = budget;
                let mut result = enumerate(board, model, band, &mut work);
                if matches!(result, ResultBand::Skipped) {
                    band.reverse = true;
                    work = budget;
                    result = enumerate(board, model, band, &mut work);
                }
                let message = match result {
                    ResultBand::Skipped => "-\t-".to_string(),
                    ResultBand::Broken => "矛盾\t-".to_string(),
                    ResultBand::Done(forced) => {
                        let first = forced
                            .first()
                            .map(|&(c, v)| {
                                let (x, y) = board.position(c);
                                let colour = if v == CellState::Black { "黒" } else { "白" };
                                format!("R{}C{}{colour}", y + 1, x + 1)
                            })
                            .unwrap_or_else(|| "-".to_string());
                        format!("{}\t{first}", forced.len())
                    }
                };
                let axis = if transpose { "行" } else { "列" };
                println!(
                    "STRIP\t{axis}\t{}\t{w}\t{}\t{}\t{message}",
                    offset + 1,
                    band.reverse,
                    budget - work
                );
            }
        }
    }
}
