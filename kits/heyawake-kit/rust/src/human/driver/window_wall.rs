//! Candidate black walls backed by windows, verified against the white graph.
use crate::profile::{measure, probe};

use super::{region, AnswerModel, Board, CellState, Move, Probe, Seed, HW};

const MAX_WINDOWS: usize = 3;
const MAX_OPEN: usize = 3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    windows: Vec<usize>,
    open: Vec<Vec<usize>>,
    classic: bool,
    cases: usize,
}

impl Proof {
    pub(super) fn json(&self, board: &Board) -> String {
        let windows = self
            .windows
            .iter()
            .zip(&self.open)
            .map(|(&id, open)| {
                format!(
                    "{{\"id\":{id},\"cells\":{},\"open\":{}}}",
                    region::coords(board, &board.windows()[id]),
                    region::coords(board, open),
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            ",\"hw\":{{\"windows\":[{windows}],\"classic\":{},\"cases\":{}}}",
            self.classic, self.cases,
        )
    }
}

struct Components(Vec<usize>);

impl Components {
    fn new(board: &Board, answer: &AnswerModel) -> Self {
        let exterior = board.cell_count();
        let mut components = Self((0..=exterior).collect());
        for (cell, state) in answer.cells().iter().enumerate() {
            if *state != CellState::Black {
                continue;
            }
            if board.border_arcs(cell) != 0 {
                components.join(cell, exterior);
            }
            for &near in board.diagonals(cell) {
                if near < cell && answer.is_black(near) {
                    components.join(cell, near);
                }
            }
        }
        for cell in 0..exterior {
            components.0[cell] = components.root(cell);
        }
        components
    }

    fn root(&self, mut cell: usize) -> usize {
        while self.0[cell] != cell {
            cell = self.0[cell];
        }
        cell
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.0[a.min(b)] = a.max(b);
        }
    }
}

fn contacts<'a>(
    board: &'a Board,
    answer: &'a AnswerModel,
    cell: usize,
) -> impl Iterator<Item = usize> + 'a {
    board
        .diagonals(cell)
        .iter()
        .copied()
        .filter(move |&near| answer.is_black(near))
        .chain((board.border_arcs(cell) != 0).then_some(board.cell_count()))
}

type Graph = Vec<Vec<(usize, usize)>>;

pub(super) fn next(board: &Board, answer: &AnswerModel, detail: bool) -> Probe {
    let exterior = board.cell_count();
    let mut components = None;
    let mut graph = None;
    let mut open_windows = Vec::new();
    for (id, window) in board.windows().iter().enumerate() {
        // Screen out windows before constructing the component graph. Each
        // uncoloured cell must touch at least two possible component endpoints.
        let mut open = [0; MAX_OPEN];
        let mut len = 0;
        for &cell in window {
            if answer.is_black(cell) {
                len = 0;
                break;
            }
            if answer.is_unknown(cell) {
                if len == MAX_OPEN || contacts(board, answer, cell).take(2).count() < 2 {
                    len = 0;
                    break;
                }
                open[len] = cell;
                len += 1;
            }
        }
        if len < 2 {
            continue;
        }
        let comp = components.get_or_insert_with(|| Components::new(board, answer));
        let roots = |cell| contacts(board, answer, cell).map(|endpoint| comp.0[endpoint]);
        let mut common: Vec<_> = roots(open[0])
            .filter(|&root| {
                open[1..len]
                    .iter()
                    .all(|&cell| roots(cell).any(|r| root == r))
            })
            .collect();
        common.sort_unstable();
        common.dedup();
        if common.len() < 2 {
            continue;
        }
        let graph: &mut Graph = graph.get_or_insert_with(|| vec![Vec::new(); exterior + 1]);
        let at = open_windows.len();
        open_windows.push((id, open, len));
        for (i, &a) in common.iter().enumerate() {
            for &b in &common[i + 1..] {
                graph[a].push((b, at));
                graph[b].push((a, at));
            }
        }
    }
    let Some(graph) = graph else { return Ok(None) };
    let comp = components.unwrap();
    let mut path = Path::new(exterior + 1);
    let mut verifier = Verifier::new(board, answer);
    for (cell, state) in answer.cells().iter().enumerate() {
        if *state != CellState::Unknown
            || board
                .neighbours(cell)
                .iter()
                .any(|&near| answer.is_black(near))
        {
            continue;
        }
        let mut roots = [exterior; 5];
        let mut len = 0;
        for endpoint in contacts(board, answer, cell) {
            let root = comp.0[endpoint];
            if !graph[root].is_empty() && !roots[..len].contains(&root) {
                roots[len] = root;
                len += 1;
            }
        }
        for (i, &a) in roots[..len].iter().enumerate() {
            for &b in &roots[i + 1..len] {
                let Some(mut ids) = path.between(&graph, a, b, None) else {
                    continue;
                };
                ids.sort_unstable();
                ids.dedup();
                if ids.len() > MAX_WINDOWS {
                    measure("HW-window-cap", || ());
                    continue;
                }
                let windows: Vec<_> = ids
                    .iter()
                    .map(|&at| {
                        let (_, open, len) = &open_windows[at];
                        &open[..*len]
                    })
                    .collect();
                let Some(cases) = measure("HW-verify", || verifier.check(cell, &windows)) else {
                    continue;
                };
                let (id, _, _) = open_windows[ids[0]];
                let mut step =
                    Move::new(HW, cases, Seed::Window(id), vec![(cell, CellState::White)]);
                if detail {
                    step.wall_proof = Some(Proof {
                        windows: ids.iter().map(|&at| open_windows[at].0).collect(),
                        classic: windows.len() == 1 && classic(board, answer, windows[0]),
                        open: windows.iter().map(|cells| cells.to_vec()).collect(),
                        cases,
                    });
                }
                return Ok(Some(step));
            }
        }
    }
    Ok(None)
}

fn classic(board: &Board, answer: &AnswerModel, open: &[usize]) -> bool {
    let [a, b] = open else { return false };
    let (ax, ay) = board.position(*a);
    let (bx, by) = board.position(*b);
    if ax.abs_diff(bx) + ay.abs_diff(by) != 2 || (ax != bx && ay != by) {
        return false;
    }
    let middle = board.index((ax + bx) / 2, (ay + by) / 2);
    answer.is_white(middle)
        && board
            .diagonals(*a)
            .iter()
            .filter(|&&near| answer.is_black(near) && board.diagonals(*b).contains(&near))
            .count()
            == 2
}

struct Path {
    visited: Vec<usize>,
    parents: Vec<(usize, usize)>,
    queue: Vec<usize>,
    revision: usize,
}

impl Path {
    fn new(size: usize) -> Self {
        Self {
            visited: vec![0; size],
            parents: vec![(0, 0); size],
            queue: Vec::new(),
            revision: 0,
        }
    }

    fn between(
        &mut self,
        graph: &Graph,
        a: usize,
        b: usize,
        skip_window: Option<usize>,
    ) -> Option<Vec<usize>> {
        self.revision += 1;
        self.visited[a] = self.revision;
        self.queue.clear();
        self.queue.push(a);
        let mut head = 0;
        while let Some(&cell) = self.queue.get(head) {
            head += 1;
            for &(near, window) in &graph[cell] {
                if self.visited[near] == self.revision || skip_window == Some(window) {
                    continue;
                }
                self.visited[near] = self.revision;
                self.parents[near] = (cell, window);
                if near == b {
                    let mut path = Vec::new();
                    let mut pos = b;
                    while pos != a {
                        let (previous, window) = self.parents[pos];
                        path.push(window);
                        pos = previous;
                    }
                    return Some(path);
                }
                self.queue.push(near);
            }
        }
        None
    }
}

struct Verifier<'a> {
    board: &'a Board,
    answer: &'a AnswerModel,
    window_bits: Vec<usize>,
    seen: Vec<usize>,
    queue: Vec<usize>,
    revision: usize,
}

impl<'a> Verifier<'a> {
    fn new(board: &'a Board, answer: &'a AnswerModel) -> Self {
        Self {
            board,
            answer,
            window_bits: vec![0; board.cell_count()],
            seen: vec![0; board.cell_count()],
            queue: Vec::new(),
            revision: 0,
        }
    }

    fn check(&mut self, target: usize, windows: &[&[usize]]) -> Option<usize> {
        self.verify(Some(target), windows)
    }

    fn verify(&mut self, target: Option<usize>, windows: &[&[usize]]) -> Option<usize> {
        // One bit per cell, even when windows overlap. Hence every colouring of
        // the union occurs exactly once, including those with extra blacks.
        let mut cells: Vec<_> = windows
            .iter()
            .flat_map(|open| open.iter().copied())
            .collect();
        cells.sort_unstable();
        cells.dedup();
        // The connectivity scan queries these bits for every visited neighbour.
        for (at, &cell) in cells.iter().enumerate() {
            self.window_bits[cell] = 1 << at;
        }
        let masks: Vec<usize> = windows
            .iter()
            .map(|open| open.iter().map(|&cell| self.window_bits[cell]).sum())
            .collect();
        let result = self.verify_masks(target, &cells, &masks);
        for cell in cells {
            self.window_bits[cell] = 0;
        }
        result
    }

    fn verify_masks(
        &mut self,
        target: Option<usize>,
        cells: &[usize],
        masks: &[usize],
    ) -> Option<usize> {
        let bit = |cell: usize| self.window_bits[cell];
        let mut cases = 0;
        let target_bit = target.map_or(0, bit);
        for mask in 1..1 << cells.len() {
            if masks.iter().any(|window| mask & window == 0) || target_bit & !mask != 0 {
                continue;
            }
            let black =
                |cell| self.answer.is_black(cell) || Some(cell) == target || bit(cell) & mask != 0;
            if target
                .into_iter()
                .chain(cells.iter().copied().filter(|&cell| bit(cell) & mask != 0))
                .any(|cell| self.board.neighbours(cell).iter().any(|&near| black(near)))
            {
                continue;
            }
            // Unselected window cells and neighbours of any black are white.
            let white = |cell| {
                self.answer.is_white(cell)
                    || bit(cell) & !mask != 0
                    || self.board.neighbours(cell).iter().any(|&near| black(near))
            };
            let Some(start) =
                (0..self.board.cell_count()).find(|&cell| !black(cell) && white(cell))
            else {
                return None;
            };
            self.revision += 1;
            self.queue.clear();
            self.queue.push(start);
            self.seen[start] = self.revision;
            let mut head = 0;
            while let Some(&cell) = self.queue.get(head) {
                head += 1;
                for &near in self.board.neighbours(cell) {
                    if self.seen[near] != self.revision && !black(near) {
                        self.seen[near] = self.revision;
                        self.queue.push(near);
                    }
                }
            }
            if !(0..self.board.cell_count())
                .any(|cell| self.seen[cell] != self.revision && !black(cell) && white(cell))
            {
                return None;
            }
            cases += 1;
        }
        (cases != 0).then_some(cases)
    }
}

/// The walls already enclose white in every placement of the selected windows.
/// Use the same white-graph verifier as HW, without adding a target black.
pub(super) fn disconnects(board: &Board, answer: &AnswerModel) -> bool {
    let exterior = board.cell_count();
    let mut components = None;
    let mut verifier = None;
    let mut graph: Graph = vec![Vec::new(); exterior + 1];
    let mut windows = Vec::new();
    let mut edges = Vec::new();

    for window in board.windows() {
        let mut open = [0; MAX_OPEN];
        let mut len = 0;
        for &cell in window {
            if answer.is_black(cell) {
                len = 0;
                break;
            }
            if answer.is_unknown(cell) {
                if len == MAX_OPEN || contacts(board, answer, cell).take(2).count() < 2 {
                    len = 0;
                    break;
                }
                open[len] = cell;
                len += 1;
            }
        }
        if len < 2 {
            continue;
        }
        let verifier = verifier.get_or_insert_with(|| Verifier::new(board, answer));
        let open = &open[..len];
        if verifier.verify(None, &[open]).is_some() {
            return true;
        }

        let comp = components.get_or_insert_with(|| Components::new(board, answer));
        let roots = |cell| contacts(board, answer, cell).map(|endpoint| comp.0[endpoint]);
        let mut common: Vec<_> = roots(open[0])
            .filter(|&root| {
                open[1..]
                    .iter()
                    .all(|&cell| roots(cell).any(|other| root == other))
            })
            .collect();
        common.sort_unstable();
        common.dedup();
        if common.len() < 2 {
            continue;
        }
        let id = windows.len();
        windows.push(open.to_vec());
        for (i, &a) in common.iter().enumerate() {
            for &b in &common[i + 1..] {
                graph[a].push((b, id));
                graph[b].push((a, id));
                edges.push((a, b, id));
            }
        }
    }
    if edges.is_empty() {
        return false;
    }
    let verifier = verifier.as_mut().unwrap();
    let mut path = Path::new(exterior + 1);
    let mut tested = std::collections::HashSet::new();
    for (a, b, id) in edges {
        let Some(mut cycle) = path.between(&graph, a, b, Some(id)) else {
            continue;
        };
        cycle.push(id);
        cycle.sort_unstable();
        cycle.dedup();
        if cycle.len() <= MAX_WINDOWS && tested.insert(cycle.clone()) {
            let open: Vec<_> = cycle.iter().map(|&at| windows[at].as_slice()).collect();
            if verifier.verify(None, &open).is_some() {
                return true;
            }
        }
    }
    false
}

pub(super) fn branch(board: &Board, answer: &AnswerModel) -> Probe {
    probe("HW-branch", || next(board, answer, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(width: usize, xs: &[usize], blacks: &[(i32, i32)]) -> (Board, AnswerModel) {
        let height = 5;
        let mut horizontal = vec![false; width * (height - 1)];
        for y in [1, 2] {
            for &x in xs {
                horizontal[y * width + x] = true;
            }
        }
        let board = Board::new(
            width as i32,
            height as i32,
            vec![false; (width - 1) * height],
            horizontal,
            vec![None],
        )
        .unwrap();
        let answer = with_blacks(&board, blacks);
        (board, answer)
    }

    fn with_blacks(board: &Board, blacks: &[(i32, i32)]) -> AnswerModel {
        let mut answer = AnswerModel::new(board);
        for &(x, y) in blacks {
            let cell = board.index(x, y);
            answer.set(cell, CellState::Black).unwrap();
            for &near in board.neighbours(cell) {
                answer.set(near, CellState::White).unwrap();
            }
        }
        answer
    }

    #[test]
    fn one_window_completes_a_wall() {
        let (board, answer) = position(5, &[2], &[(1, 2), (3, 2), (4, 3)]);
        let step = next(&board, &answer, true).unwrap().unwrap();
        assert_eq!(step.cells, [(5, CellState::White)]);
        let proof = step.wall_proof.unwrap();
        assert!(proof.classic);
        assert_eq!(proof.windows.len(), 1);
        assert_eq!(proof.cases, 3);
        // P itself touches the two components. Using P as both the proposed
        // black and the bridge would count the same connection twice.
        assert_eq!(Verifier::new(&board, &answer).check(7, &[&[7, 17]]), None);
    }

    #[test]
    fn two_windows_complete_a_wall() {
        let (board, answer) = position(7, &[2, 4], &[(1, 2), (3, 2), (5, 2), (6, 3)]);
        let step = next(&board, &answer, true).unwrap().unwrap();
        assert_eq!(step.cells, [(7, CellState::White)]);
        assert_eq!(step.wall_proof.unwrap().windows.len(), 2);
    }

    #[test]
    fn a_long_window_can_use_three_open_cells() {
        let mut horizontal = vec![false; 72];
        horizontal[2 * 9 + 4] = true;
        horizontal[5 * 9 + 4] = true;
        let board = Board::new(9, 9, vec![false; 72], horizontal, vec![None]).unwrap();
        let blacks = [
            (3, 1),
            (3, 5),
            (2, 2),
            (1, 3),
            (2, 4),
            (5, 1),
            (5, 5),
            (6, 2),
            (7, 3),
            (6, 4),
            (6, 0),
        ];
        let mut answer = with_blacks(&board, &blacks);
        answer.set(board.index(4, 3), CellState::White).unwrap();
        let step = next(&board, &answer, true).unwrap().unwrap();
        let proof = step.wall_proof.unwrap();
        assert_eq!(proof.open[0].len(), 3);
        assert_eq!(proof.cases, 7);
        assert_eq!(
            Verifier::new(&board, &answer).check(18, &[&proof.open[0]]),
            Some(7)
        );
    }

    #[test]
    fn a_shared_cell_is_one_black_and_cannot_close_two_gaps_by_itself() {
        let mut vertical = vec![false; 20];
        vertical[9] = true;
        vertical[10] = true;
        let mut horizontal = vec![false; 20];
        horizontal[7] = true;
        horizontal[12] = true;
        let board = Board::new(5, 5, vertical, horizontal, vec![None; 2]).unwrap();
        assert_eq!(board.windows(), &[vec![11, 12, 13], vec![7, 12, 17]]);
        let mut answer = AnswerModel::new(&board);
        answer.set(11, CellState::White).unwrap();
        answer.set(17, CellState::White).unwrap();
        let mut verifier = Verifier::new(&board, &answer);
        let open: &[&[usize]] = &[&[7, 12], &[12, 13]];
        assert_eq!(verifier.check(0, open), None);
        assert_eq!(verifier.check(12, open), None);
        assert_eq!(verifier.check(8, open), None);
        assert!(next(&board, &answer, true).unwrap().is_none());
    }
}
