//! 帯が交わるところの置き方をまとめて調べる。
//!
//! 幅の狭い帯なら、途中の境界を全部残しても手頃な大きさになる。終点側から、
//! 白・黒の両方の行先が同じ状態をまとめ直すとさらに小さい。これを使い回して
//! 別の帯から来た制約を通す。1 ビットで 1 通りを表し、64 通りまでを同時に通す。

use super::{scan, write, Band, ResultBand};
use crate::answer_methods::AnswerMethods;
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::earth::Earth;
use crate::reasons::LINKED_BANDS;
use crate::status::Status;
use std::collections::HashMap;

mod families;
use families::room_choices;

#[derive(Default)]
pub(super) struct Diagram {
    width: usize,
    // 終点側から (マス, この層の始まり, 終わり)。0 は行き止まり、1 は終点。
    layers: Vec<(usize, usize, usize)>,
    arcs: Vec<[u32; 2]>,
    // 制約を足す前に、この図だけで各マスを通過できる色。
    support: Vec<[u64; 2]>,
}

impl Diagram {
    pub(super) fn reduce(&mut self, cells: &[usize], edges: Vec<Vec<[u32; 2]>>, ends: usize) {
        self.arcs = vec![[0; 2]; 2];
        let mut to = vec![1; ends + 1];
        to[0] = 0;
        let mut index = HashMap::new();
        for (&cell, layer) in cells.iter().zip(edges).rev() {
            let start = self.arcs.len();
            index.clear();
            index.insert([0, 0], 0);
            let mut before = Vec::with_capacity(layer.len() + 1);
            before.push(0);
            for [a, b] in layer {
                let key = [to[a as usize], to[b as usize]];
                let name = *index.entry(key).or_insert_with(|| {
                    self.arcs.push(key);
                    self.arcs.len() as u32 - 1
                });
                before.push(name);
            }
            self.layers.push((cell, start, self.arcs.len()));
            // 前向きに到達した節点のうち、終点への道があるものだけが残っている。
            let mut colours = [0; 2];
            for &[a, b] in &self.arcs[start..] {
                if a != 0 {
                    colours[0] = !0;
                }
                if b != 0 {
                    colours[1] = !0;
                }
            }
            self.support.push(colours);
            to = before;
        }
        debug_assert_eq!(to[1] as usize + 1, self.arcs.len());
    }

    /// 前回の出力そのものを再び通しても、残っている道は変わらない。
    /// 消えた場合のビットは、ほかの帯の条件を強めることがないので無視できる。
    fn unchanged(&self, possible: &[[u64; 2]], live: u64, previous: &[[u64; 2]]) -> bool {
        self.layers
            .iter()
            .zip(previous)
            .all(|(&(c, _, _), &[a, b])| {
                let [w, k] = possible[c];
                ((w ^ a) | (k ^ b)) & live == 0
            })
    }

    /// 終点から始めると、まず各節点で子の値を 2 つ読むだけで済む。
    /// 始点からは、終点まで行ける場合だけを子に配る。行き止まりが多いほど
    /// あちこちの節点への書き込みを減らせる。
    fn filter(&self, possible: &mut [[u64; 2]], live: &mut u64, marks: &mut Vec<u64>) -> bool {
        marks.resize(self.arcs.len() * 2, 0);
        let (after, before) = marks.split_at_mut(self.arcs.len());
        // 終点側の番号から順に全要素を上書きするので、after は初期化不要。
        after[0] = 0;
        after[1] = *live;
        for &(cell, start, end) in &self.layers {
            let [white, black] = possible[cell];
            for i in start..end {
                let [a, b] = self.arcs[i];
                after[i] = (white & after[a as usize]) | (black & after[b as usize]);
            }
        }
        let root = self.arcs.len() - 1;
        *live &= after[root];
        if *live == 0 {
            return false;
        }
        before.fill(0);
        before[root] = *live;
        let mut changed = false;
        for &(cell, start, end) in self.layers.iter().rev() {
            let [white, black] = possible[cell];
            let (mut can_white, mut can_black) = (0, 0);
            for i in start..end {
                let here = before[i];
                if here == 0 {
                    continue;
                }
                let [a, b] = self.arcs[i];
                let w = here & white & after[a as usize];
                let k = here & black & after[b as usize];
                can_white |= w;
                can_black |= k;
                before[a as usize] |= w;
                before[b as usize] |= k;
            }
            changed |= ((white ^ can_white) | (black ^ can_black)) & *live != 0;
            possible[cell] = [can_white, can_black];
        }
        changed
    }
}

fn diagrams(board: &Board, model: &AnswerModel) -> Result<Vec<Diagram>, ()> {
    let mut diagrams = Vec::new();
    if crate::tuning::bands() >= 6 {
        // 部屋の数字を丸ごと見ながら、その両端または片側の廊下の窓を含める。
        let mut spent = 0;
        for (id, n) in board.clue_rooms() {
            let room = board.room(id);
            if n < 3 || !room.cells.iter().any(|&i| model.is_unknown(i)) {
                continue;
            }
            let b = room.bounds;
            let dx = b.max_x - b.min_x + 1;
            let dy = b.max_y - b.min_y + 1;
            if dx.min(dy) > 8 {
                continue;
            }
            let transpose = dx > dy;
            for (front, back, cap) in [(0, 0, 0), (1, 1, 1), (3, 0, 0), (0, 3, 0)] {
                if spent >= 9_000_000 {
                    break;
                }
                let (l, r, t, bottom) = if transpose {
                    (cap, cap, front, back)
                } else {
                    (front, back, cap, cap)
                };
                let x = (b.min_x - l).max(0);
                let y = (b.min_y - t).max(0);
                let dx = (b.max_x + r + 1).min(board.cols) - x;
                let dy = (b.max_y + bottom + 1).min(board.rows) - y;
                let (w, h) = if transpose { (dy, dx) } else { (dx, dy) };
                if w > 8 || w < 2 || h < 2 {
                    continue;
                }
                let band = Band {
                    x,
                    y,
                    w: w as usize,
                    h: h as usize,
                    transpose,
                    reverse: false,
                };
                let mut graph = Diagram { width: band.w, ..Diagram::default() };
                let mut work = 450_000;
                match scan(board, model, band, &mut work, Some(&mut graph)) {
                    ResultBand::Broken => return Err(()),
                    ResultBand::Done(_) => diagrams.push(graph),
                    _ => {}
                }
                spent += 450_000 - work;
            }
        }
    }
    for transpose in [false, true] {
        let full = Band::whole(board, transpose);
        if full.w < 4 {
            continue;
        }
        let mut start = 0;
        while start < full.w - 1 {
            let mut size = 4;
            for w in (4..=7.min(full.w - start)).rev() {
                let band = Band {
                    x: if transpose { 0 } else { start as i32 },
                    y: if transpose { start as i32 } else { 0 },
                    w,
                    ..full
                };
                let mut diagram = Diagram { width: band.w, ..Diagram::default() };
                let mut work = 250_000;
                match scan(board, model, band, &mut work, Some(&mut diagram)) {
                    ResultBand::Skipped => continue,
                    ResultBand::Broken => return Err(()),
                    ResultBand::Done(_) => {
                        diagrams.push(diagram);
                        size = w;
                        break;
                    }
                }
            }
            if start + size >= full.w {
                break;
            }
            start = (start + size / 2).min(full.w - 4);
        }
    }
    // ある帯が丸ごと別の帯に入るなら、そこだけの窓・数字・連結は広い方も
    // すべて調べている。重なる図を何千組もの置き方に通す前に取り除く。
    diagrams.sort_by_key(|d| std::cmp::Reverse(d.layers.len()));
    let mut keep: Vec<Diagram> = Vec::new();
    let mut covers: Vec<Vec<usize>> = vec![Vec::new(); board.cell_count()];
    for d in diagrams {
        if covers[d.layers[0].0]
            .iter()
            .any(|i| d.layers.iter().all(|&(c, _, _)| covers[c].contains(i)))
        {
            continue;
        }
        for &(c, _, _) in &d.layers {
            covers[c].push(keep.len());
        }
        keep.push(d);
    }
    keep.sort_by_key(|d| d.arcs.len());
    Ok(keep)
}

/// 帯をはみ出す黒の連なりも調べる。今の黒と合わせて輪になる候補は白。
fn global(
    board: &Board,
    possible: &mut [[u64; 2]],
    live: &mut u64,
    forbidden: &[Conflict],
) -> bool {
    let mut changed = false;
    for &((a, k), (b, j)) in forbidden {
        let left = !possible[a][1 - k] & *live;
        let right = !possible[b][1 - j] & *live;
        *live &= !(left & right);
        changed |= (possible[b][j] & left | possible[a][k] & right) & *live != 0;
        possible[a][k] &= !right;
        possible[b][j] &= !left;
    }
    // 帯に完全に入らない長い窓。黒を置ける場所が一つなら白を消す。
    for window in board.windows() {
        let (mut any, mut two) = (0, 0);
        for &cell in window {
            let black = possible[cell][1];
            two |= any & black;
            any |= black;
        }
        *live &= any;
        for &cell in window {
            let ban = possible[cell][1] & !two & *live;
            changed |= possible[cell][0] & ban != 0;
            possible[cell][0] &= !ban;
        }
    }
    let mut todo = *live;
    let clues = board.clue_rooms();
    'case: while todo != 0 {
        let bit = todo & todo.wrapping_neg();
        todo ^= bit;
        for &(id, n) in &clues {
            let cells = &board.room(id).cells;
            let min = cells.iter().filter(|&&c| possible[c][0] & bit == 0).count() as i32;
            let max = cells.iter().filter(|&&c| possible[c][1] & bit != 0).count() as i32;
            if min > n || max < n {
                *live &= !bit;
                continue 'case;
            }
            if min == n || max == n {
                for &c in cells {
                    if possible[c][0] & possible[c][1] & bit != 0 {
                        possible[c][usize::from(min == n)] &= !bit;
                        changed = true;
                    }
                }
            }
        }
        let mut a = AnswerModel::new(board);
        for (i, p) in possible.iter().enumerate() {
            if p[0] & bit == 0 {
                if p[1] & bit == 0 || board.neighbours(i).iter().any(|&j| a.is_black(j)) {
                    *live &= !bit;
                    continue 'case;
                }
                a.set(i, CellState::Black).unwrap();
            }
        }
        let Some(earth) = Earth::build(board, &a) else {
            *live &= !bit;
            continue;
        };
        for (cell, p) in possible.iter_mut().enumerate() {
            if p[0] & p[1] & bit != 0
                && (board.neighbours(cell).iter().any(|&j| a.is_black(j))
                    || earth.would_cycle(board, cell, |j| a.is_black(j)))
            {
                p[1] &= !bit;
                changed = true;
            }
        }
    }
    changed
}

/// 3×3 の中だけで隣接禁を満たす置き方は 63 通り。
fn choices(board: &Board, cells: &[usize]) -> Vec<[u64; 2]> {
    debug_assert_eq!(cells.len(), 9);
    let mut masks = vec![[0; 2]; cells.len()];
    let mut bit = 1u64;
    let mut adjacent = vec![0; cells.len()];
    for (i, &cell) in cells.iter().enumerate() {
        for (j, &other) in cells[..i].iter().enumerate() {
            if board.neighbours(cell).contains(&other) {
                adjacent[i] |= 1 << j;
            }
        }
    }
    for mask in 0..(1 << cells.len()) {
        if adjacent
            .iter()
            .enumerate()
            .any(|(i, neigh)| mask & (1 << i) != 0 && mask & neigh != 0)
        {
            continue;
        }
        for (i, p) in masks.iter_mut().enumerate() {
            p[(mask >> i) & 1] |= bit;
        }
        bit <<= 1;
    }
    masks
}

type Conflict = ((usize, usize), (usize, usize));

fn propagate(
    board: &Board,
    diagrams: &[Diagram],
    possible: &mut [[u64; 2]],
    mut live: u64,
    work: &mut usize,
    forbidden: &[Conflict],
) -> (u64, usize) {
    let mut marks = Vec::new();
    let mut rounds = 0;
    let mut previous = vec![Vec::new(); diagrams.len()];
    loop {
        rounds += 1;
        let mut changed = global(board, possible, &mut live, forbidden);
        for (d, last) in diagrams.iter().zip(&mut previous) {
            if live == 0 {
                break;
            }
            // 省略しても調べる範囲や順番が変わらないよう、元の節点数で予算を引く。
            *work = work.saturating_sub(d.arcs.len());
            let prior = if last.is_empty() { &d.support } else { &*last };
            if d.unchanged(possible, live, prior) {
                continue;
            }
            changed |= d.filter(possible, &mut live, &mut marks);
            last.clear();
            last.extend(d.layers.iter().map(|&(c, _, _)| possible[c]));
        }
        if live == 0 || !changed || *work == 0 {
            break;
        }
    }
    (live, rounds)
}

fn attempt(
    board: &Board,
    diagrams: &[Diagram],
    base: &mut [[u64; 2]],
    seed: &[usize],
    work: &mut usize,
    forbidden: &mut Vec<Conflict>,
) -> Result<bool, ()> {
    let masks = choices(board, seed);
    let mut live = masks[0][0] | masks[0][1];
    let mut possible = base.to_vec();
    for (&c, mask) in seed.iter().zip(masks) {
        for k in 0..2 {
            possible[c][k] &= mask[k];
        }
        live &= possible[c][0] | possible[c][1];
    }
    let (live, rounds) = propagate(board, diagrams, &mut possible, live, work, forbidden);
    if live == 0 {
        return Err(());
    }
    let mut fixed = 0;
    // 「このマスが黒なら、あのマスは白」のような組み合わせも、次の帯で使う。
    // 二つの色の成立する場合が互いに素なら、どの解でも同時には現れない。
    if crate::tuning::bands() >= 6 && forbidden.len() < 100_000 {
        for &i in seed {
            if possible[i][0] & live == 0 || possible[i][1] & live == 0 {
                continue;
            }
            for (j, v) in possible.iter().enumerate() {
                if i == j || v[0] & live == 0 || v[1] & live == 0 {
                    continue;
                }
                for a in 0..2 {
                    for b in 0..2 {
                        if possible[i][a] & v[b] & live == 0 {
                            forbidden.push(((i, a), (j, b)));
                        }
                    }
                }
            }
        }
    }
    for (p, a) in possible.iter().zip(base) {
        for k in 0..2 {
            if p[k] & live == 0 && a[k] != 0 {
                a[k] = 0;
                fixed += 1;
            }
        }
    }
    if fixed != 0 && crate::tuning::band_trace() > 0 {
        eprintln!(
            "LINK\t{:?}\trounds={rounds}\tlive={}\tforced={fixed}",
            board.position(seed[0]),
            live.count_ones()
        );
    }
    Ok(fixed != 0)
}

pub(super) fn linked_bands(answer: &mut AnswerMethods<'_>) -> Status {
    let board = answer.board;
    if board.cols < 3 || board.rows < 3 {
        return Status::Stopped;
    }
    let Ok(mut graphs) = diagrams(board, answer.answer) else {
        return Status::Broken;
    };
    if graphs.is_empty() {
        return Status::Stopped;
    }
    let mut base: Vec<_> = answer
        .answer
        .cells()
        .iter()
        .map(|&c| match c {
            CellState::Black => [0, !0],
            CellState::White => [!0, 0],
            CellState::Unknown => [!0, !0],
        })
        .collect();
    let mut work = crate::tuning::link_work();
    let mut seeds = Vec::new();
    for y in (0..board.rows - 2).step_by(2) {
        for x in (0..board.cols - 2).step_by(2) {
            let seed: Vec<_> = (y..y + 3)
                .flat_map(|r| (x..x + 3).map(move |c| board.index(c, r)))
                .collect();
            let score: usize = seed.iter().map(|&i| board.cell_windows(i).len()).sum();
            seeds.push((score, seed));
        }
    }
    seeds.sort_by_key(|s| std::cmp::Reverse(s.0));
    if crate::tuning::band_trace() > 0 {
        eprintln!(
            "LINK\tgraphs={}\tnodes={}\tseeds={}",
            graphs.len(),
            graphs.iter().map(|d| d.arcs.len()).sum::<usize>(),
            seeds.len()
        );
    }
    let mut forbidden = Vec::new();
    if crate::tuning::bands() >= 7
        && room_choices(board, answer.answer, &mut graphs, &mut base, &mut work).is_err()
    {
        return Status::Broken;
    }
    for pass in 0..if crate::tuning::bands() >= 6 { 2 } else { 1 } {
        for (_, seed) in &seeds {
            if work == 0 {
                break;
            }
            if !seed.iter().any(|&i| base[i][0] & base[i][1] != 0) {
                continue;
            }
            if attempt(board, &graphs, &mut base, seed, &mut work, &mut forbidden).is_err() {
                return Status::Broken;
            }
        }
        if crate::tuning::band_trace() > 0 {
            eprintln!(
                "LINK\tpass={pass}\tforbidden={}\twork={work}",
                forbidden.len()
            );
        }
        seeds.reverse();
    }
    let forced = base
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            if !answer.answer.is_unknown(i) {
                return None;
            }
            if p[0] == 0 {
                Some((i, CellState::Black))
            } else if p[1] == 0 {
                Some((i, CellState::White))
            } else {
                None
            }
        })
        .collect();
    let result = write(answer, forced, LINKED_BANDS);
    if result == Status::Advanced && answer.recorder.as_ref().is_some_and(|r| r.borrow.is_some()) {
        let widths: Vec<_> = graphs.iter().map(|graph| graph.width).filter(|&width| width > 0).collect();
        super::record_widths(answer, &widths);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solution::validate_solution;

    #[test]
    fn all_local_patterns_are_represented() {
        let board = Board::new(3, 3, vec![false; 6], vec![false; 6], vec![None]).unwrap();
        let cells = Band::whole(&board, false).cells(&board);
        let a = choices(&board, &cells);
        assert_eq!((a[0][0] | a[0][1]).count_ones(), 63);
        for [w, k] in a {
            assert_eq!(w & k, 0);
            assert_eq!((w | k).count_ones(), 63);
        }
    }

    #[test]
    fn compressed_paths_remain_exact_for_each_case() {
        for n in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            let mut borders = vec![false; 9];
            borders[0] = true;
            borders[1] = true;
            let board = Board::new(4, 3, borders, vec![false; 8], vec![n]).unwrap();
            let model = AnswerModel::new(&board);
            let band = Band::whole(&board, false);
            let mut graph = Diagram { width: band.w, ..Diagram::default() };
            let mut budget = 100_000;
            let result = scan(&board, &model, band, &mut budget, Some(&mut graph));
            let cells = band.cells(&board);
            let mut supported = vec![[0u64; 2]; cells.len()];
            let mut possible = vec![[!0; 2]; cells.len()];
            // 前の 6 マスで場合分けし、後ろの 6 マスがどう塗れるかを見る。
            for (j, &cell) in cells[..6].iter().enumerate() {
                let mut black = 0u64;
                for k in 0..64 {
                    if k & (1 << j) != 0 {
                        black |= 1 << k;
                    }
                }
                possible[cell] = [!black, black];
            }
            let mut expected = 0u64;
            for mask in 0usize..4096 {
                let mut a = model.clone();
                for (j, &cell) in cells.iter().enumerate() {
                    a.set(
                        cell,
                        if mask & (1 << j) == 0 {
                            CellState::White
                        } else {
                            CellState::Black
                        },
                    )
                    .unwrap();
                }
                if validate_solution(&board, &a).is_empty() {
                    let bit = 1u64 << (mask % 64);
                    expected |= bit;
                    for (j, &cell) in cells.iter().enumerate() {
                        supported[cell][mask >> j & 1] |= bit;
                    }
                }
            }
            if matches!(result, ResultBand::Broken) {
                assert_eq!(expected, 0);
                continue;
            }
            assert!(matches!(result, ResultBand::Done(_)));
            let mut live = !0;
            graph.filter(&mut possible, &mut live, &mut vec![]);
            assert_eq!(live, expected);
            if live != 0 {
                assert_eq!(possible, supported);
            }
        }
    }
}
