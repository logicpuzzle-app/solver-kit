//! 記事「へやわけ手筋集」の仮想部屋。列挙するのは種の形の配置だけ。
use std::collections::BTreeSet;

use crate::answer_model::CellState::{Black, White};
use crate::board::LineScan;
use crate::profile::probe;
use crate::techniques::{cut_white::white_cuts, room_patterns::Listing};

use super::{river::Context, AnswerModel, Board, Colours, Move, Probe, Seed, H2T};

pub(super) const SAND: usize = H2T + 1;
pub(super) const ZIGZAG: usize = SAND + 1;
pub(super) const COMBINED: usize = ZIGZAG + 1;
pub(super) const CONNECTED: usize = COMBINED + 1;
pub(super) const WHITENING: usize = CONNECTED + 1;
const MAX_STRIP: usize = 16;
const MAX_ROOM_PATTERNS: usize = 8;

pub(super) fn display(stage: usize) -> Option<(u8, &'static str, &'static str)> {
    Some(match stage {
        SAND => (3, "ジグザグサンド", "zigzag_sandwich"),
        ZIGZAG => (3, "三連禁によるジグザグ", "three_room_zigzag"),
        COMBINED => (
            3,
            "分割充填法と即興部屋の組み合わせ",
            "split_packing_improvised_room",
        ),
        CONNECTED => (3, "いずれにせよ分断の回避", "avoid_split_either_way"),
        WHITENING => (4, "三連禁によるホワイトニング", "three_room_whitening"),
        _ => return None,
    })
}

pub(super) fn next(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    if let Some(step) = probe("HV-window", || windows(board, answer))? {
        return Ok(Some(step));
    }
    if let Some(step) = probe("HVb", || combined(board, answer))? {
        return Ok(Some(step));
    }
    if let Some(step) = probe("HVc", || match connected(board, answer, clues)? {
        Some(step) => Ok(Some(step)),
        None => crossing(board, answer),
    })? {
        return Ok(Some(step));
    }
    probe("HVd", || whitening(board, answer))
}

#[derive(Clone)]
struct Strip {
    pairs: Vec<[usize; 2]>,
    seed: Seed,
    stage: usize,
}

impl Strip {
    fn context(&self, kind: &'static str) -> Context {
        Context {
            kind,
            length: self.pairs.len(),
            ..Context::default()
        }
    }

    fn patterns(&self) -> [Colours; 2] {
        [0, 1].map(|parity| {
            self.pairs
                .iter()
                .enumerate()
                .flat_map(|(i, &[a, b])| {
                    if i % 2 == parity {
                        [(a, Black), (b, White)]
                    } else {
                        [(a, White), (b, Black)]
                    }
                })
                .collect()
        })
    }
}

fn lines(board: &Board, vertical: bool) -> &[LineScan] {
    if vertical {
        board.col_lines()
    } else {
        board.row_lines()
    }
}

fn axes(board: &Board, cell: usize, vertical: bool) -> (usize, usize) {
    let (x, y) = board.position(cell);
    if vertical {
        (x as usize, y as usize)
    } else {
        (y as usize, x as usize)
    }
}

fn windows(board: &Board, answer: &AnswerModel) -> Probe {
    let mut strips = Vec::new();
    for vertical in [false, true] {
        let scans = lines(board, vertical);
        if scans.len() < 2 || scans[0].cells.len() < 2 {
            continue;
        }
        let width = scans[0].cells.len();
        let mut pairs = vec![None; board.cell_count()];
        for (id, window) in board.windows().iter().enumerate() {
            let (line, start) = axes(board, window[0], vertical);
            let (end_line, end) = axes(board, *window.last().unwrap(), vertical);
            if line != end_line || window.iter().any(|&c| answer.is_black(c)) {
                continue;
            }
            let mut open = window.iter().copied().filter(|&c| answer.is_unknown(c));
            let (Some(a), Some(b), None) = (open.next(), open.next(), open.next()) else {
                continue;
            };
            let (_, cross) = axes(board, a, vertical);
            if scans[line].cells[cross + 1] == b {
                pairs[line * width + cross] = Some((id, start < cross && end > cross + 1));
            }
        }
        for cross in 0..width - 1 {
            let mut start = 0;
            while start < scans.len() {
                let Some((first, _)) = pairs[start * width + cross] else {
                    start += 1;
                    continue;
                };
                let mut end = start + 1;
                while end < scans.len() && pairs[end * width + cross].is_some() {
                    end += 1;
                }
                if end - start >= 2 {
                    let sand = (start..end).all(|i| pairs[i * width + cross].unwrap().1);
                    strips.push(Strip {
                        pairs: scans[start..end]
                            .iter()
                            .map(|line| [line.cells[cross], line.cells[cross + 1]])
                            .collect(),
                        seed: Seed::Window(first),
                        stage: if sand { SAND } else { ZIGZAG },
                    });
                }
                start = end;
            }
        }
    }
    strips.sort_by_key(|strip| strip.stage);
    for strip in &strips {
        let patterns = strip.patterns();
        if let Some(step) = common(
            board,
            answer,
            strip.stage,
            strip.seed,
            &patterns,
            true,
            strip.context("strip"),
        )? {
            return Ok(Some(step));
        }
    }
    // A nearby second strip can force the phase even when either strip survives alone.
    for (i, a) in strips.iter().enumerate() {
        for b in &strips[i + 1..] {
            if !a.pairs.iter().flatten().any(|&cell| {
                b.pairs.iter().flatten().any(|&other| {
                    let (x, y) = board.position(cell);
                    let (u, v) = board.position(other);
                    (x - u).abs() + (y - v).abs() <= 2
                })
            }) {
                continue;
            }
            let patterns = join(&a.patterns(), &b.patterns());
            if let Some(step) = common(
                board,
                answer,
                b.stage,
                a.seed,
                &patterns,
                true,
                Context {
                    length: a.pairs.len().max(b.pairs.len()),
                    combined: true,
                    ..a.context("two_strips")
                },
            )? {
                return Ok(Some(step));
            }
        }
    }
    Ok(None)
}

fn join(first: &[Colours], second: &[Colours]) -> Vec<Colours> {
    first
        .iter()
        .flat_map(|a| {
            second
                .iter()
                .map(move |b| a.iter().chain(b).copied().collect())
        })
        .collect()
}

// Cells outside the pattern stay unknown unless directly adjacent to its black cells.
fn place(board: &Board, answer: &AnswerModel, pattern: &Colours) -> Option<AnswerModel> {
    let mut state = answer.clone();
    for &(cell, colour) in pattern {
        state.set(cell, colour).ok()?;
    }
    for &(cell, colour) in pattern {
        if colour == Black {
            for &near in board.neighbours(cell) {
                state.set(near, White).ok()?;
            }
        }
    }
    Some(state)
}

fn consistent(board: &Board, state: &AnswerModel) -> bool {
    !board
        .windows()
        .iter()
        .any(|w| w.iter().all(|&cell| state.is_white(cell)))
        && board.rooms.iter().all(|room| {
            let Some(n) = room.clue.filter(|&n| n >= 0) else {
                return true;
            };
            let count = room
                .cells
                .iter()
                .filter(|&&cell| state.is_black(cell))
                .count();
            let capacity = room
                .cells
                .iter()
                .filter(|&&cell| !state.is_white(cell))
                .count();
            if !(count..=capacity).contains(&(n as usize)) {
                return false;
            }
            let b = room.bounds;
            if b.min_x == b.max_x || b.min_y == b.max_y {
                let mut previous_taken = false;
                let upper = room
                    .cells
                    .iter()
                    .filter(|&&cell| {
                        let take = !state.is_white(cell) && !previous_taken;
                        previous_taken = take;
                        take
                    })
                    .count();
                return upper >= n as usize;
            }
            true
        })
        && white_cuts(board, state).is_ok()
}

// Collect the unavoidable white exits, then check single-candidate windows once.
// The extra black cells can extend the diagonal barrier at the ends of the shape.
fn window_ends(board: &Board, state: &AnswerModel) -> Option<AnswerModel> {
    let mut state = state.clone();
    for (cell, cut) in white_cuts(board, &state).ok()?.into_iter().enumerate() {
        if cut {
            state.set(cell, White).ok()?;
        }
    }
    let mut forced = Vec::new();
    for window in board.windows() {
        if window.iter().any(|&cell| state.is_black(cell)) {
            continue;
        }
        let mut open = window
            .iter()
            .copied()
            .filter(|&cell| state.is_unknown(cell));
        match (open.next(), open.next()) {
            (None, _) => return None,
            (Some(cell), None) => forced.push((cell, Black)),
            _ => {}
        }
    }
    place(board, &state, &forced)
}

fn common(
    board: &Board,
    answer: &AnswerModel,
    stage: usize,
    seed: Seed,
    patterns: &[Colours],
    ends: bool,
    context: Context,
) -> Probe {
    let mut shared = None::<Colours>;
    let mut count = 0;
    for pattern in patterns {
        let Some(state) = place(board, answer, pattern) else {
            continue;
        };
        let state = if ends {
            let Some(state) = window_ends(board, &state) else {
                continue;
            };
            state
        } else {
            state
        };
        if !consistent(board, &state) {
            continue;
        }
        count += 1;
        if let Some(cells) = &mut shared {
            cells.retain(|&(cell, colour)| state.state(cell) == colour);
        } else {
            shared = Some(
                state
                    .cells()
                    .iter()
                    .enumerate()
                    .filter_map(|(cell, &colour)| {
                        (answer.is_unknown(cell) && !state.is_unknown(cell))
                            .then_some((cell, colour))
                    })
                    .collect(),
            );
        }
    }
    Ok(shared.filter(|cells| !cells.is_empty()).map(|cells| {
        Context {
            patterns: patterns.len(),
            ..context
        }
        .attach(Move::new(stage, count, seed, cells))
    }))
}

// An independent set takes at most ceil(length/2) from each contiguous run.
// Using both orientations tightens the bound without making it an estimate.
fn capacity(board: &Board, cells: &[usize]) -> usize {
    [false, true]
        .into_iter()
        .map(|vertical| {
            let mut coords: Vec<_> = cells
                .iter()
                .map(|&cell| axes(board, cell, vertical))
                .collect();
            coords.sort_unstable();
            let mut previous = None;
            let mut take = false;
            let mut bound = 0;
            for (line, pos) in coords {
                if previous != pos.checked_sub(1).map(|p| (line, p)) || pos == 0 {
                    take = true;
                }
                bound += usize::from(take);
                take = !take;
                previous = Some((line, pos));
            }
            bound
        })
        .min()
        .unwrap()
}

fn combined(board: &Board, answer: &AnswerModel) -> Probe {
    let mut listing = Listing::new_local(board, answer)?;
    for vertical in [false, true] {
        let scans = lines(board, vertical);
        let width = scans[0].cells.len();
        for cross in 0..width.saturating_sub(1) {
            // Consider unions starting and ending at a change of the two room IDs.
            let mut runs: Vec<(usize, usize, [usize; 2])> = Vec::new();
            for (i, line) in scans.iter().enumerate() {
                let ids = [
                    board.room_id(line.cells[cross]),
                    board.room_id(line.cells[cross + 1]),
                ];
                if let Some(run) = runs.last_mut().filter(|r| r.2 == ids) {
                    run.1 = i + 1;
                } else {
                    runs.push((i, i + 1, ids));
                }
            }
            for (i, &(start, _, _)) in runs.iter().enumerate() {
                let mut rooms = BTreeSet::new();
                for &(_, end, ids) in &runs[i..] {
                    let len = end - start;
                    if len > MAX_STRIP
                        || ids
                            .iter()
                            .any(|&room| board.room(room).clue.is_none_or(|n| n <= 0))
                    {
                        break;
                    }
                    rooms.extend(ids);
                    if rooms.len() < 2 || len < 2 {
                        continue;
                    }
                    if rooms.len() > 4 {
                        break;
                    }
                    let pairs: Vec<_> = scans[start..end]
                        .iter()
                        .map(|line| [line.cells[cross], line.cells[cross + 1]])
                        .collect();
                    if pairs.iter().flatten().all(|&cell| !answer.is_unknown(cell)) {
                        continue;
                    }
                    let lower = rooms
                        .iter()
                        .map(|&room| {
                            let data = board.room(room);
                            let outside: Vec<_> = data
                                .cells
                                .iter()
                                .copied()
                                .filter(|&c| {
                                    let (line, offset) = axes(board, c, vertical);
                                    !(start <= line
                                        && line < end
                                        && (cross..=cross + 1).contains(&offset))
                                        && !answer.is_white(c)
                                })
                                .collect();
                            (data.clue.unwrap() as usize).saturating_sub(capacity(board, &outside))
                        })
                        .sum::<usize>();
                    if lower != len {
                        continue;
                    }
                    let strip = Strip {
                        pairs,
                        seed: Seed::Room(*rooms.first().unwrap()),
                        stage: COMBINED,
                    };
                    let mut patterns = strip.patterns().to_vec();
                    for &room in &rooms {
                        if board
                            .room(room)
                            .cells
                            .iter()
                            .all(|c| strip.pairs.iter().any(|p| p.contains(c)))
                        {
                            continue;
                        }
                        if patterns.len() >= 16 {
                            break;
                        }
                        if let Some(completion) = listing.local_patterns(
                            room,
                            board.room(room).clue.unwrap(),
                            MAX_ROOM_PATTERNS,
                            4_000,
                        )? {
                            patterns = join(&patterns, &completion)
                                .into_iter()
                                .filter(|p| place(board, answer, p).is_some())
                                .collect();
                        }
                    }
                    if let Some(step) = common(
                        board,
                        answer,
                        strip.stage,
                        strip.seed,
                        &patterns,
                        true,
                        Context {
                            rooms: rooms.len(),
                            ..strip.context("packing")
                        },
                    )? {
                        return Ok(Some(step));
                    }
                }
            }
        }
    }
    Ok(None)
}

fn connected(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    let edge = |room: usize, n: i32| {
        let data = board.room(room);
        let b = data.bounds;
        let w = b.max_x - b.min_x + 1;
        let h = b.max_y - b.min_y + 1;
        let length = w.max(h);
        length >= 3
            && length <= 2 * n
            && length >= 2 * n - 1
            && length <= 24
            && ((w == 1 && (b.min_x == 0 || b.max_x == board.cols - 1))
                || (h == 1 && (b.min_y == 0 || b.max_y == board.rows - 1)))
            && data.cells.iter().any(|&cell| answer.is_unknown(cell))
    };
    let mut candidates = clues
        .iter()
        .copied()
        .filter(|&(room, n)| edge(room, n))
        .peekable();
    if candidates.peek().is_none() {
        return Ok(None);
    }
    let mut listing = Listing::new_local(board, answer)?;
    for (room, n) in candidates {
        let Some(choices) = listing.local_patterns(room, n, 12, 4_000)? else {
            continue;
        };
        if choices.len() <= 1 {
            continue;
        }
        if let Some(step) = common(
            board,
            answer,
            CONNECTED,
            Seed::Room(room),
            &choices,
            true,
            Context {
                kind: "edge_room",
                rooms: 1,
                length: board.room(room).cells.len(),
                ..Context::default()
            },
        )? {
            return Ok(Some(step));
        }
        let neighbours: BTreeSet<_> = board
            .room(room)
            .cells
            .iter()
            .flat_map(|&cell| board.neighbours(cell))
            .map(|&cell| board.room_id(cell))
            .filter(|&other| other != room)
            .collect();
        for other in neighbours {
            let data = board.room(other);
            let Some(n) = data.clue.filter(|&n| n > 0) else {
                continue;
            };
            if data.cells.len() > 16 || data.cells.iter().all(|&c| !answer.is_unknown(c)) {
                continue;
            }
            let Some(other_choices) = listing.local_patterns(other, n, 8, 4_000)? else {
                continue;
            };
            let choices = join(&choices, &other_choices);
            if let Some(step) = common(
                board,
                answer,
                CONNECTED,
                Seed::Room(room),
                &choices,
                true,
                Context {
                    kind: "two_rooms",
                    rooms: 2,
                    length: board.room(room).cells.len(),
                    combined: true,
                    ..Context::default()
                },
            )? {
                return Ok(Some(step));
            }
        }
    }
    Ok(None)
}

// Two window choices meeting at an elbow. The diagonal boundary can be
// breached only in placements in which the white cells still have a path.
fn crossing(board: &Board, answer: &AnswerModel) -> Probe {
    let mut across = vec![Vec::new(); board.cell_count()];
    let mut along = vec![Vec::new(); board.cell_count()];
    for (id, window) in board.windows().iter().enumerate() {
        if window.iter().any(|&c| answer.is_black(c)) {
            continue;
        }
        let mut open = window.iter().copied().filter(|&c| answer.is_unknown(c));
        let (Some(a), Some(b), None) = (open.next(), open.next(), open.next()) else {
            continue;
        };
        let side = if board.position(a).1 == board.position(b).1 {
            &mut across
        } else {
            &mut along
        };
        side[a].push((id, b));
        side[b].push((id, a));
    }
    for (joint, (across, along)) in across.iter().zip(&along).enumerate() {
        for &(id, a) in across {
            for &(_, b) in along {
                let mut patterns = Vec::new();
                let mut cut = false;
                for mask in 1_u8..8 {
                    if mask & 1 == 0 && mask != 6 {
                        continue;
                    }
                    let pattern = [joint, a, b]
                        .into_iter()
                        .enumerate()
                        .map(|(i, cell)| (cell, if mask & (1 << i) != 0 { Black } else { White }))
                        .collect();
                    let Some(trial) = place(board, answer, &pattern) else {
                        continue;
                    };
                    if white_cuts(board, &trial).is_err() {
                        cut = true;
                    } else {
                        patterns.push(pattern);
                    }
                }
                if cut {
                    if let Some(step) = common(
                        board,
                        answer,
                        CONNECTED,
                        Seed::Window(id),
                        &patterns,
                        false,
                        Context {
                            kind: "crossing",
                            ..Context::default()
                        },
                    )? {
                        return Ok(Some(step));
                    }
                }
            }
        }
    }
    Ok(None)
}

fn whitening(board: &Board, answer: &AnswerModel) -> Probe {
    use std::collections::BTreeMap;

    for vertical in [false, true] {
        let mut groups = BTreeMap::<[usize; 3], Vec<usize>>::new();
        for (id, window) in board.windows().iter().enumerate() {
            if window.len() < 3 {
                continue;
            }
            let (line, _) = axes(board, window[0], vertical);
            if axes(board, *window.last().unwrap(), vertical).0 != line {
                continue;
            }
            let mut sequence = window.iter().map(|&cell| board.room_id(cell));
            let a = sequence.next().unwrap();
            let Some(b) = sequence.find(|&room| room != a) else {
                continue;
            };
            let c = board.room_id(*window.last().unwrap());
            if a == c || c == b {
                continue;
            }
            let has_clue = |room| board.room(room).clue.is_some_and(|n| n >= 0);
            let unnumbered = [a, b, c]
                .into_iter()
                .filter(|&room| !has_clue(room))
                .count();
            if unnumbered > 1 || !has_clue(b) {
                continue;
            }
            groups.entry([a, b, c]).or_default().push(id);
        }
        let groups: Vec<_> = groups
            .into_iter()
            .filter(|(_, ids)| ids.len() >= 2)
            .collect();
        for (i, (rooms, ids)) in groups.iter().enumerate() {
            if let Some(step) = whitening_group(board, answer, rooms, ids) {
                return Ok(Some(step));
            }
            for (other, next) in &groups[i + 1..] {
                if !rooms.iter().any(|room| other.contains(room)) {
                    continue;
                }
                let rooms: BTreeSet<_> = rooms.iter().chain(other).copied().collect();
                if rooms
                    .iter()
                    .any(|&room| board.room(room).clue.is_none_or(|n| n < 0))
                {
                    continue;
                }
                let ids: Vec<_> = ids.iter().chain(next).copied().collect();
                if let Some(step) =
                    whitening_group(board, answer, &rooms.into_iter().collect::<Vec<_>>(), &ids)
                {
                    return Ok(Some(step));
                }
            }
        }
    }
    Ok(None)
}

fn whitening_group(
    board: &Board,
    answer: &AnswerModel,
    rooms: &[usize],
    ids: &[usize],
) -> Option<Move> {
    let mut inside = BTreeSet::new();
    for &id in ids {
        for &cell in &board.windows()[id] {
            if !inside.insert(cell) || !rooms.contains(&board.room_id(cell)) {
                return None;
            }
        }
    }
    let mut bound = 0;
    let mut colours = Vec::new();
    for &room in rooms {
        let data = board.room(room);
        if let Some(n) = data.clue.filter(|&n| n >= 0) {
            bound += n as usize;
            colours.extend(
                data.cells
                    .iter()
                    .copied()
                    .filter(|&c| !inside.contains(&c) && answer.is_unknown(c))
                    .map(|c| (c, White)),
            );
        } else {
            let available: Vec<_> = data
                .cells
                .iter()
                .copied()
                .filter(|&c| inside.contains(&c) && !answer.is_white(c))
                .collect();
            let limit = capacity(board, &available);
            bound += limit;
            // In a tight group, this unnumbered support must also reach its own bound.
            if available.len() <= 24 {
                for &cell in &available {
                    if !answer.is_unknown(cell) {
                        continue;
                    }
                    let other: Vec<_> = available.iter().copied().filter(|&c| c != cell).collect();
                    if capacity(board, &other) < limit {
                        colours.push((cell, Black));
                    }
                    let other: Vec<_> = other
                        .into_iter()
                        .filter(|c| !board.neighbours(cell).contains(c))
                        .collect();
                    if 1 + capacity(board, &other) < limit {
                        colours.push((cell, White));
                    }
                }
            }
        }
    }
    if bound != ids.len() {
        return None;
    }
    for &id in ids {
        let w = &board.windows()[id];
        if w.iter().any(|&c| answer.is_black(c)) {
            colours.extend(
                w.iter()
                    .copied()
                    .filter(|&c| answer.is_unknown(c))
                    .map(|c| (c, White)),
            );
        }
    }
    colours.sort_unstable_by_key(|&(c, _)| c);
    colours.dedup();
    if colours.is_empty() || colours.windows(2).any(|c| c[0].0 == c[1].0) {
        return None;
    }
    let context = Context {
        kind: "count",
        rooms: rooms.len(),
        combined: rooms.len() > 3,
        ..Context::default()
    };
    Some(context.attach(Move::new(
        WHITENING,
        ids.len(),
        Seed::Window(ids[0]),
        colours,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzlink::decode_url;

    fn position(
        code: &str,
        marks: &[(usize, crate::answer_model::CellState)],
    ) -> (Board, AnswerModel) {
        let board = decode_url(code).unwrap();
        let mut answer = AnswerModel::new(&board);
        for &(index, state) in marks {
            answer.set(index, state).unwrap();
        }
        (board, answer)
    }

    fn assert_move(
        step: Option<Move>,
        stage: usize,
        cell: usize,
        colour: crate::answer_model::CellState,
    ) {
        let step = step.expect("expected a deduction");
        assert_eq!(step.stage, stage);
        assert!(step.cells.contains(&(cell, colour)), "{:?}", step.cells);
    }

    #[test]
    fn sand_needs_the_second_flank() {
        let (board, mut answer) = position("heyawake/8/7/mlldbaqmlk0c000000200g0h0g", &[]);
        for &(room, n) in &board.clue_rooms() {
            assert_eq!(n, 0);
            for &cell in &board.room(room).cells {
                answer.set(cell, White).unwrap();
            }
        }
        assert_move(windows(&board, &answer).unwrap(), SAND, 18, Black);

        let (board, mut answer) = position("heyawake/8/7/mlldbaqmlk0c00000020h0h0g", &[]);
        for (room, _) in board.clue_rooms() {
            for &cell in &board.room(room).cells {
                answer.set(cell, White).unwrap();
            }
        }
        assert!(windows(&board, &answer).unwrap().is_none());
    }

    #[test]
    fn zigzag_needs_two_borders_per_window() {
        let marks: Vec<_> = (25..30).map(|cell| (cell, White)).collect();
        let (board, answer) = position("heyawake/8/6/00110000001u7o000h", &marks);
        assert_move(windows(&board, &answer).unwrap(), ZIGZAG, 3, White);
        let (board, answer) = position("heyawake/8/6/00118800001u00v00h", &marks);
        assert!(windows(&board, &answer).unwrap().is_none());
    }

    #[test]
    fn combined_needs_a_tight_lower_bound() {
        let (board, answer) = position("heyawake/7/6/0035i00001s03o0g13", &[]);
        assert_move(combined(&board, &answer).unwrap(), COMBINED, 10, White);
        let (board, answer) = position("heyawake/7/6/0035i00001s03o0g12", &[]);
        assert!(combined(&board, &answer).unwrap().is_none());
    }

    #[test]
    fn connected_edge_needs_the_interior_wall() {
        let (board, answer) = position("heyawake/10/5/000001a81000000fug4", &[]);
        assert_move(
            connected(&board, &answer, &board.clue_rooms()).unwrap(),
            CONNECTED,
            43,
            Black,
        );
        let (board, answer) = position("heyawake/10/5/000001281000000fug4", &[]);
        let step = connected(&board, &answer, &board.clue_rooms()).unwrap();
        assert!(step.is_none_or(|m| m.cells.iter().all(|&(cell, _)| cell != 43)));
    }

    #[test]
    fn crossing_needs_the_second_black_at_the_edge() {
        let code = "heyawake/5/5/03g00cc0i";
        let (board, answer) = position(code, &[(7, White), (10, White), (15, Black), (23, Black)]);
        // H1b supplies the neighbours of the two known black cells.
        let mut answer = answer;
        for cell in [15, 23] {
            for &near in board.neighbours(cell) {
                answer.set(near, White).unwrap();
            }
        }
        assert_move(crossing(&board, &answer).unwrap(), CONNECTED, 12, Black);
        let (board, mut answer) = position(code, &[(7, White), (10, White), (15, Black)]);
        for &near in board.neighbours(15) {
            answer.set(near, White).unwrap();
        }
        assert!(crossing(&board, &answer).unwrap().is_none());
    }

    #[test]
    fn whitening_requires_equal_upper_and_lower_bounds() {
        let (board, answer) = position("heyawake/11/6/00iiiiiiii00fu0000000vsg211", &[]);
        assert_move(whitening(&board, &answer).unwrap(), WHITENING, 12, White);
        let (board, answer) = position("heyawake/11/6/00iiiiiiii00fu0000000vsg311", &[]);
        let step = whitening(&board, &answer).unwrap();
        assert!(step.is_none_or(|m| m.cells.iter().all(|&(cell, _)| cell != 12)));
        let (board, answer) = position("heyawake/6/6/0tttt0f0000uh11", &[]);
        assert_move(whitening(&board, &answer).unwrap(), WHITENING, 10, White);
        let (board, answer) = position("heyawake/6/6/0tttt0f0000uh12", &[]);
        assert!(whitening(&board, &answer).unwrap().is_none());
    }
}
