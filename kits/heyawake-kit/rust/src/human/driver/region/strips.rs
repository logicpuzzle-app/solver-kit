use std::collections::{BTreeMap, BTreeSet};

use crate::work;

use super::super::{AnswerModel, Board, CellState, Move, Probe, Seed};
use super::{coords, windows_json, STRIP_STAGE};

const PRODUCT_LIMIT: usize = 7_000;
const ROOM_LIMIT: usize = 12;
const GROUP_LIMIT: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Band {
    outer: Vec<usize>,
    inner: Vec<usize>,
    windows: Vec<usize>,
    lower: u32,
    capacity: u32,
    adjacent_requests: Vec<(Vec<usize>, Vec<usize>)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::human::driver) struct Proof {
    rooms: Vec<usize>,
    bands: Vec<Band>,
    placements: usize,
    remaining: usize,
    rejected_capacity: usize,
    witness: Vec<(Vec<usize>, Vec<usize>)>,
}

impl Proof {
    pub(in crate::human::driver) fn windows(&self) -> impl Iterator<Item = usize> + '_ {
        self.bands.iter().flat_map(|band| band.windows.iter().copied())
    }

    pub(in crate::human::driver) fn json(&self, board: &Board) -> String {
        let rooms = self
            .rooms
            .iter()
            .map(|&room| Seed::Room(room).json(board))
            .collect::<Vec<_>>();
        let bands = self.bands.iter().map(|band| {
            let pairs = band.adjacent_requests.iter().map(|(outside, support)| format!(
                "{{\"outer\":{},\"support\":{},\"needed_if_both_windows_empty\":2,\"capacity\":1,\"inner_min\":1}}",
                coords(board, outside), coords(board, support),
            )).collect::<Vec<_>>();
            format!(
            concat!("{{\"outer\":{},\"inner\":{},\"windows\":[{}],\"lower\":{},\"capacity\":{},",
                "\"inner_min\":{},\"adjacent_requests\":[{}]}}"),
            coords(board, &band.outer), coords(board, &band.inner), windows_json(board, &band.windows),
            band.lower, band.capacity, band.lower.saturating_sub(band.capacity), pairs.join(",")
            )
        }).collect::<Vec<_>>();
        let witness = self
            .witness
            .iter()
            .map(|(inside, outside)| {
                format!(
                    "{{\"inside_black\":{},\"outside_required\":{}}}",
                    coords(board, inside),
                    coords(board, outside)
                )
            })
            .collect::<Vec<_>>();
        format!(
            concat!(
                "{{\"rooms\":[{}],\"bands\":[{}],\"placements\":{},\"remaining\":{},",
                "\"rejected_capacity\":{},\"witness\":[{}]}}"
            ),
            rooms.join(","),
            bands.join(","),
            self.placements,
            self.remaining,
            self.rejected_capacity,
            witness.join(",")
        )
    }
}

struct Room<'a> {
    id: usize,
    cells: &'a [usize],
    patterns: Vec<u64>,
}

struct Window {
    id: usize,
    room: usize,
    outer: usize,
    support: usize,
    mask: u64,
}

pub(super) fn next(board: &Board, answer: &AnswerModel, clues: &[(usize, i32)]) -> Probe {
    if !work::spend((board.cell_count() + board.windows().len() * 6) as u64) {
        return Ok(None);
    }
    let mut rooms = Vec::new();
    let mut index = vec![None; board.rooms.len()];
    for &(id, _) in clues {
        let cells = &board.room(id).cells;
        if cells.len() < 3
            || cells.len() > ROOM_LIMIT
            || !cells.iter().any(|&c| answer.is_unknown(c))
        {
            continue;
        }
        index[id] = Some(rooms.len());
        rooms.push(Room {
            id,
            cells,
            patterns: Vec::new(),
        });
    }
    let mut windows = Vec::new();
    let mut links = vec![Vec::new(); rooms.len()];
    for (id, cells) in board.windows().iter().enumerate() {
        if cells.len() < 3 || cells.iter().any(|&c| answer.is_black(c)) {
            continue;
        }
        let middle = &cells[1..cells.len() - 1];
        let core = board.room_id(middle[0]);
        let Some(room) = index[core] else { continue };
        let first = cells[0];
        let last = cells[cells.len() - 1];
        if !middle.iter().all(|&c| board.room_id(c) == core)
            || board.room_id(first) == core
            || board.room_id(last) == core
        {
            continue;
        }
        let mask = local_mask(rooms[room].cells, middle);
        for (outer, support) in [(first, last), (last, first)] {
            if !answer.is_unknown(outer) {
                continue;
            }
            if let Some(other) = index[board.room_id(support)] {
                links[room].push(other);
                links[other].push(room);
            } else if !answer.is_white(support) {
                continue;
            }
            windows.push(Window {
                id,
                room,
                outer,
                support,
                mask,
            });
        }
    }
    if windows.is_empty() {
        return Ok(None);
    }
    for list in &mut links {
        list.sort_unstable();
        list.dedup();
    }
    let mut groups = BTreeSet::new();
    for window in &windows {
        if answer.is_white(window.support) || !links[window.room].is_empty() {
            groups.insert(vec![window.room]);
        }
    }
    let mut candidates = Vec::new();
    for size in 1..=4 {
        let mut next_groups = BTreeSet::new();
        for group in groups.into_iter().take(GROUP_LIMIT) {
            candidates.push(group.clone());
            if size == 4 {
                continue;
            }
            for &r in &group {
                for &near in &links[r] {
                    if !work::spend(2) {
                        return Ok(None);
                    }
                    if let Err(at) = group.binary_search(&near) {
                        let mut extended = group.clone();
                        extended.insert(at, near);
                        next_groups.insert(extended);
                    }
                }
            }
        }
        groups = next_groups;
    }
    // Prefer closed room arrangements, which expose the transfer on all four sides.
    candidates.sort_by_key(|group| {
        let edges: usize = group
            .iter()
            .map(|&r| links[r].iter().filter(|n| group.contains(n)).count())
            .sum();
        (edges < 2 * group.len(), std::cmp::Reverse(group.len()))
    });
    let mut listed = vec![false; rooms.len()];
    let mut usable = vec![false; rooms.len()];
    for group in candidates {
        if !work::spend((windows.len() + 12) as u64) {
            return Ok(None);
        }
        let related: Vec<_> = windows
            .iter()
            .filter(|window| {
                group.contains(&window.room)
                    && !index[board.room_id(window.outer)].is_some_and(|r| group.contains(&r))
                    && (answer.is_white(window.support)
                        || index[board.room_id(window.support)].is_some_and(|r| group.contains(&r)))
            })
            .collect();
        if related.len() < 2 {
            continue;
        }
        let mut product = 1;
        for &r in &group {
            if !listed[r] {
                listed[r] = true;
                let clue = board.room(rooms[r].id).clue.unwrap() as u32;
                let Some(patterns) = patterns(board, answer, rooms[r].cells, clue) else {
                    return Ok(None);
                };
                usable[r] = !patterns.is_empty();
                rooms[r].patterns = patterns;
            }
            if !usable[r] {
                product = 0;
                break;
            }
            product *= rooms[r].patterns.len();
            if product > PRODUCT_LIMIT {
                break;
            }
        }
        if product == 0 || product > PRODUCT_LIMIT {
            continue;
        }
        if let Some(step) = evaluate(board, answer, &rooms, &group, &related, product)? {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

fn local_mask(cells: &[usize], include: &[usize]) -> u64 {
    cells.iter().enumerate().fold(0, |mask, (at, cell)| {
        mask | (u64::from(include.contains(cell)) << at)
    })
}

fn patterns(board: &Board, answer: &AnswerModel, cells: &[usize], clue: u32) -> Option<Vec<u64>> {
    let known = local_mask(
        cells,
        &cells
            .iter()
            .copied()
            .filter(|&c| answer.is_black(c))
            .collect::<Vec<_>>(),
    );
    let open = local_mask(
        cells,
        &cells
            .iter()
            .copied()
            .filter(|&c| {
                answer.is_unknown(c) && board.neighbours(c).iter().all(|&n| !answer.is_black(n))
            })
            .collect::<Vec<_>>(),
    );
    let links: Vec<_> = cells
        .iter()
        .map(|&c| local_mask(cells, board.neighbours(c)))
        .collect();
    let mut patterns = Vec::new();
    let mut subset = open;
    loop {
        if !work::spend(2) {
            return None;
        }
        let black = subset | known;
        if black.count_ones() == clue && bits(black).all(|at| black & links[at] == 0) {
            patterns.push(black);
        }
        if subset == 0 {
            break;
        }
        subset = (subset - 1) & open;
    }
    Some(patterns)
}

fn bits(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let at = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(at)
    })
}

fn evaluate(
    board: &Board,
    answer: &AnswerModel,
    rooms: &[Room<'_>],
    group: &[usize],
    windows: &[&Window],
    placements: usize,
) -> Probe {
    let selected: Vec<_> = group.iter().map(|&r| &rooms[r]).collect();
    let all: Vec<_> = selected
        .iter()
        .flat_map(|room| room.cells.iter().copied())
        .collect();
    let mut offsets = Vec::new();
    let mut size = 0;
    for room in &selected {
        offsets.push(size);
        size += room.cells.len();
    }
    let mut outer: Vec<_> = windows.iter().map(|w| w.outer).collect();
    outer.sort_unstable();
    outer.dedup();
    if outer.len() > 64 {
        return Ok(None);
    }
    let mut strips = BTreeMap::<(bool, i32), Vec<&Window>>::new();
    let mut requests = Vec::new();
    for &window in windows {
        let (x, y) = board.position(window.outer);
        let (sx, _) = board.position(window.support);
        let vertical = x == sx;
        strips
            .entry((vertical, if vertical { y } else { x }))
            .or_default()
            .push(window);
        let core = window.mask << offsets[group.binary_search(&window.room).unwrap()];
        let support = all
            .iter()
            .position(|&c| c == window.support)
            .map_or(0, |at| 1 << at);
        requests.push((
            core | support,
            1 << outer.binary_search(&window.outer).unwrap(),
        ));
    }
    let check = |cells: &[usize], against: &[usize]| -> Vec<_> {
        cells
            .iter()
            .map(|&c| local_mask(against, board.neighbours(c)))
            .collect()
    };
    let cross = check(&all, &all);
    let adjacent = check(&outer, &outer);
    let touching = check(&outer, &all);
    let unavailable = local_mask(
        &outer,
        &outer
            .iter()
            .copied()
            .filter(|&c| board.neighbours(c).iter().any(|&n| answer.is_black(n)))
            .collect::<Vec<_>>(),
    );
    let mut remaining = 0;
    let mut rejected_capacity = 0;
    let mut common_black = u64::MAX;
    let mut ever_black = 0;
    let mut common_outer = u64::MAX;
    let mut witness = Vec::new();
    let mut choice = vec![0; selected.len()];
    for _ in 0..placements {
        if !work::spend((4 + requests.len() / 4) as u64) {
            return Ok(None);
        }
        let black = selected
            .iter()
            .enumerate()
            .map(|(at, room)| room.patterns[choice[at]] << offsets[at])
            .fold(0, |a, b| a | b);
        for (at, room) in selected.iter().enumerate() {
            choice[at] += 1;
            if choice[at] < room.patterns.len() {
                break;
            }
            choice[at] = 0;
        }
        if bits(black).any(|at| cross[at] & black != 0) {
            continue;
        }
        let forced = requests
            .iter()
            .filter(|&&(inside, _)| inside & black == 0)
            .fold(0, |mask, &(_, outside)| mask | outside);
        if bits(forced).any(|at| adjacent[at] & forced != 0) {
            rejected_capacity += 1;
            continue;
        }
        if forced & unavailable != 0 || bits(forced).any(|at| touching[at] & black != 0) {
            continue;
        }
        remaining += 1;
        common_black &= black;
        ever_black |= black;
        common_outer &= forced;
        if witness.len() < 8 {
            witness.push((
                bits(black).map(|at| all[at]).collect(),
                bits(forced).map(|at| outer[at]).collect(),
            ));
        }
    }
    if rejected_capacity == 0 {
        return Ok(None);
    }
    if remaining == 0 {
        return Err(());
    }
    let mut writes = Vec::new();
    for (at, &cell) in all.iter().enumerate() {
        if !answer.is_unknown(cell) {
            continue;
        }
        let room = selected
            .iter()
            .position(|r| r.id == board.room_id(cell))
            .unwrap();
        let bit = 1 << (at - offsets[room]);
        let inherently_fixed = selected[room].patterns.iter().all(|&p| p & bit == 0)
            || selected[room].patterns.iter().all(|&p| p & bit != 0);
        if inherently_fixed {
            continue;
        }
        if common_black & (1 << at) != 0 {
            writes.push((cell, CellState::Black));
        } else if ever_black & (1 << at) == 0 {
            writes.push((cell, CellState::White));
        }
    }
    writes.extend(bits(common_outer).map(|at| (outer[at], CellState::Black)));
    if writes.is_empty() {
        return Ok(None);
    }
    writes.sort_unstable_by_key(|&(cell, _)| cell);
    let bands = strips
        .into_values()
        .map(|windows| {
            let mut outer: Vec<_> = windows.iter().map(|w| w.outer).collect();
            outer.sort_by_key(|&c| board.position(c));
            outer.dedup();
            let mut inner: Vec<_> = windows
                .iter()
                .map(|w| w.support)
                .filter(|&c| !answer.is_white(c))
                .collect();
            inner.sort_unstable();
            inner.dedup();
            // Duplicate demand slots never contribute twice to a band lower bound.
            let mut counted = BTreeSet::new();
            let lower = selected
                .iter()
                .map(|room| {
                    let own: Vec<_> = windows
                        .iter()
                        .filter(|w| rooms[w.room].id == room.id && counted.insert(w.outer))
                        .collect();
                    room.patterns
                        .iter()
                        .map(|&p| own.iter().filter(|w| p & w.mask == 0).count())
                        .min()
                        .unwrap() as u32
                })
                .sum();
            let mut capacity = 0;
            let mut last = None;
            for &cell in &outer {
                if last.is_none_or(|near| !board.neighbours(cell).contains(&near)) {
                    capacity += 1;
                    last = Some(cell);
                }
            }
            let mut adjacent_requests = Vec::new();
            for (at, a) in windows.iter().enumerate() {
                for b in &windows[at + 1..] {
                    if a.room == b.room && board.neighbours(a.outer).contains(&b.outer) {
                        let support = [a.support, b.support]
                            .into_iter()
                            .filter(|&c| !answer.is_white(c))
                            .collect();
                        adjacent_requests.push((vec![a.outer, b.outer], support));
                    }
                }
            }
            Band {
                outer,
                inner,
                lower,
                capacity,
                adjacent_requests,
                windows: windows.iter().map(|w| w.id).collect(),
            }
        })
        .collect();
    let rooms = selected.iter().map(|room| room.id).collect();
    let mut step = Move::new(STRIP_STAGE, placements, Seed::Room(selected[0].id), writes);
    step.strip_proof = Some(Proof {
        rooms,
        bands,
        placements,
        remaining,
        rejected_capacity,
        witness,
    });
    Ok(Some(step))
}
