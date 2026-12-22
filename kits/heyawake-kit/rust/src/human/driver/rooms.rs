use std::collections::HashMap;

use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::techniques::room_patterns::{forced_for_room, Listing, Reach, RoomEvidence, OUTSIDE};

use super::{residual::Residual, Colours, Move, Probe, ResidualRank, Seed, H2, H3, H4, H4L};
use crate::human::attribute::reference;
use crate::human::shape::ShapeKey;

pub(super) const LOCAL_REACH: Reach = Reach {
    per_search: 4_000,
    per_room: 20_000,
    listing: 4_097,
    ..OUTSIDE
};

#[derive(Default)]
struct Local {
    state: Vec<CellState>,
    evidence: Option<RoomEvidence>,
}

pub(super) struct Rooms {
    pub clues: Vec<(usize, i32)>,
    shapes: Vec<Option<Move>>,
    local: Vec<Local>,
    empty: AnswerModel,
}

impl Rooms {
    pub fn new(board: &Board) -> Self {
        let clues = board.clue_rooms();
        Self {
            clues,
            shapes: vec![None; board.rooms.len()],
            local: (0..board.rooms.len()).map(|_| Local::default()).collect(),
            empty: AnswerModel::new(board),
        }
    }

    fn shape_data(board: &Board, room: usize, n: i32) -> Result<Move, ()> {
        let data = board.room(room);
        let bounds = data.bounds;
        let (key, orientations) = ShapeKey::room_orientations(board, room, n);
        let seed = Seed::Room(room);
        let mut neighbours: Vec<_> = data
            .cells
            .iter()
            .flat_map(|&cell| board.neighbours(cell))
            .copied()
            .filter(|&cell| board.room_id(cell) != room)
            .collect();
        neighbours.sort_unstable();
        neighbours.dedup();
        if let Some(row) = reference::lookup(&key) {
            let stage = shape_stage(row.tier.as_deref());
            if let Some(amount) = row.placements {
                if amount == 0 {
                    return Err(());
                }
                let cells = data
                    .cells
                    .iter()
                    .chain(&neighbours)
                    .filter_map(|&cell| {
                        let (x, y) = board.position(cell);
                        let offset = (x - bounds.min_x, y - bounds.min_y);
                        orientations.iter().find_map(|symmetry| {
                            let point = symmetry.point(
                                offset,
                                bounds.max_x - bounds.min_x + 1,
                                bounds.max_y - bounds.min_y + 1,
                            );
                            row.forced.get(&point).map(|&colour| (cell, colour))
                        })
                    })
                    .collect();
                return Ok(Move::new(stage, amount, seed, cells));
            }
        }

        // 表の外の形では、種の太線と盤端だけを残した対照盤面を読む。
        let (outline, seed_room) = outline(board, room, n)?;
        let empty = AnswerModel::new(&outline);
        if let Some(evidence) = forced_for_room(&outline, &empty, seed_room, LOCAL_REACH)? {
            if let Some(amount) = evidence.placements {
                let cells = evidence
                    .forced
                    .into_iter()
                    .filter(|&(cell, _)| {
                        board.room_id(cell) == room || neighbours.binary_search(&cell).is_ok()
                    })
                    .collect();
                return Ok(Move::new(H2 + 2, amount, seed, cells));
            }
        }
        Ok(Move::new(H2 + 2, 0, seed, Vec::new()))
    }

    pub fn shape(&mut self, board: &Board, answer: &AnswerModel, stop: usize) -> Probe {
        self.best_shape(board, answer, stop)
    }

    pub fn best_shape(&mut self, board: &Board, answer: &AnswerModel, stop: usize) -> Probe {
        let mut best = None;
        for &(room, n) in &self.clues {
            if n == 0
                || board
                    .room(room)
                    .cells
                    .iter()
                    .any(|&cell| !answer.is_unknown(cell))
            {
                continue;
            }
            if self.shapes[room].is_none() {
                self.shapes[room] = Some(Self::shape_data(board, room, n)?);
            }
            let fixed = self.shapes[room].as_ref().unwrap();
            if fixed.stage >= stop || fixed.cells.is_empty() {
                continue;
            }
            let cells = fixed
                .cells
                .iter()
                .copied()
                .filter(|&(cell, _)| answer.is_unknown(cell))
                .collect();
            Move::new(fixed.stage, fixed.amount, fixed.seed, cells).offer(board, &mut best);
        }
        Ok(best)
    }

    pub fn shape_round(&mut self, board: &Board, answer: &mut AnswerModel) -> Result<bool, ()> {
        let mut changed = false;
        for &(room, n) in &self.clues {
            if n == 0
                || board
                    .room(room)
                    .cells
                    .iter()
                    .any(|&cell| !answer.is_unknown(cell))
            {
                continue;
            }
            if self.shapes[room].is_none() {
                let fixed = Self::shape_data(board, room, n);
                // X can first encounter this shape inside a metered branch.
                if crate::work::cut() {
                    return Ok(changed);
                }
                self.shapes[room] = Some(fixed?);
            }
            let fixed = self.shapes[room].as_ref().unwrap();
            if fixed.stage == H2 {
                for &(cell, state) in &fixed.cells {
                    let wrote = answer.set(cell, state).map_err(|_| ())?;
                    changed |= wrote;
                }
            }
        }
        Ok(changed)
    }

    fn local(&mut self, board: &Board, answer: &AnswerModel, room: usize) -> Result<&Local, ()> {
        let cells = &board.room(room).cells;
        let local = &mut self.local[room];
        if local.state.len() == cells.len()
            && local
                .state
                .iter()
                .zip(cells)
                .all(|(&colour, &cell)| colour == answer.state(cell))
        {
            return Ok(local);
        }
        let state: Vec<_> = cells.iter().map(|&cell| answer.state(cell)).collect();
        local.evidence = local_evidence(board, &self.empty, room, state.iter().copied(), false)?;
        local.state = state;
        Ok(local)
    }

    pub fn residual_ranked(
        &mut self,
        board: &Board,
        answer: &AnswerModel,
        stop: usize,
        rank: ResidualRank,
    ) -> Probe {
        self.best_residual(board, answer, stop, rank)
    }

    pub fn best_residual(
        &mut self,
        board: &Board,
        answer: &AnswerModel,
        stop: usize,
        rank: ResidualRank,
    ) -> Probe {
        let mut best = None;
        for at in 0..self.clues.len() {
            let (room, _) = self.clues[at];
            let cells = &board.room(room).cells;
            let open = cells
                .iter()
                .filter(|&&cell| answer.is_unknown(cell))
                .count();
            if open == 0 || open == cells.len() {
                continue;
            }
            let Some(local) = &self.local(board, answer, room)?.evidence else {
                continue;
            };
            let Some(amount) = local.placements else {
                continue;
            };
            let mut stage = H3 + amount.saturating_sub(1).min(2);
            if rank == ResidualRank::Above && stage >= stop {
                continue;
            }
            let cells: Colours = local
                .forced
                .iter()
                .copied()
                .filter(|&(cell, _)| answer.is_unknown(cell))
                .collect();
            if cells.is_empty() {
                continue;
            }
            let residual = (rank == ResidualRank::Shape).then(|| {
                let mut ordered = cells.clone();
                ordered.sort_unstable_by_key(|&(cell, _)| cell);
                Residual::new(board, answer, room, &ordered)
            });
            if let Some(shape_stage) = residual.as_ref().and_then(Residual::shape_rank) {
                stage = shape_stage;
            }
            if stage < stop {
                let mut step = Move::new(stage, amount, Seed::Room(room), cells);
                step.residual = residual;
                step.offer(board, &mut best);
            }
        }
        Ok(best)
    }

    pub fn outside(&mut self, board: &Board, answer: &AnswerModel, expanded: bool) -> Probe {
        let mut best = None;
        let mut listing = Listing::new(board, answer)?;
        for at in 0..self.clues.len() {
            let (room, _) = self.clues[at];
            let data = board.room(room);
            if !outside_eligible(&data.cells, answer, expanded) {
                continue;
            }
            let Some(local) = &self.local(board, answer, room)?.evidence else {
                continue;
            };
            let Some(amount) = local.placements else {
                continue;
            };
            if best
                .as_ref()
                .is_some_and(|current: &Move| current.amount < amount)
            {
                continue;
            }
            let Some(actual) = listing.forced(room, LOCAL_REACH)? else {
                continue;
            };
            let cells = actual
                .forced
                .into_iter()
                .filter(|target| answer.is_unknown(target.0) && !local.forced.contains(target))
                .collect();
            Move::new(H4, amount, Seed::Room(room), cells).offer(board, &mut best);
        }
        Ok(best)
    }

    pub fn outside_large(&self, board: &Board, answer: &AnswerModel) -> Probe {
        let reach = Reach {
            min_cells: 12,
            listing: 401,
            ..LOCAL_REACH
        };
        let mut best = None;
        let mut listing = Listing::new(board, answer)?;
        for &(room, _) in &self.clues {
            if board.room(room).cells.len() <= 12 {
                continue;
            }
            if let Some((amount, cells)) = listing.forced_listed(room, reach)? {
                Move::new(H4L, amount, Seed::Room(room), cells).offer(board, &mut best);
            }
        }
        Ok(best)
    }
}

pub(super) fn shape_stage(tier: Option<&str>) -> usize {
    match tier {
        Some("定石") => H2,
        Some("準定石") => H2 + 1,
        _ => H2 + 2,
    }
}

fn outside_eligible(cells: &[usize], answer: &AnswerModel, expanded: bool) -> bool {
    if !expanded && cells.len() > 12 {
        return false;
    }
    let open = cells
        .iter()
        .filter(|&&cell| answer.is_unknown(cell))
        .take(13)
        .count();
    (1..=12).contains(&open)
}

fn local_evidence(
    board: &Board,
    empty: &AnswerModel,
    room: usize,
    state: impl Iterator<Item = CellState>,
    fast: bool,
) -> Result<Option<RoomEvidence>, ()> {
    if !crate::work::spend((board.cell_count() + 3 * board.room(room).cells.len()) as u64) {
        return Ok(None);
    }
    let mut masked = empty.clone();
    for (&cell, state) in board.room(room).cells.iter().zip(state) {
        if state != CellState::Unknown {
            masked.set(cell, state).unwrap();
        }
    }
    if fast {
        Listing::new(board, &masked)?.forced_listed_or_broken(room, LOCAL_REACH)
    } else {
        forced_for_room(board, &masked, room, LOCAL_REACH)
    }
}

type BranchRoomCache = HashMap<Vec<u8>, Result<Option<RoomEvidence>, ()>>;

pub(super) struct RoomRounds {
    cache: HashMap<usize, BranchRoomCache>,
    fast: bool,
}

impl RoomRounds {
    pub fn new(fast: bool) -> Self {
        Self {
            cache: HashMap::new(),
            fast,
        }
    }

    fn local<'a>(
        &'a mut self,
        board: &Board,
        rooms: &Rooms,
        answer: &AnswerModel,
        room: usize,
    ) -> Result<Option<&'a RoomEvidence>, ()> {
        let cells = &board.room(room).cells;
        let state = cells.iter().map(|&cell| answer.state(cell));
        let key: Vec<_> = state.clone().map(|state| state as u8).collect();
        let fast = self.fast;
        self.cache
            .entry(room)
            .or_default()
            .entry(key)
            .or_insert_with(|| local_evidence(board, &rooms.empty, room, state, fast))
            .as_ref()
            .map(Option::as_ref)
            .map_err(|_| ())
    }

    pub fn residual(
        &mut self,
        board: &Board,
        rooms: &Rooms,
        answer: &mut AnswerModel,
    ) -> Result<bool, ()> {
        if !crate::work::spend((2 * board.cell_count() + 8 * rooms.clues.len()) as u64) {
            return Ok(false);
        }
        let mut writes = Vec::new();
        for &(room, _) in &rooms.clues {
            let cells = &board.room(room).cells;
            let open = cells
                .iter()
                .filter(|&&cell| answer.is_unknown(cell))
                .count();
            if open == 0 || open == cells.len() {
                continue;
            }
            if let Some(local) = self.local(board, rooms, answer, room)? {
                if local.placements.is_some() {
                    writes.extend(local.forced.iter().copied());
                }
            }
        }
        apply_writes(answer, writes)
    }

    pub fn outside(
        &mut self,
        board: &Board,
        rooms: &Rooms,
        answer: &mut AnswerModel,
        expanded: bool,
    ) -> Result<bool, ()> {
        let mut writes = Vec::new();
        let mut listing = Listing::new(board, answer)?;
        for &(room, _) in &rooms.clues {
            let cells = &board.room(room).cells;
            if !outside_eligible(cells, answer, expanded) {
                continue;
            }
            let Some(local) = self.local(board, rooms, answer, room)? else {
                continue;
            };
            if local.placements.is_none() {
                continue;
            }
            if let Some(actual) = listing.forced(room, LOCAL_REACH)? {
                writes.extend(
                    actual
                        .forced
                        .into_iter()
                        .filter(|cell| !local.forced.contains(cell)),
                );
            }
        }
        apply_writes(answer, writes)
    }
}

// Gather deductions against the same input, then apply them in scan order.
fn apply_writes(answer: &mut AnswerModel, writes: Colours) -> Result<bool, ()> {
    let mut changed = false;
    for (cell, state) in writes {
        changed |= answer.set(cell, state).map_err(|_| ())?;
    }
    Ok(changed)
}

fn outline(board: &Board, room: usize, want: i32) -> Result<(Board, usize), ()> {
    let seed_border = |a: usize, b: usize| board.room_id(a) == room || board.room_id(b) == room;
    let vertical: Vec<_> = (0..board.rows)
        .flat_map(|y| {
            (0..board.cols - 1).map(move |x| {
                board.has_vertical_border(x, y)
                    && seed_border(board.index(x, y), board.index(x + 1, y))
            })
        })
        .collect();
    let horizontal: Vec<_> = (0..board.rows - 1)
        .flat_map(|y| {
            (0..board.cols).map(move |x| {
                board.has_horizontal_border(x, y)
                    && seed_border(board.index(x, y), board.index(x, y + 1))
            })
        })
        .collect();
    // 外側の連結成分の数は元の部屋数からは決まらない。
    let mut seen = vec![false; board.cell_count()];
    let mut clues = Vec::new();
    let mut seed_room = 0;
    let mut stack = Vec::new();
    for start in 0..board.cell_count() {
        if seen[start] {
            continue;
        }
        if board.room_id(start) == room {
            seed_room = clues.len();
            clues.push(Some(want));
        } else {
            clues.push(None);
        }
        seen[start] = true;
        stack.push(start);
        while let Some(cell) = stack.pop() {
            let (x, y) = board.position(cell);
            for &other in board.neighbours(cell) {
                let (ox, oy) = board.position(other);
                let border = if y == oy {
                    vertical[(y * (board.cols - 1) + x.min(ox)) as usize]
                } else {
                    horizontal[(y.min(oy) * board.cols + x) as usize]
                };
                if !border && !seen[other] {
                    seen[other] = true;
                    stack.push(other);
                }
            }
        }
    }
    Board::new(board.cols, board.rows, vertical, horizontal, clues)
        .map(|outline| (outline, seed_room))
        .map_err(|_| ())
}
