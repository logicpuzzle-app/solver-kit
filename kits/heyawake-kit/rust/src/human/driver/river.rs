//! 川を横切る窓、角の川への接地、端の小川の黒数制約。
use crate::answer_model::CellState::{Black, White};
use crate::profile::probe;
use crate::techniques::room_patterns::Listing;

use super::{virtual_rooms, AnswerModel, Board, Colours, Move, Probe, Seed};

pub(super) const TRANSVERSE: usize = virtual_rooms::WHITENING + 1;
pub(super) const GROUND: usize = TRANSVERSE + 1;
pub(super) const CREEK: usize = GROUND + 1;

pub(super) fn display(stage: usize) -> Option<(u8, &'static str, &'static str)> {
    match stage {
        TRANSVERSE => Some((3, "川の伝播", "river_propagation")),
        GROUND => Some((4, "角の川定理", "corner_river_theorem")),
        CREEK => Some((4, "端の小川", "edge_creek")),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Context {
    pub kind: &'static str,
    pub length: usize,
    pub rooms: usize,
    pub patterns: usize,
    pub combined: bool,
}

impl Context {
    pub(super) fn json(self) -> String {
        format!(
            ",\"context\":{{\"kind\":\"{}\",\"length\":{},\"rooms\":{},\"patterns\":{},\"combined\":{}}}",
            self.kind, self.length, self.rooms, self.patterns, self.combined,
        )
    }

    pub(super) fn attach(self, mut step: Move) -> Move {
        step.context = Some(self);
        step
    }
}

pub(super) fn shape_level(stage: usize, base: u8, context: Option<Context>) -> u8 {
    let Some(context) = context else { return base };
    match stage {
        virtual_rooms::ZIGZAG if context.combined => 5,
        virtual_rooms::COMBINED if context.patterns > 2 => 4,
        virtual_rooms::CONNECTED if context.rooms > 0 => 5,
        TRANSVERSE if context.length == 3 => 5,
        TRANSVERSE => 4,
        GROUND if context.kind != "contact" => 5,
        _ => base,
    }
}

#[derive(Clone, Copy)]
struct Transfer {
    start: usize,
    end: usize,
    distance: usize,
    edge: bool,
}

#[derive(Clone, Copy)]
struct Edge {
    vertical: bool,
    reverse: bool,
}

impl Edge {
    fn lines(self, board: &Board) -> &[crate::board::LineScan] {
        if self.vertical {
            board.col_lines()
        } else {
            board.row_lines()
        }
    }

    fn cell(self, board: &Board, depth: usize, along: usize) -> usize {
        let lines = self.lines(board);
        lines[if self.reverse {
            lines.len() - 1 - depth
        } else {
            depth
        }]
        .cells[along]
    }

    fn wall(self, board: &Board, depth: usize, along: usize) -> bool {
        let lines = self.lines(board);
        let a = if self.reverse {
            lines.len() - 2 - depth
        } else {
            depth
        };
        if self.vertical {
            board.has_vertical_border(a as i32, along as i32)
        } else {
            board.has_horizontal_border(along as i32, a as i32)
        }
    }

    fn stripe(self, board: &Board, depth: usize, along: usize) -> Option<usize> {
        let room = board.room_id(self.cell(board, depth, along));
        let bounds = board.room(room).bounds;
        let thin = if self.vertical {
            bounds.min_x == bounds.max_x
        } else {
            bounds.min_y == bounds.max_y
        };
        (thin && board.room(room).clue.is_none_or(|n| n < 0)).then_some(room)
    }
}

const EDGES: [Edge; 4] = [
    Edge {
        vertical: false,
        reverse: false,
    },
    Edge {
        vertical: false,
        reverse: true,
    },
    Edge {
        vertical: true,
        reverse: false,
    },
    Edge {
        vertical: true,
        reverse: true,
    },
];

struct Corner {
    length: usize,
    cells: Vec<usize>,
}

struct Gap {
    window: [usize; 3],
    ground: GroundModel,
    room_choices: Vec<(usize, i32)>,
    length: usize,
}

struct Creek {
    room: usize,
    clue: usize,
    groups: Vec<[usize; 4]>,
    length: usize,
}

#[derive(Default)]
pub(super) struct Geometry {
    transfers: Vec<Transfer>,
    corners: Vec<Corner>,
    creeks: Vec<Creek>,
    near: Vec<usize>,
    ground_models: Vec<GroundModel>,
    gaps: Vec<Gap>,
    numbered: Vec<(usize, i32)>,
}

impl Geometry {
    pub(super) fn new(board: &Board) -> Self {
        let mut geometry = Self {
            transfers: transfers(board),
            ..Self::default()
        };
        for edge in EDGES {
            geometry.corners.extend(corners(board, edge));
            geometry.gaps.extend(gaps(board, edge));
            geometry.creeks.extend(creeks(board, edge));
        }
        if !geometry.corners.is_empty() {
            let mut near = vec![false; board.cell_count()];
            for corner in &geometry.corners {
                for &cell in &corner.cells {
                    near[cell] = true;
                    for &other in board.diagonals(cell) {
                        near[other] = true;
                    }
                }
            }
            geometry.numbered = board
                .clue_rooms()
                .into_iter()
                .filter(|&(room, n)| {
                    let cells = &board.room(room).cells;
                    n > 0 && cells.len() <= 20 && cells.iter().any(|&cell| near[cell])
                })
                .collect();
            geometry.near = (0..near.len()).filter(|&cell| near[cell]).collect();
            geometry.ground_models = GroundModel::for_corners(board, &geometry.corners);
        }
        geometry
    }

    pub(super) fn next(&self, board: &Board, answer: &AnswerModel) -> Probe {
        if let Some(step) = probe("HRt", || Ok(self.transverse(answer)))? {
            return Ok(Some(step));
        }
        if !self.corners.is_empty() || !self.gaps.is_empty() {
            if let Some(step) = probe("HRg", || {
                Ok(self
                    .incomplete(board, answer)
                    .or_else(|| self.ground(board, answer)))
            })? {
                return Ok(Some(step));
            }
        }
        probe("HRe", || Ok(self.creek(board, answer)))
    }

    fn transverse(&self, answer: &AnswerModel) -> Option<Move> {
        for &Transfer {
            start,
            end,
            distance,
            edge,
        } in &self.transfers
        {
            let target = match distance {
                2 if answer.is_black(start) && answer.is_unknown(end) => (end, White),
                3 if answer.is_black(start) && answer.is_unknown(end) => (end, Black),
                3 if answer.is_white(end) && answer.is_unknown(start) => (start, White),
                _ => continue,
            };
            let source = if target.0 == end { start } else { end };
            let context = Context {
                kind: if edge { "edge" } else { "interior" },
                length: distance,
                ..Context::default()
            };
            return Some(context.attach(Move::new(
                TRANSVERSE,
                distance,
                Seed::Cell(source),
                vec![target],
            )));
        }
        None
    }

    fn ground(&self, board: &Board, answer: &AnswerModel) -> Option<Move> {
        if self.corners.is_empty() {
            return None;
        }
        let models = &self.ground_models;
        let facts = answer.cells().to_vec();
        let cells: Colours = self
            .near
            .iter()
            .copied()
            .filter(|&cell| {
                answer.is_unknown(cell)
                    && models.iter().any(|model| {
                        model.boundary.binary_search(&cell).is_ok()
                            && model.broken(board, &facts, &[(cell, Black)])
                    })
            })
            .map(|cell| (cell, White))
            .collect();
        let context = Context {
            kind: "contact",
            length: self
                .corners
                .iter()
                .map(|corner| corner.length)
                .max()
                .unwrap(),
            ..Context::default()
        };
        if let Some(&(cell, _)) = cells.first() {
            return Some(context.attach(Move::new(GROUND, 1, Seed::Cell(cell), cells)));
        }

        if let Some(step) = self.flow(board, answer, context) {
            return Some(step);
        }
        let mut listing = Listing::new_local(board, answer).ok()?;
        for &(room, clue) in &self.numbered {
            if !board
                .room(room)
                .cells
                .iter()
                .any(|&cell| answer.is_unknown(cell))
            {
                continue;
            }
            let Some(choices) = listing.local_patterns(room, clue, 48, 8_000).ok()? else {
                continue;
            };
            let kept: Vec<_> = choices
                .iter()
                .filter(|pattern| {
                    !models
                        .iter()
                        .any(|model| model.broken(board, &facts, pattern))
                })
                .collect();
            let Some(first) = kept.first() else { continue };
            if kept.len() == choices.len() {
                continue;
            }
            let cells: Colours = first
                .iter()
                .copied()
                .filter(|&(cell, color)| {
                    answer.is_unknown(cell) && kept.iter().all(|p| p.contains(&(cell, color)))
                })
                .collect();
            if !cells.is_empty() {
                return Some(
                    Context {
                        kind: "room",
                        rooms: 1,
                        patterns: choices.len(),
                        ..context
                    }
                    .attach(Move::new(
                        GROUND,
                        choices.len(),
                        Seed::Room(room),
                        cells,
                    )),
                );
            }
        }
        None
    }

    fn incomplete(&self, board: &Board, answer: &AnswerModel) -> Option<Move> {
        for gap in &self.gaps {
            let cells: Colours = gap
                .window
                .iter()
                .copied()
                .filter(|&c| answer.is_unknown(c))
                .map(|c| (c, White))
                .collect();
            if cells.is_empty() || gap.window.iter().any(|&c| answer.is_black(c)) {
                continue;
            }
            let mut tested = 0;
            let violates = |pattern: &Colours, count: &mut usize| {
                gap.window
                    .iter()
                    .copied()
                    .filter(|&cell| !answer.is_white(cell))
                    .all(|cell| {
                        *count += 1;
                        let mut facts = pattern.clone();
                        facts.push((cell, Black));
                        conflict(board, answer, &facts, &gap.ground)
                    })
            };
            let mut forced = violates(&Vec::new(), &mut tested);
            let mut rooms = 0;
            if !forced {
                let mut listing = Listing::new_local(board, answer).ok()?;
                for &(room, clue) in &gap.room_choices {
                    let Some(patterns) = listing.local_patterns(room, clue, 24, 4_000).ok()? else {
                        continue;
                    };
                    if !patterns.is_empty() && patterns.iter().all(|p| violates(p, &mut tested)) {
                        forced = true;
                        rooms = 1;
                        break;
                    }
                }
            }
            if forced {
                return Some(
                    Context {
                        kind: "incomplete",
                        length: gap.length,
                        rooms,
                        patterns: tested,
                        ..Context::default()
                    }
                    .attach(Move::new(
                        GROUND,
                        tested,
                        Seed::Cell(gap.window[0]),
                        cells,
                    )),
                );
            }
        }
        None
    }

    // A black forces a diagonal continuation through the three-cell
    // window in the next slice. Find routes entirely on opposite sides
    // of its slice, so the two routes cannot merge before reaching ground.
    fn flow(&self, board: &Board, answer: &AnswerModel, context: Context) -> Option<Move> {
        for vertical in [false, true] {
            let forward = Edge {
                vertical,
                reverse: false,
            };
            let backward = Edge {
                vertical,
                reverse: true,
            };
            let lines = forward.lines(board);
            if lines.len() < 3 || lines[0].cells.len() < 3 {
                continue;
            }
            let a = self.directed_ground(board, answer, forward);
            let b = self.directed_ground(board, answer, backward);
            let cells: Colours = (0..board.cell_count())
                .filter(|&cell| {
                    answer.is_unknown(cell)
                        && (a[cell] & 1 != 0 && b[cell] & 2 != 0
                            || a[cell] & 2 != 0 && b[cell] & 1 != 0)
                })
                .map(|cell| (cell, White))
                .collect();
            if let Some(&(cell, _)) = cells.first() {
                return Some(
                    Context {
                        kind: "flow",
                        ..context
                    }
                    .attach(Move::new(GROUND, 2, Seed::Cell(cell), cells)),
                );
            }
        }
        None
    }

    fn directed_ground(&self, board: &Board, answer: &AnswerModel, flow: Edge) -> Vec<u8> {
        let lines = flow.lines(board);
        let count = board.cell_count();
        let width = lines[0].cells.len();
        let depth_of = |cell| {
            let (x, y) = board.position(cell);
            let depth = if flow.vertical { x } else { y } as usize;
            if flow.reverse {
                lines.len() - 1 - depth
            } else {
                depth
            }
        };
        // The minimum forward coordinate along a certified route. Prefer
        // the largest lower bound. The second bound requires a corner proof.
        let mut floors = vec![[None; 2]; count];
        for corner in &self.corners {
            let floor = corner.cells.iter().map(|&cell| depth_of(cell)).min();
            for &cell in &corner.cells {
                for bound in &mut floors[cell] {
                    *bound = (*bound).max(floor);
                }
            }
        }
        let mut found = vec![0; count];
        let cross = Edge {
            vertical: !flow.vertical,
            reverse: false,
        };
        for depth in (0..lines.len()).rev() {
            for along in 0..width {
                let cell = flow.cell(board, depth, along);
                if answer.is_white(cell) {
                    continue;
                }
                let mut next = [None; 2];
                if depth + 1 < lines.len() {
                    let neighbors = [
                        along.checked_sub(1),
                        (along + 1 < width).then_some(along + 1),
                    ]
                    .into_iter()
                    .flatten()
                    .map(|i| flow.cell(board, depth + 1, i))
                    .filter(|&other| !answer.is_white(other))
                    .collect::<Vec<_>>();
                    let actual = depth_of(flow.cell(board, depth + 1, 0));
                    let line = if flow.reverse {
                        lines.len() - 1 - actual
                    } else {
                        actual
                    };
                    let window = along > 0
                        && along + 1 < width
                        && cross.wall(board, along - 1, line)
                        && cross.wall(board, along, line);
                    for (i, bound) in next.iter_mut().enumerate() {
                        if window && !neighbors.is_empty() {
                            *bound = neighbors
                                .iter()
                                .map(|&other| floors[other][i])
                                .min()
                                .flatten();
                        }
                        for &other in neighbors.iter().filter(|&&other| answer.is_black(other)) {
                            *bound = (*bound).max(floors[other][i]);
                        }
                        if bound.is_some_and(|floor| floor > depth) {
                            found[cell] |= 1 << i;
                        }
                    }
                }
                if board.border_arcs(cell) > 0 {
                    floors[cell][0] = Some(depth);
                }
                for (bound, next) in floors[cell].iter_mut().zip(next) {
                    *bound = (*bound).max(next.map(|floor| floor.min(depth)));
                }
            }
        }
        found
    }

    fn creek(&self, board: &Board, answer: &AnswerModel) -> Option<Move> {
        for creek in &self.creeks {
            // Equal-length blocks in order: the earliest start gives a maximum
            // disjoint packing. Trying every starting block also checks overlaps.
            for (i, first) in creek.groups.iter().enumerate() {
                let mut union = first.to_vec();
                for next in &creek.groups[i + 1..] {
                    if !union.contains(&next[0]) {
                        union.extend(next);
                    }
                }
                let blocks = union.len() / 4;
                let room = &board.room(creek.room).cells;
                let known_outside = room
                    .iter()
                    .filter(|c| !union.contains(c) && answer.is_black(**c))
                    .count();
                if blocks + known_outside != creek.clue {
                    continue;
                }
                let cells: Colours = room
                    .iter()
                    .copied()
                    .filter(|c| !union.contains(c) && answer.is_unknown(*c))
                    .map(|c| (c, White))
                    .collect();
                if !cells.is_empty() {
                    return Some(
                        Context {
                            kind: "edge_count",
                            length: creek.length,
                            rooms: 3,
                            combined: blocks > 1,
                            ..Context::default()
                        }
                        .attach(Move::new(
                            CREEK,
                            blocks,
                            Seed::Room(creek.room),
                            cells,
                        )),
                    );
                }
            }
        }
        None
    }
}

// With both tips black, each flanking three-cell window supplies a
// diagonal black touching both tips. Two such paths enclose a white cell.
// At the edge one path suffices: the two tips both touch the perimeter.
fn transfers(board: &Board) -> Vec<Transfer> {
    EDGES[..3]
        .iter()
        .step_by(2)
        .flat_map(|&edge| {
            let lines = edge.lines(board);
            let width = lines[0].cells.len();
            let mut found = Vec::new();
            if width < 2 {
                return found;
            }
            for depth in 0..lines.len().saturating_sub(2) {
                for along in 0..width {
                    let flank =
                        |pos| edge.wall(board, depth, pos) && edge.wall(board, depth + 1, pos);
                    if (along > 0 && !flank(along - 1)) || (along + 1 < width && !flank(along + 1))
                    {
                        continue;
                    }
                    let start = edge.cell(board, depth, along);
                    let middle = edge.cell(board, depth + 2, along);
                    let edge_cell = along == 0 || along + 1 == width;
                    for (start, end) in [(start, middle), (middle, start)] {
                        found.push(Transfer {
                            start,
                            end,
                            distance: 2,
                            edge: edge_cell,
                        });
                    }
                    // The 3-cell window starts adjacent to the black tip. The
                    // other end of the window is forced by exclusion of a black
                    // two steps from the tip.
                    if depth + 3 < lines.len()
                        && edge.wall(board, depth + 1, along)
                        && edge.wall(board, depth + 2, along)
                    {
                        found.push(Transfer {
                            start,
                            end: edge.cell(board, depth + 3, along),
                            distance: 3,
                            edge: edge_cell,
                        });
                    }
                    if depth > 0
                        && edge.wall(board, depth - 1, along)
                        && edge.wall(board, depth, along)
                    {
                        found.push(Transfer {
                            start: middle,
                            end: edge.cell(board, depth - 1, along),
                            distance: 3,
                            edge: edge_cell,
                        });
                    }
                }
            }
            found
        })
        .collect()
}

fn corners(board: &Board, edge: Edge) -> Vec<Corner> {
    let lines = edge.lines(board);
    let width = lines[0].cells.len();
    if lines.len() < 4 || width < 2 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for reverse in [false, true] {
        let along = |i| if reverse { width - 1 - i } else { i };
        // Three unnumbered one-cell-wide rooms from the edge, with a common
        // stretch. Their lengths may differ, as in the practical examples.
        let length = (0..width)
            .take_while(|&i| {
                (0..3).all(|depth| {
                    edge.stripe(board, depth, along(i)).is_some()
                        && edge.wall(board, depth, along(i))
                        && edge.stripe(board, depth, along(i))
                            == edge.stripe(board, depth, along(0))
                })
            })
            .count();
        if length < 2 {
            continue;
        }
        let mut cells: Vec<_> = (0..length)
            .flat_map(|i| (0..4).map(move |depth| edge.cell(board, depth, along(i))))
            .collect();
        // Just upstream, only the inner two rows have an uninterrupted
        // forward window in the first column of the river.
        if length < width {
            cells.extend([1, 2].map(|depth| edge.cell(board, depth, along(length))));
        }
        cells.sort_unstable();
        if !found.iter().any(|other: &Corner| other.cells == cells) {
            found.push(Corner { length, cells });
        }
    }
    found
}

// Only add the missing first boundary at the corner column. At the
// physical edge this creates just one new minimal three-cell window.
fn gaps(board: &Board, edge: Edge) -> Vec<Gap> {
    let lines = edge.lines(board);
    let width = lines[0].cells.len();
    if lines.len() < 4 || width < 3 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for reverse in [false, true] {
        let along = |i| if reverse { width - 1 - i } else { i };
        if edge.wall(board, 0, along(0))
            || !edge.wall(board, 1, along(0))
            || !edge.wall(board, 2, along(0))
            || (0..3).any(|depth| {
                board
                    .room(board.room_id(edge.cell(board, depth, along(0))))
                    .clue
                    .is_some_and(|n| n >= 0)
            })
        {
            continue;
        }
        let length = 1
            + (1..width)
                .take_while(|&i| {
                    let j = along(i);
                    (0..3).all(|depth| {
                        edge.wall(board, depth, j)
                            && board
                                .room(board.room_id(edge.cell(board, depth, j)))
                                .clue
                                .is_none_or(|n| n < 0)
                    })
                })
                .count();
        if length < 3 {
            continue;
        }
        let cells: Vec<_> = (0..length)
            .flat_map(|i| (0..4).map(move |depth| edge.cell(board, depth, along(i))))
            .collect();
        let ground = GroundModel::new(board, &cells, &[]);
        let room_choices = board
            .clue_rooms()
            .into_iter()
            .filter(|&(room, n)| {
                n > 0
                    && board.room(room).cells.len() <= 16
                    && board
                        .room(room)
                        .cells
                        .iter()
                        .any(|cell| ground.boundary.binary_search(cell).is_ok())
            })
            .collect();
        found.push(Gap {
            window: [0, 1, 2].map(|depth| edge.cell(board, depth, along(0))),
            ground,
            room_choices,
            length,
        });
    }
    found
}

// Apply the consequences of a room placement and of one black in the
// added window. A contradiction has to hold for each possible placement.
fn conflict(board: &Board, answer: &AnswerModel, facts: &Colours, ground: &GroundModel) -> bool {
    let mut state = answer.clone();
    let mut queue = facts.clone();
    let mut i = 0;
    while i < queue.len() {
        let (cell, colour) = queue[i];
        i += 1;
        match state.set(cell, colour) {
            Err(_) => return true,
            Ok(false) => continue,
            Ok(true) => {}
        }
        if colour == Black {
            queue.extend(board.neighbours(cell).iter().map(|&c| (c, White)));
        } else {
            for &id in board.cell_windows(cell) {
                let window = &board.windows()[id];
                if window.iter().any(|&c| state.is_black(c)) {
                    continue;
                }
                let mut unknown = window.iter().copied().filter(|&c| state.is_unknown(c));
                match (unknown.next(), unknown.next()) {
                    (None, _) => return true,
                    (Some(c), None) => queue.push((c, Black)),
                    _ => {}
                }
            }
        }
    }
    ground.broken(board, state.cells(), &[])
}

fn creeks(board: &Board, edge: Edge) -> Vec<Creek> {
    use std::collections::BTreeMap;
    let lines = edge.lines(board);
    let width = lines[0].cells.len();
    if lines.len() < 3 || width < 4 {
        return Vec::new();
    }
    let mut found = BTreeMap::<(usize, usize, usize), Creek>::new();
    for start in 0..=width - 4 {
        let Some(lower) = edge.stripe(board, 0, start) else {
            continue;
        };
        let Some(upper) = edge.stripe(board, 1, start) else {
            continue;
        };
        let room = board.room_id(edge.cell(board, 2, start));
        let Some(clue) = board.room(room).clue.filter(|&clue| clue > 0) else {
            continue;
        };
        let cells = std::array::from_fn(|i| edge.cell(board, 2, start + i));
        if (start..start + 4).all(|i| {
            edge.stripe(board, 0, i) == Some(lower)
                && edge.stripe(board, 1, i) == Some(upper)
                && edge.wall(board, 0, i)
                && edge.wall(board, 1, i)
                && board.room_id(edge.cell(board, 2, i)) == room
        }) {
            found
                .entry((lower, upper, room))
                .or_insert_with(|| Creek {
                    room,
                    clue: clue as usize,
                    groups: Vec::new(),
                    length: board
                        .room(lower)
                        .cells
                        .len()
                        .min(board.room(upper).cells.len()),
                })
                .groups
                .push(cells);
        }
    }
    found.into_values().collect()
}

struct GroundModel {
    inside: Vec<bool>,
    boundary: Vec<usize>,
}

impl GroundModel {
    fn for_corners(board: &Board, corners: &[Corner]) -> Vec<Self> {
        let mut models = Vec::new();
        for (i, corner) in corners.iter().enumerate() {
            models.push(Self::new(board, &corner.cells, &[]));
            for other in &corners[i + 1..] {
                if !other
                    .cells
                    .iter()
                    .any(|cell| corner.cells.binary_search(cell).is_ok())
                {
                    models.push(Self::new(board, &corner.cells, &other.cells));
                }
            }
        }
        models
    }

    fn new(board: &Board, first: &[usize], second: &[usize]) -> Self {
        let mut inside = vec![false; board.cell_count()];
        for &cell in first.iter().chain(second) {
            inside[cell] = true;
        }
        let mask = &inside;
        let mut boundary: Vec<_> = first
            .iter()
            .chain(second)
            .flat_map(|&cell| {
                board
                    .diagonals(cell)
                    .iter()
                    .copied()
                    .filter(move |&other| !mask[other])
            })
            .collect();
        boundary.extend(
            first
                .iter()
                .chain(second)
                .copied()
                .filter(|&cell| board.diagonals(cell).iter().any(|&other| !inside[other])),
        );
        boundary.sort_unstable();
        boundary.dedup();
        Self { inside, boundary }
    }

    fn broken(
        &self,
        board: &Board,
        facts: &[crate::answer_model::CellState],
        placed: &ColoursSlice,
    ) -> bool {
        let count = board.cell_count();
        let mut black: Vec<_> = facts.iter().map(|&colour| colour == Black).collect();
        for &(cell, colour) in placed {
            if colour == Black {
                black[cell] = true;
            }
        }
        let mut parent: Vec<_> = (0..=count).collect();
        let mut used_river = false;
        let mut cycle = false;
        for cell in 0..count {
            if self.inside[cell] || !black[cell] {
                continue;
            }
            if board.border_arcs(cell) > 0 {
                cycle |= !join(&mut parent, cell, count);
            }
            for &other in board.diagonals(cell) {
                if !black[other] {
                    continue;
                }
                if self.inside[other] {
                    used_river = true;
                    cycle |= !join(&mut parent, cell, count);
                } else if other > cell {
                    cycle |= !join(&mut parent, cell, other);
                }
            }
        }
        // Every interior endpoint has a path to the perimeter wholly inside
        // its certified region. An exterior path joining two such contacts
        // either joins distinct perimeter points or encloses a white island.
        used_river && cycle
    }
}

type ColoursSlice = [(usize, crate::answer_model::CellState)];

fn join(parent: &mut [usize], mut a: usize, mut b: usize) -> bool {
    while parent[a] != a {
        a = parent[a];
    }
    while parent[b] != b {
        b = parent[b];
    }
    parent[a] = b;
    a != b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(
        width: usize,
        height: usize,
        walls: &[(usize, usize)],
        clues: Vec<Option<i32>>,
    ) -> Board {
        let mut horizontal = vec![false; width * (height - 1)];
        for &(x, y) in walls {
            horizontal[y * width + x] = true;
        }
        Board::new(
            width as i32,
            height as i32,
            vec![false; height * (width - 1)],
            horizontal,
            clues,
        )
        .unwrap()
    }

    fn state(board: &Board, black: &[(i32, i32)], white: &[(i32, i32)]) -> AnswerModel {
        let mut state = AnswerModel::new(board);
        for &(x, y) in black {
            state.set(board.index(x, y), Black).unwrap();
        }
        for &(x, y) in white {
            state.set(board.index(x, y), White).unwrap();
        }
        state
    }

    #[test]
    fn transverse_requires_both_flanks_and_the_target_window() {
        let walls = [(1, 0), (1, 1), (3, 0), (3, 1), (2, 1), (2, 2)];
        for missing in [None, Some((1, 1)), Some((2, 2))] {
            let walls: Vec<_> = walls
                .into_iter()
                .filter(|&wall| Some(wall) != missing)
                .collect();
            let board = board(5, 5, &walls, vec![None]);
            let a = board.index(2, 0);
            let b = board.index(2, 2);
            let d = board.index(2, 3);
            let rules = transfers(&board);
            assert_eq!(
                rules.iter().any(|t| t.start == a && t.end == b),
                missing != Some((1, 1))
            );
            assert_eq!(
                rules.iter().any(|t| t.start == a && t.end == d),
                missing.is_none()
            );
            let geometry = Geometry::new(&board);
            let from = state(&board, &[(2, 0)], &[(2, 2)]);
            let contrapositive = state(&board, &[], &[(2, 3)]);
            assert_eq!(
                geometry
                    .transverse(&from)
                    .is_some_and(|m| m.cells.contains(&(d, Black))),
                missing.is_none()
            );
            assert_eq!(
                geometry
                    .transverse(&contrapositive)
                    .is_some_and(|m| m.cells.contains(&(a, White))),
                missing.is_none()
            );
        }
    }

    #[test]
    fn edge_replaces_only_the_missing_flank() {
        for missing in [false, true] {
            let mut walls = vec![(0, 1), (0, 2), (1, 0)];
            if !missing {
                walls.push((1, 1));
            }
            let board = board(4, 5, &walls, vec![None]);
            let geometry = Geometry::new(&board);
            let from = state(&board, &[(0, 0)], &[(0, 2)]);
            let step = geometry.transverse(&from);
            assert_eq!(
                step.as_ref()
                    .is_some_and(|m| m.cells.contains(&(board.index(0, 3), Black))),
                !missing
            );
            if !missing {
                assert_eq!(shape_level(TRANSVERSE, 3, step.unwrap().context), 5);
                let from = state(&board, &[(0, 0)], &[]);
                let step = geometry.transverse(&from).unwrap();
                assert!(step.cells.contains(&(board.index(0, 2), White)));
                assert_eq!(shape_level(TRANSVERSE, 3, step.context), 4);
            }
        }
    }

    #[test]
    fn corner_requires_three_unnumbered_stripes() {
        let walls: Vec<_> = (0..3).flat_map(|y| (0..6).map(move |x| (x, y))).collect();
        let complete = board(6, 6, &walls, vec![None; 4]);
        let geometry = Geometry::new(&complete);
        assert_eq!(geometry.corners.len(), 1);
        let at = complete.index(1, 4);
        let answer = state(&complete, &[(0, 5), (2, 3)], &[]);
        assert!(geometry
            .ground(&complete, &answer)
            .unwrap()
            .cells
            .contains(&(at, White)));
        let ungrounded = state(&complete, &[(2, 3)], &[]);
        assert!(!geometry
            .ground(&complete, &ungrounded)
            .is_some_and(|m| m.cells.contains(&(at, White))));

        let numbered = board(6, 6, &walls, vec![Some(1), None, None, None]);
        assert!(Geometry::new(&numbered).corners.is_empty());
        let incomplete: Vec<_> = walls.into_iter().filter(|&wall| wall != (0, 0)).collect();
        let incomplete = board(6, 6, &incomplete, vec![None; 3]);
        assert!(Geometry::new(&incomplete).corners.is_empty());
    }

    #[test]
    fn opposite_corner_routes_need_both_windows() {
        for missing in [false, true] {
            let mut vertical = vec![false; 4 * 9];
            for y in 0..3 {
                vertical[y * 4 + 3] = true;
                vertical[(y + 6) * 4] = true;
            }
            for y in [3, 5] {
                vertical[y * 4 + 1] = !(missing && y == 3);
                vertical[y * 4 + 2] = true;
            }
            let horizontal = (0..8)
                .flat_map(|y| (0..5).map(move |x| (y <= 2 && x < 4) || (y >= 5 && x >= 1)))
                .collect();
            let board = Board::new(5, 9, vertical, horizontal, vec![None; 7]).unwrap();
            let geometry = Geometry::new(&board);
            let target = (board.index(2, 4), White);
            let answer = AnswerModel::new(&board);
            let step = geometry.flow(&board, &answer, Context::default());
            assert_eq!(
                step.as_ref()
                    .is_some_and(|step| step.cells.contains(&target)),
                !missing
            );
            if !missing {
                assert_eq!(shape_level(GROUND, 4, step.unwrap().context), 5);
            }
        }
    }

    #[test]
    fn incomplete_corner_requires_the_other_boundaries() {
        for missing in [false, true] {
            let walls: Vec<_> = (0..3)
                .flat_map(|y| (0..5).map(move |x| (x, y)))
                .filter(|&(x, y)| x != 0 || !(y == 0 || missing && y == 1))
                .collect();
            let board = board(5, 6, &walls, vec![None; if missing { 2 } else { 3 }]);
            let geometry = Geometry::new(&board);
            let answer = state(&board, &[(0, 3)], &[(0, 0), (0, 1)]);
            assert_eq!(
                geometry
                    .incomplete(&board, &answer)
                    .is_some_and(|step| step.cells.contains(&(board.index(0, 2), White))),
                !missing
            );
        }
    }

    #[test]
    fn scene_levels_follow_the_proof_context() {
        for (stage, base, simple, complex, expected) in [
            (
                virtual_rooms::ZIGZAG,
                3,
                Context::default(),
                Context {
                    combined: true,
                    ..Context::default()
                },
                5,
            ),
            (
                virtual_rooms::COMBINED,
                3,
                Context {
                    patterns: 2,
                    ..Context::default()
                },
                Context {
                    patterns: 3,
                    ..Context::default()
                },
                4,
            ),
            (
                virtual_rooms::CONNECTED,
                3,
                Context::default(),
                Context {
                    rooms: 1,
                    ..Context::default()
                },
                5,
            ),
            (
                TRANSVERSE,
                4,
                Context {
                    length: 2,
                    ..Context::default()
                },
                Context {
                    length: 3,
                    ..Context::default()
                },
                5,
            ),
            (
                GROUND,
                4,
                Context {
                    kind: "contact",
                    ..Context::default()
                },
                Context {
                    kind: "flow",
                    ..Context::default()
                },
                5,
            ),
        ] {
            assert_eq!(shape_level(stage, base, Some(simple)), base);
            assert_eq!(shape_level(stage, base, Some(complex)), expected);
        }
    }

    #[test]
    fn edge_creek_needs_both_walls_and_a_tight_clue() {
        let full: Vec<_> = (0..2).flat_map(|y| (0..5).map(move |x| (x, y))).collect();
        for (missing, clue) in [(None, 1), (None, 2), (Some((2, 0)), 1)] {
            let walls: Vec<_> = full
                .iter()
                .copied()
                .filter(|&wall| Some(wall) != missing)
                .collect();
            let clues = if missing.is_none() {
                vec![None, None, Some(clue)]
            } else {
                vec![None, Some(clue)]
            };
            let board = board(5, 4, &walls, clues);
            let river = Geometry::new(&board);
            let answer = AnswerModel::new(&board);
            assert_eq!(
                river
                    .creek(&board, &answer)
                    .is_some_and(|m| { m.cells.contains(&(board.index(2, 3), White)) }),
                missing.is_none() && clue == 1
            );
        }
    }
}
