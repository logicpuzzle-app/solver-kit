//! 場合分けの確定を、各枝の深さと共通部分から説明する。
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::status::Status;
use crate::techniques::cases::settle;

use super::attribute::{json_string, room_outside_label, settle_four, symbol};
use super::shape::{Point, ShapeKey};

pub(crate) enum CaseSeed<'a> {
    Room(usize, i32),
    Window(&'a [usize], &'a [usize]),
}

#[derive(Clone, Debug)]
enum SeedKind {
    Room(ShapeKey),
    Window {
        candidates: Vec<Point>,
        clues: Vec<Option<i32>>,
    },
}

#[derive(Clone, Debug)]
struct Seed {
    kind: SeedKind,
    cells: Vec<Point>,
}

impl Seed {
    fn new(board: &Board, seed: &CaseSeed<'_>) -> Self {
        let (kind, indices) = match *seed {
            CaseSeed::Room(room, n) => (
                SeedKind::Room(ShapeKey::for_room(board, room, n)),
                board.room(room).cells.as_slice(),
            ),
            CaseSeed::Window(window, candidates) => {
                let mut previous = None;
                let mut clues = Vec::new();
                for &cell in window {
                    let room = board.room_id(cell);
                    if previous != Some(room) {
                        clues.push(board.room(room).clue);
                        previous = Some(room);
                    }
                }
                let candidates = candidates
                    .iter()
                    .map(|&cell| board.position(cell))
                    .collect();
                (SeedKind::Window { candidates, clues }, window)
            }
        };
        Self {
            kind,
            cells: indices.iter().map(|&cell| board.position(cell)).collect(),
        }
    }

    fn name(&self) -> String {
        match &self.kind {
            SeedKind::Room(key) => key.name(),
            SeedKind::Window { candidates, .. } => {
                format!("窓 {} マス・黒候補 {}", self.cells.len(), candidates.len())
            }
        }
    }

    fn json(&self) -> String {
        let name = json_string(&self.name());
        let cells = json_points(&self.cells);
        match &self.kind {
            SeedKind::Room(key) => format!(
                "{{\"kind\":\"room\",\"key\":{},\"name\":{name},\"cells\":{cells}}}",
                key.json()
            ),
            SeedKind::Window { candidates, clues } => {
                let clues = clues
                    .iter()
                    .map(|&clue| json_number(clue))
                    .collect::<Vec<_>>()
                    .join(",");
                let points = json_points(candidates);
                format!("{{\"kind\":\"window\",\"size\":{},\"candidate_count\":{},\"candidates\":{points},\"clues\":[{clues}],\"name\":{name},\"cells\":{cells}}}",
                        self.cells.len(), candidates.len())
            }
        }
    }
}

fn json_points(points: &[Point]) -> String {
    let items = points
        .iter()
        .map(|&(x, y)| format!("[{x},{y}]"))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn json_number(value: Option<impl std::fmt::Display>) -> String {
    value.map_or_else(|| "null".to_owned(), |number| number.to_string())
}

/// 実際に使った枝の第 0 巡と各巡後の盤面。色は一度決まると変わらない。
pub(crate) type Rounds = Vec<Vec<CellState>>;

pub(crate) struct CaseEvidence {
    pub(crate) branches: Vec<Rounds>,
    pub(crate) options: usize,
}

#[derive(Clone, Debug)]
pub struct CaseMove {
    index: usize,
    state: CellState,
    depth: Option<usize>,
    core: bool,
    distance: i32,
    inside: bool,
    outside_label: Option<&'static str>,
}

impl CaseMove {
    fn json(&self, board: &Board) -> String {
        let (x, y) = board.position(self.index);
        let state = if self.state == CellState::Black {
            'B'
        } else {
            'W'
        };
        let outside_label = self
            .outside_label
            .map_or_else(|| "null".to_owned(), json_string);
        format!(
            "{{\"x\":{x},\"y\":{y},\"state\":\"{state}\",\"depth\":{},\"distance\":{},\"inside\":{},\"outside_label\":{outside_label}}}",
            json_number(self.depth), self.distance, self.inside,
        )
    }
}

#[derive(Clone, Debug)]
pub struct CaseStep {
    pub start: usize,
    pub len: usize,
    reason: &'static str,
    seed: Seed,
    before: String,
    unknown: usize,
    options: usize,
    survivors: usize,
    moves: Vec<CaseMove>,
    core_order: Vec<Point>,
    reordered: bool,
    shape_type: bool,
    closure_errors: usize,
    depth_errors: usize,
    depth_checked: usize,
    write_errors: usize,
}

impl CaseStep {
    pub(crate) fn option_count(&self) -> usize {
        self.options
    }

    pub(crate) fn classify(
        board: &Board,
        before: &AnswerModel,
        source: CaseSeed<'_>,
        decided: &[(usize, CellState)],
        evidence: CaseEvidence,
        reason: &'static str,
        start: usize,
    ) -> Self {
        let seed = Seed::new(board, &source);
        let survivors = evidence.branches.len();
        let mut depth_errors = 0;
        let mut depth_checked = 0;
        let mut moves: Vec<_> = decided
            .iter()
            .map(|&(index, state)| {
                let depth = evidence
                    .branches
                    .iter()
                    .map(|rounds| {
                        let d = rounds.partition_point(|cells| cells[index] != state);
                        (d < rounds.len()).then_some(d)
                    })
                    .collect::<Option<Vec<_>>>()
                    .and_then(|depths| depths.into_iter().max());
                if let Some(depth) = depth {
                    depth_checked += 1;
                    let common_at = |d| {
                        evidence.branches.iter().all(|rounds| {
                            rounds
                                .get(d)
                                .or_else(|| rounds.last())
                                .is_some_and(|cells| cells[index] == state)
                        })
                    };
                    if !common_at(depth) || (depth > 0 && common_at(depth - 1)) {
                        depth_errors += 1;
                    }
                }

                let (x, y) = board.position(index);
                let distance = seed
                    .cells
                    .iter()
                    .map(|&(u, v)| (x - u).abs() + (y - v).abs())
                    .min()
                    .unwrap();
                CaseMove {
                    index,
                    state,
                    depth,
                    core: false,
                    distance,
                    inside: distance == 0,
                    outside_label: None,
                }
            })
            .collect();

        let mut order: Vec<_> = (0..moves.len()).collect();
        order.sort_by_key(|&at| moves[at].depth.unwrap_or(usize::MAX));
        let mut closure_errors = partition(board, before, &mut moves, &order);
        let mut reordered = false;
        if closure_errors > 0 {
            let usual_order = order.clone();
            let usual_moves = moves.clone();
            // 深さが同じマスは順序が未指定。まとめて芯を置いても後続を再現する順を探す。
            for variant in 0..64 {
                order.copy_from_slice(&usual_order);
                order.sort_by_key(|&at| {
                    let cell = &moves[at];
                    (
                        cell.depth.unwrap_or(usize::MAX),
                        tie_break(cell, at, variant),
                    )
                });
                let errors = partition(board, before, &mut moves, &order);
                if errors == 0 {
                    closure_errors = 0;
                    reordered = true;
                    break;
                }
            }
            if !reordered {
                order = usual_order;
                moves = usual_moves;
            }
        }
        let core_order = order
            .into_iter()
            .filter_map(|at| moves[at].core.then(|| board.position(moves[at].index)))
            .collect();

        let mut shape_type = false;
        if let (CaseSeed::Room(room, n), SeedKind::Room(key)) = (source, &seed.kind) {
            let core = || moves.iter().filter(|cell| cell.core);
            shape_type = key.cells.is_none()
                && key.a == 2
                && key.b == n
                && survivors == evidence.options
                && core().next().is_some()
                && core().all(|cell| {
                    cell.distance == 1
                        && cell.state == CellState::White
                        && cell.depth.is_some_and(|depth| depth <= 1)
                });
            if shape_type {
                for cell in moves.iter_mut().filter(|cell| cell.core) {
                    cell.outside_label =
                        Some(room_outside_label(board, room, n, cell.index, cell.state));
                }
            }
        }
        let before_text = before
            .cells()
            .iter()
            .map(|&state| symbol(state) as char)
            .collect();
        Self {
            start,
            len: moves.len(),
            reason,
            seed,
            before: before_text,
            unknown: before.unknown_count(),
            options: evidence.options,
            survivors,
            moves,
            core_order,
            reordered,
            shape_type,
            closure_errors,
            depth_errors,
            depth_checked,
            write_errors: 0,
        }
    }

    pub(crate) fn core(&self) -> impl Iterator<Item = (usize, CellState)> + '_ {
        self.moves
            .iter()
            .filter(|cell| cell.core)
            .map(|cell| (cell.index, cell.state))
    }

    pub(crate) fn verify_write(&mut self, entries: &[crate::answer_methods::TraceEntry]) {
        self.write_errors = usize::from(entries.len() != self.moves.len())
            + entries
                .iter()
                .zip(&self.moves)
                .filter(|(entry, cell)| {
                    entry.index != cell.index
                        || entry.state != cell.state
                        || entry.reason != self.reason
                })
                .count();
    }

    pub fn classification(&self) -> &'static str {
        if self.survivors == 1 {
            "片方が破綻"
        } else if self.survivors == self.options {
            "どれでも同じ"
        } else {
            "一部が破綻"
        }
    }

    pub fn move_summary(&self, at: usize) -> String {
        let cell = &self.moves[at];
        let group = if cell.core { "芯" } else { "後続" };
        let inside = if cell.inside {
            "種の中"
        } else {
            "種の外"
        };
        let depth = cell.depth.map_or("不明".to_owned(), |d| d.to_string());
        format!(
            "{} / {}（{} 択、{} 破綻、{} 生存） / {group}・深さ {depth}・{inside}・距離 {}",
            self.seed.name(),
            self.classification(),
            self.options,
            self.options - self.survivors,
            self.survivors,
            cell.distance
        )
    }

    pub fn move_json(&self, board: &Board, at: usize) -> String {
        let cell = &self.moves[at];
        let seed = if at == 0 {
            self.seed.json()
        } else {
            "null".to_owned()
        };
        format!(
            "{{\"start\":{},\"class\":{},\"options\":{},\"broken\":{},\"survivors\":{},\"seed\":{seed},\"core\":{},\"move\":{}}}",
            self.start, json_string(self.classification()), self.options, self.options - self.survivors,
            self.survivors, cell.core, cell.json(board)
        )
    }

    pub fn json(&self, board: &Board, code: &str) -> String {
        let list = |core| {
            self.moves
                .iter()
                .filter(|cell| cell.core == core)
                .map(|cell| cell.json(board))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            concat!(
                "{{\"start\":{},\"reason\":{},\"seed\":{},\"class\":{},\"options\":{},",
                "\"broken\":{},\"survivors\":{},\"core\":[{}],\"followups\":[{}],\"followup_count\":{},",
                "\"before\":{},\"unknown\":{},\"board_code\":{},\"cols\":{},\"rows\":{},",
                "\"core_order\":{},\"reordered_ties\":{},\"checkerboard_outside_white\":{},",
                "\"audit\":{{\"write\":{},\"closure\":{},\"depth\":{},\"depth_checked\":{}}}}}"
            ),
            self.start, json_string(self.reason), self.seed.json(), json_string(self.classification()),
            self.options, self.options - self.survivors, self.survivors, list(true), list(false),
            self.moves.iter().filter(|cell| !cell.core).count(), json_string(&self.before), self.unknown,
            json_string(code), board.cols, board.rows, json_points(&self.core_order), self.reordered, self.shape_type,
            self.write_errors, self.closure_errors, self.depth_errors, self.depth_checked
        )
    }
}

/// 通常は元の書き込み順で同じ深さをそろえる。必要なら、盤面内の候補の順だけ変える。
fn tie_break(cell: &CaseMove, at: usize, variant: usize) -> (usize, usize) {
    match variant {
        0 => (0, usize::MAX - at),
        1 => (usize::from(cell.state != CellState::Black), at),
        2 => (usize::from(cell.state != CellState::White), at),
        3 => (cell.distance as usize, at),
        4 => (usize::MAX - cell.distance as usize, at),
        _ => {
            let position = at as u64 + 1;
            let offset = (variant as u64 + 1) * 137;
            let order = position
                .wrapping_mul(position + offset)
                .wrapping_mul(65_537 + offset);
            ((order % 65_521) as usize, at)
        }
    }
}

fn partition(
    board: &Board,
    before: &AnswerModel,
    moves: &mut [CaseMove],
    order: &[usize],
) -> usize {
    let mut closure = before.clone();
    // 種を使う前は U2R の 4 手筋で出る色を後続にする。
    // 芯を置いた後は settle で、部屋の短い探索も連鎖に含める。
    let mut errors = usize::from(settle_four(board, &mut closure, None) == Status::Broken);
    for &at in order {
        let cell = &mut moves[at];
        cell.core = closure.state(cell.index) != cell.state;
        if cell.core
            && (closure.set(cell.index, cell.state).is_err()
                || settle(board, &mut closure) == Status::Broken)
        {
            errors += 1;
        }
    }
    // 記録した芯だけを一括で置き、後続の色を別の盤面で検証する。
    let mut check = before.clone();
    for cell in moves.iter().filter(|cell| cell.core) {
        if check.set(cell.index, cell.state).is_err() {
            errors += 1;
        }
    }
    errors += usize::from(settle(board, &mut check) == Status::Broken);
    errors
        + moves
            .iter()
            .filter(|cell| !cell.core && check.state(cell.index) != cell.state)
            .count()
}

#[cfg(test)]
impl CaseStep {
    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (
            self.options,
            self.survivors,
            self.moves.iter().filter(|cell| cell.core).count(),
        )
    }

    pub(crate) fn move_info(&self, index: usize) -> (bool, Option<usize>, i32) {
        let cell = self.moves.iter().find(|cell| cell.index == index).unwrap();
        (cell.core, cell.depth, cell.distance)
    }

    pub(crate) fn audit_errors(&self) -> usize {
        self.write_errors + self.closure_errors + self.depth_errors
    }
}
