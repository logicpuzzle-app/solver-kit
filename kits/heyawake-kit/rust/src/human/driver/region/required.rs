use std::collections::BTreeSet;

use crate::work;

use super::super::{AnswerModel, Board, CellState, Move, Probe, Seed};
use super::{coords, windows_json, NEEDED_STAGE};

const WINDOW_LIMIT: usize = 4;
const ROOM_REMAINDER_LIMIT: usize = 6;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Requirement {
    cells: Vec<usize>,
    windows: Vec<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::human::driver) struct Proof {
    room: usize,
    remaining: usize,
    required: Vec<Requirement>,
}

impl Proof {
    pub(in crate::human::driver) fn windows(&self) -> impl Iterator<Item = usize> + '_ {
        self.required.iter().flat_map(|item| item.windows.iter().copied())
    }

    pub(in crate::human::driver) fn json(&self, board: &Board) -> String {
        let sets = self
            .required
            .iter()
            .map(|item| {
                format!(
                    "{{\"cells\":{},\"windows\":[{}],\"min\":1,\"max\":1}}",
                    coords(board, &item.cells),
                    windows_json(board, &item.windows),
                )
            })
            .collect::<Vec<_>>();
        format!(
            "{{\"room\":{},\"lower\":{},\"upper\":{},\"required\":[{}]}}",
            Seed::Room(self.room).json(board),
            sets.len(),
            self.remaining,
            sets.join(",")
        )
    }
}

struct Window {
    id: usize,
    open: Vec<usize>,
}

struct Search<'a> {
    board: &'a Board,
    answer: &'a AnswerModel,
    windows: Vec<Window>,
    linked: Vec<Vec<usize>>,
    remaining: Vec<usize>,
    requirements: Vec<Vec<Requirement>>,
    impossible_black: Vec<bool>,
    seen: Vec<usize>,
    revision: usize,
    queue: Vec<usize>,
}

pub(super) fn next(
    board: &Board,
    answer: &AnswerModel,
    clues: &[(usize, i32)],
    cell_limit: usize,
    simple: bool,
) -> Probe {
    if !work::spend((board.cell_count() + board.windows().len() * 4) as u64) {
        return Ok(None);
    }
    let mut remaining = vec![0; board.rooms.len()];
    for &(room, clue) in clues {
        let blacks = board
            .room(room)
            .cells
            .iter()
            .filter(|&&cell| answer.is_black(cell))
            .count();
        if let Some(left) = (clue as usize).checked_sub(blacks) {
            if (1..=ROOM_REMAINDER_LIMIT).contains(&left) && (!simple || left == 1) {
                remaining[room] = left;
            }
        }
    }
    if !remaining.iter().any(|&left| left > 0) {
        return Ok(None);
    }
    let mut windows = Vec::new();
    for (id, cells) in board.windows().iter().enumerate() {
        if cells.iter().any(|&cell| answer.is_black(cell)) {
            continue;
        }
        let open: Vec<_> = cells
            .iter()
            .copied()
            .filter(|&cell| answer.is_unknown(cell))
            .collect();
        if (2..=cell_limit).contains(&open.len()) {
            windows.push(Window { id, open });
        }
    }
    // Start near the boundary, where a handful of windows can isolate a white component.
    windows.sort_by_key(|w| {
        (
            !w.open.iter().any(|&cell| board.border_arcs(cell) != 0),
            w.open.len(),
            w.id,
        )
    });
    let mut at = vec![Vec::new(); board.cell_count()];
    for (id, window) in windows.iter().enumerate() {
        for &cell in &board.windows()[window.id] {
            if !work::spend(1) {
                return Ok(None);
            }
            at[cell].push(id);
        }
    }
    let mut linked = Vec::with_capacity(windows.len());
    for window in &windows {
        let mut list = Vec::new();
        for &cell in &board.windows()[window.id] {
            for near in std::iter::once(cell).chain(board.neighbours(cell).iter().copied()) {
                if !work::spend((1 + at[near].len()) as u64) {
                    return Ok(None);
                }
                list.extend_from_slice(&at[near]);
            }
        }
        list.sort_unstable();
        list.dedup();
        linked.push(list);
    }
    let impossible_black = (0..board.cell_count())
        .map(|cell| {
            board
                .neighbours(cell)
                .iter()
                .any(|&near| answer.is_black(near))
        })
        .collect();
    let mut search = Search {
        board,
        answer,
        windows,
        linked,
        remaining,
        requirements: vec![Vec::new(); board.rooms.len()],
        impossible_black,
        seen: vec![0; board.cell_count()],
        revision: 0,
        queue: Vec::new(),
    };
    let mut groups: Vec<_> = (0..search.windows.len()).map(|id| vec![id]).collect();
    let window_limit = if simple { 2 } else { WINDOW_LIMIT };
    for size in 1..=window_limit {
        let mut next = BTreeSet::new();
        for group in groups {
            if !work::spend(22) {
                return Ok(None);
            }
            let mut open: Vec<_> = group
                .iter()
                .flat_map(|&id| search.windows[id].open.iter().copied())
                .collect();
            open.sort_unstable();
            open.dedup();
            if open.len() > cell_limit {
                continue;
            }
            if let Some(step) = search.group(&group, &open, simple)? {
                return Ok(Some(step));
            }
            if size == window_limit {
                continue;
            }
            for &id in &group {
                for &near in &search.linked[id] {
                    if !work::spend(2) {
                        return Ok(None);
                    }
                    if let Err(slot) = group.binary_search(&near) {
                        let mut extended = group.clone();
                        extended.insert(slot, near);
                        next.insert(extended);
                    }
                }
            }
        }
        groups = next.into_iter().collect();
    }
    Ok(None)
}

impl Search<'_> {
    fn group(&mut self, ids: &[usize], cells: &[usize], simple: bool) -> Probe {
        let mut rooms: Vec<_> = cells.iter().map(|&cell| self.board.room_id(cell)).collect();
        rooms.sort_unstable();
        rooms.dedup();
        let masks: Vec<_> = ids
            .iter()
            .map(|&id| mask(cells, &self.windows[id].open))
            .collect();
        for room in rooms {
            let left = self.remaining[room];
            if left == 0 {
                continue;
            }
            let set: Vec<_> = cells
                .iter()
                .copied()
                .filter(|&cell| self.board.room_id(cell) == room)
                .collect();
            if simple
                && !self
                    .board
                    .room(room)
                    .cells
                    .iter()
                    .any(|&cell| self.answer.is_unknown(cell) && !set.contains(&cell))
            {
                continue;
            }
            if ids.len() == 1 && set.len() != cells.len() {
                continue;
            }
            if self.requirements[room]
                .iter()
                .any(|item| item.cells.iter().all(|cell| set.contains(cell)))
            {
                continue;
            }
            let white = mask(cells, &set);
            if self.possible(cells, &masks, 0, white) != Some(false) {
                continue;
            }
            self.requirements[room].push(Requirement {
                cells: set,
                windows: ids.iter().map(|&id| self.windows[id].id).collect(),
            });
            // Any witness with more disjoint sets than the clue is already a contradiction.
            let groups = &self.requirements[room];
            let mut picked = vec![groups.len() - 1];
            if !pack(groups, left, 0, &mut picked) {
                continue;
            }
            let required: Vec<_> = picked
                .iter()
                .map(|&at| self.requirements[room][at].clone())
                .collect();
            if self.requirements[room].iter().any(|item| {
                required
                    .iter()
                    .all(|chosen| !overlaps(&item.cells, &chosen.cells))
            }) {
                return Err(());
            }
            let mut writes: Vec<_> = self
                .board
                .room(room)
                .cells
                .iter()
                .copied()
                .filter(|&cell| {
                    self.answer.is_unknown(cell)
                        && !required.iter().any(|set| set.cells.contains(&cell))
                })
                .map(|cell| (cell, CellState::White))
                .collect();
            if writes.is_empty() {
                // Reuse the exact count inside each witness at this very position.
                // Run a colour test with the other cells of its set excluded whenever a black is chosen.
                for set in &required {
                    self.exact_one(set, &mut writes)?;
                }
            }
            if !writes.is_empty() {
                writes.sort_unstable_by_key(|&(cell, _)| cell);
                let stage = if simple {
                    super::super::HNS
                } else {
                    NEEDED_STAGE
                };
                let mut step = Move::new(stage, left, Seed::Room(room), writes);
                step.needed_proof = Some(Proof {
                    room,
                    remaining: left,
                    required,
                });
                return Ok(Some(step));
            }
        }
        Ok(None)
    }

    fn exact_one(
        &mut self,
        set: &Requirement,
        writes: &mut Vec<(usize, CellState)>,
    ) -> Result<(), ()> {
        let mut cells: Vec<_> = set
            .windows
            .iter()
            .flat_map(|&id| self.board.windows()[id].iter().copied())
            .filter(|&cell| self.answer.is_unknown(cell))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        let masks: Vec<_> = set
            .windows
            .iter()
            .map(|&id| mask(&cells, &self.board.windows()[id]))
            .collect();
        let all = mask(&cells, &set.cells);
        let mut alive = 0;
        for &cell in &set.cells {
            let black = mask(&cells, &[cell]);
            match self.possible(&cells, &masks, black, all ^ black) {
                Some(true) => alive |= black,
                Some(false) => (),
                None => return Ok(()),
            }
        }
        if alive == 0 {
            return Err(());
        }
        for &cell in &set.cells {
            let black = mask(&cells, &[cell]);
            if alive & black == 0 {
                writes.push((cell, CellState::White));
            } else if alive == black {
                writes.push((cell, CellState::Black));
            }
        }
        Ok(())
    }

    // Enumerate only black witnesses for the still unsatisfied windows. Omitting
    // extra blacks can only help adjacency and leave more white paths available.
    fn possible(
        &mut self,
        cells: &[usize],
        windows: &[u16],
        black: u16,
        white: u16,
    ) -> Option<bool> {
        if !work::spend(8) {
            return None;
        }
        let is_black = |cell| {
            self.answer.is_black(cell)
                || cells
                    .binary_search(&cell)
                    .is_ok_and(|at| black & (1 << at) != 0)
        };
        if cells.iter().enumerate().any(|(at, &cell)| {
            black & (1 << at) != 0
                && (self.impossible_black[cell]
                    || self
                        .board
                        .neighbours(cell)
                        .iter()
                        .any(|&near| is_black(near)))
        }) {
            return Some(false);
        }
        if let Some(&window) = windows.iter().find(|&&mask| mask & black == 0) {
            let choices = window & !white;
            for at in 0..cells.len() {
                if choices & (1 << at) != 0
                    && self.possible(cells, windows, black | (1 << at), white)?
                {
                    return Some(true);
                }
            }
            return Some(false);
        }
        if !work::spend((self.board.cell_count() * 2) as u64) {
            return None;
        }
        let is_white = |cell| {
            self.answer.is_white(cell)
                || cells
                    .binary_search(&cell)
                    .is_ok_and(|at| white & (1 << at) != 0)
                || self
                    .board
                    .neighbours(cell)
                    .iter()
                    .any(|&near| is_black(near))
        };
        let Some(start) =
            (0..self.board.cell_count()).find(|&cell| !is_black(cell) && is_white(cell))
        else {
            return Some(true);
        };
        self.revision += 1;
        self.queue.clear();
        self.queue.push(start);
        self.seen[start] = self.revision;
        let mut head = 0;
        while head < self.queue.len() {
            let cell = self.queue[head];
            head += 1;
            for &near in self.board.neighbours(cell) {
                if self.seen[near] != self.revision && !is_black(near) {
                    self.seen[near] = self.revision;
                    self.queue.push(near);
                }
            }
        }
        Some(
            (0..self.board.cell_count())
                .all(|cell| self.seen[cell] == self.revision || is_black(cell) || !is_white(cell)),
        )
    }
}

fn mask(cells: &[usize], include: &[usize]) -> u16 {
    cells.iter().enumerate().fold(0, |mask, (at, cell)| {
        mask | (u16::from(include.contains(cell)) << at)
    })
}

fn overlaps(a: &[usize], b: &[usize]) -> bool {
    a.iter().any(|cell| b.contains(cell))
}

fn pack(groups: &[Requirement], count: usize, from: usize, picked: &mut Vec<usize>) -> bool {
    if picked.len() == count {
        return true;
    }
    for id in from..groups.len() - 1 {
        if !work::spend(5) {
            return false;
        }
        if picked
            .iter()
            .all(|&other| !overlaps(&groups[id].cells, &groups[other].cells))
        {
            picked.push(id);
            if pack(groups, count, id + 1, picked) {
                return true;
            }
            picked.pop();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_cell_cannot_be_counted_twice() {
        let sets = vec![
            Requirement {
                cells: vec![0, 1],
                windows: vec![],
            },
            Requirement {
                cells: vec![1, 2],
                windows: vec![],
            },
        ];
        assert!(!pack(&sets, 2, 0, &mut vec![1]));
    }

    #[test]
    fn a_local_boundary_does_not_close_the_white_path() {
        let board = Board::new(3, 3, vec![false; 6], vec![false; 6], vec![None]).unwrap();
        let mut answer = AnswerModel::new(&board);
        answer.set(0, CellState::White).unwrap();
        answer.set(2, CellState::White).unwrap();
        let mut search = Search {
            board: &board,
            answer: &answer,
            windows: vec![],
            linked: vec![],
            remaining: vec![],
            requirements: vec![],
            impossible_black: vec![false; 9],
            seen: vec![0; 9],
            revision: 0,
            queue: Vec::new(),
        };
        // With the top-centre black, the two white corners connect through lower rows.
        assert_eq!(search.possible(&[1], &[1], 1, 0), Some(true));
    }
}
