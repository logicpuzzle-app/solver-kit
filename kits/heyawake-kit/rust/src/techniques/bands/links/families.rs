//! 置き方を部屋ごとに 64 通りずつ調べ、残った集合を他の部屋にも渡す。

use super::{propagate, scan, AnswerModel, Band, Board, CellState, Diagram, ResultBand};

/// 部屋の置き方ごとの各色の可能性を保存する。双方の色が生きているマスは
/// どちらでもよいと緩める。置き方の片方を捨てるときは根拠が必要。
struct Family {
    room: usize,
    parts: Vec<(Vec<[u64; 2]>, u64)>,
}

impl Family {
    /// 長方形の部屋なら、図の上で終点までの道を先に数えられる。
    /// 道が多すぎれば展開せず終了する。行き止まりをたどる仕事は要らない。
    fn rectangle(
        board: &Board,
        model: &AnswerModel,
        room: usize,
        limit: usize,
    ) -> Result<Option<Self>, ()> {
        let r = board.room(room);
        let b = r.bounds;
        let (dx, dy) = (
            (b.max_x - b.min_x + 1) as usize,
            (b.max_y - b.min_y + 1) as usize,
        );
        if dx * dy != r.cells.len() || dx.min(dy) > 8 || dx * dy > 100 {
            return Ok(None);
        }
        let band = Band {
            x: b.min_x,
            y: b.min_y,
            w: dx.min(dy),
            h: dx.max(dy),
            transpose: dx > dy,
            reverse: false,
        };
        let mut graph = Diagram::default();
        let mut steps = 1_250_000;
        match scan(board, model, band, &mut steps, Some(&mut graph)) {
            ResultBand::Broken => return Err(()),
            ResultBand::Skipped => return Ok(None),
            _ => {}
        }
        let mut paths = vec![0usize, 1];
        for &[a, b] in &graph.arcs[2..] {
            paths.push((paths[a as usize] + paths[b as usize]).min(limit + 1));
        }
        let root = paths.len() - 1;
        if paths[root] > limit {
            return Ok(None);
        }
        let mut parts = Vec::new();
        for first in (0..paths[root]).step_by(64) {
            let mut p = vec![[!0; 2]; board.cell_count()];
            let mut live = 0;
            for at in first..(first + 64).min(paths[root]) {
                let mut node = root;
                let mut rank = at;
                let bit = 1u64 << (at - first);
                live |= bit;
                for &(cell, _, _) in graph.layers.iter().rev() {
                    let [a, b] = graph.arcs[node];
                    let white = paths[a as usize];
                    if rank < white {
                        p[cell][1] &= !bit;
                        node = a as usize;
                    } else {
                        p[cell][0] &= !bit;
                        rank -= white;
                        node = b as usize;
                    }
                }
                debug_assert_eq!(node, 1);
            }
            parts.push((p, live));
        }
        Ok(Some(Self { room, parts }))
    }

    fn size(&self) -> usize {
        self.parts.iter().map(|p| p.1.count_ones() as usize).sum()
    }

    /// 部屋の中で先に分岐し、残りはその置き方に伴う色の制約として図にする。
    /// 全部のマスを保持する必要はなく、よく色が決まるものを選べばよい。
    fn diagram(&self, board: &Board, model: &AnswerModel) -> Diagram {
        let mut cells: Vec<usize> = board
            .room(self.room)
            .cells
            .iter()
            .copied()
            .filter(|&i| model.is_unknown(i))
            .collect();
        let mut extra = Vec::new();
        for c in 0..board.cell_count() {
            if board.room_id(c) == self.room || !model.is_unknown(c) {
                continue;
            }
            let n: u32 = self
                .parts
                .iter()
                .map(|(p, m)| ((p[c][0] ^ p[c][1]) & m).count_ones())
                .sum();
            if n != 0 {
                extra.push((std::cmp::Reverse(n), c));
            }
        }
        extra.sort_unstable();
        cells.extend(
            extra
                .into_iter()
                .take(80.min(50_000 / self.size()))
                .map(|p| p.1),
        );
        let mut edges: Vec<Vec<[u32; 2]>> = vec![vec![[0; 2]]; cells.len()];
        let mut count = vec![0; cells.len() + 1];
        for (p, mask) in &self.parts {
            let mut live = *mask;
            while live != 0 {
                let bit = live & live.wrapping_neg();
                live ^= bit;
                let mut from = 0;
                for (j, &cell) in cells.iter().enumerate() {
                    let options = p[cell];
                    if edges[j].len() <= from {
                        edges[j].resize(from + 1, [0; 2]);
                    }
                    let node = &mut edges[j][from];
                    let mut to = 0;
                    for k in 0..2 {
                        if options[k] & bit == 0 {
                            continue;
                        }
                        if node[k] != 0 {
                            to = node[k];
                        } else {
                            if to == 0 {
                                count[j + 1] += 1;
                                to = count[j + 1];
                            }
                            node[k] = to;
                        }
                    }
                    debug_assert_ne!(to, 0);
                    from = to as usize - 1;
                }
            }
        }
        let mut graph = Diagram::default();
        graph.reduce(&cells, edges, count[cells.len()] as usize);
        graph
    }

    /// 生き残った置き方の順序は保ち、穴を詰めて次も 64 通りずつ通せるようにする。
    fn compact(&mut self) {
        if self.parts.len() <= self.size().div_ceil(64) {
            return;
        }
        let mut packed = Vec::new();
        let mut pending = Vec::new();
        let mut at = 0;
        for (p, mut live) in self.parts.drain(..) {
            while live != 0 {
                let bit = live.trailing_zeros();
                live &= live - 1;
                if at == 0 {
                    pending = vec![[0u64; 2]; p.len()];
                }
                for (dest, source) in pending.iter_mut().zip(&p) {
                    dest[0] |= (source[0] >> bit & 1) << at;
                    dest[1] |= (source[1] >> bit & 1) << at;
                }
                at += 1;
                if at == 64 {
                    packed.push((std::mem::take(&mut pending), !0));
                    at = 0;
                }
            }
        }
        if at != 0 {
            packed.push((pending, (1 << at) - 1));
        }
        self.parts = packed;
    }

    /// 置き方が多いときは、まず部屋に重なる帯で絞る。離れた帯に通す前に、
    /// 部屋のすぐ外で破綻する置き方をまとめて落とせる。
    fn local(
        &mut self,
        board: &Board,
        graphs: &[Diagram],
        deferred: &[Diagram],
        base: &[[u64; 2]],
        work: &mut usize,
    ) {
        // 部屋のすぐ外も、黒の隣が白になることで制約を受ける。
        let mut close = vec![false; board.cell_count()];
        for &c in &board.room(self.room).cells {
            close[c] = true;
            for &n in board.neighbours(c) {
                close[n] = true;
            }
        }
        let mut local: Vec<_> = graphs
            .iter()
            .chain(deferred)
            .filter(|d| d.layers.iter().any(|&(c, _, _)| close[c]))
            .collect();
        local.sort_by_key(|d| d.arcs.len());
        let mut marks = Vec::new();
        for (p, live) in &mut self.parts {
            for (a, b) in p.iter_mut().zip(base) {
                a[0] &= b[0];
                a[1] &= b[1];
                *live &= a[0] | a[1];
            }
            for &cell in &board.room(self.room).cells {
                let black = !p[cell][0];
                for &n in board.neighbours(cell) {
                    p[n][1] &= !black;
                    *live &= p[n][0] | p[n][1];
                }
            }
        }
        // 先に同じ図へ全組を通す。1/4 以上のビットが空いたら詰め直して、
        // この先の大きな図に渡す組数を減らす。
        let initial = self.size();
        for _ in 0..2 {
            for d in &local {
                if *work == 0 {
                    break;
                }
                for (p, live) in &mut self.parts {
                    if *live == 0 || *work == 0 {
                        continue;
                    }
                    if !d.unchanged(p, *live, &d.support) {
                        d.filter(p, live, &mut marks);
                    }
                    *work = work.saturating_sub(d.arcs.len());
                }
                if self.size() <= self.parts.len() * 48 {
                    self.compact();
                }
            }
            // 半分以上落ちたときだけ、後の帯で増えた制約を前の帯へ戻す。
            if self.size() * 2 > initial || self.parts.is_empty() || *work == 0 {
                break;
            }
        }
        self.parts.retain(|p| p.1 != 0);
    }

    fn narrow(
        &mut self,
        board: &Board,
        graphs: &[Diagram],
        base: &mut [[u64; 2]],
        work: &mut usize,
    ) -> Result<bool, ()> {
        let mut support = vec![[false; 2]; board.cell_count()];
        let mut changed = false;
        let before = self.size();
        for (p, mask) in self.parts.iter_mut() {
            if *mask == 0 {
                continue;
            }
            for (a, b) in p.iter_mut().zip(base.iter()) {
                a[0] &= b[0];
                a[1] &= b[1];
                *mask &= a[0] | a[1];
            }
            if *work > 0 && *mask != 0 {
                let (valid, _) = propagate(board, graphs, p, *mask, work, &[]);
                *mask = valid;
            }
            for (a, s) in p.iter().zip(&mut support) {
                s[0] |= a[0] & *mask != 0;
                s[1] |= a[1] & *mask != 0;
            }
        }
        self.parts.retain(|p| p.1 != 0);
        if self.parts.is_empty() {
            return Err(());
        }
        let mut fixed = 0;
        for (p, s) in base.iter_mut().zip(support) {
            for k in 0..2 {
                if !s[k] && p[k] != 0 {
                    p[k] = 0;
                    changed = true;
                    fixed += 1;
                }
            }
        }
        let after = self.size();
        if crate::tuning::band_trace() > 0 && (before != after || fixed != 0) {
            eprintln!(
                "LINK\troom={}\tcases={before}\tlive={after}\tforced={fixed}",
                self.room
            );
        }
        Ok(changed || before != after)
    }
}

/// 各部屋で可能な置き方を絞り込み、共通部分だけでなく集合を隣の部屋に返す。
pub(super) fn room_choices(
    board: &Board,
    model: &AnswerModel,
    diagrams: &mut Vec<Diagram>,
    base: &mut [[u64; 2]],
    work: &mut usize,
) -> Result<(), ()> {
    use crate::techniques::room_patterns::list_patterns;
    let mut families = Vec::new();
    // 各組が持つ全マスの色の表は、全部屋を合わせて 128 MiB 以内にする。
    // 収まらない部屋は丸ごと見送り、不完全な候補表は作らない。
    let mut chunks_left = 128 * 1024 * 1024 / std::mem::size_of::<[u64; 2]>() / board.cell_count();
    for (id, n) in board.clue_rooms() {
        let room = board.room(id);
        if room.cells.len() > 100 || n < 1 || !room.cells.iter().any(|&c| model.is_unknown(c)) {
            continue;
        }
        if chunks_left == 0 {
            break;
        }
        let packed = n >= 10 && 3 * n >= room.cells.len() as i32;
        let (limit, nodes) = if packed {
            (24000, 2_000_000)
        } else {
            (6000, 450_000)
        };
        let limit = limit.min(chunks_left * 64);
        if packed {
            if let Some(family) = Family::rectangle(board, model, id, limit)? {
                chunks_left -= family.parts.len();
                families.push(family);
                continue;
            }
        }
        let Some(patterns) = list_patterns(board, model, id, n, limit, nodes)? else {
            continue;
        };
        let mut parts = Vec::new();
        for chunk in patterns.chunks(64) {
            let mut live = 0;
            let mut p = base.to_vec();
            for (i, pattern) in chunk.iter().enumerate() {
                let bit = 1u64 << i;
                live |= bit;
                for &(c, state) in pattern {
                    let k = usize::from(state == CellState::Black);
                    p[c][1 - k] &= !bit;
                }
            }
            parts.push((p, live));
        }
        chunks_left -= parts.len();
        families.push(Family { room: id, parts });
    }
    // 大きな部屋の制約を先に渡す。大きな図は最初の 2 周、直接重なる
    // 部屋だけに使い、候補が減ってから全部屋に通す。
    families.sort_by_key(|f| std::cmp::Reverse(board.room(f.room).cells.len()));
    let mut deferred = diagrams.split_off(diagrams.partition_point(|g| g.arcs.len() <= 40_000));
    let k = diagrams.len();
    for pass in 0..4 {
        if pass == 2 {
            diagrams.append(&mut deferred);
        }
        let mut moved = false;
        for (i, family) in families.iter_mut().enumerate() {
            if *work == 0 {
                diagrams.append(&mut deferred);
                return Ok(());
            }
            if pass == 0 && family.parts.len() >= 8 {
                family.local(board, diagrams, &deferred, base, work);
            }
            family.compact();
            moved |= family.narrow(board, diagrams, base, work)?;
            if pass == 0 {
                diagrams.push(family.diagram(board, model));
            } else {
                diagrams[k + i] = family.diagram(board, model);
            }
        }
        if !moved && deferred.is_empty() {
            break;
        }
    }
    diagrams.append(&mut deferred);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solution::validate_solution;
    use std::collections::HashSet;

    #[test]
    fn compact_keeps_both_colours_and_order_across_chunks() {
        let masks = [0x5555_5555_5555_5555u64, 0xffff_ffff_0000_0000, 0x491];
        let mut family = Family {
            room: 0,
            parts: Vec::new(),
        };
        let mut expected = Vec::new();
        for (chunk, mut live) in masks.into_iter().enumerate() {
            let mut p = vec![[0; 2]; 9];
            p[8] = [!0; 2];
            while live != 0 {
                let index = live.trailing_zeros() as usize;
                let n = chunk * 64 + index;
                expected.push(n);
                for k in 0..8 {
                    p[k][(n >> k) & 1] |= 1 << index;
                }
                live &= live - 1;
            }
            family.parts.push((p, masks[chunk]));
        }
        family.compact();
        assert_eq!(family.parts.len(), 2);
        assert_eq!(family.size(), expected.len());
        for (at, n) in expected.into_iter().enumerate() {
            let (p, live) = &family.parts[at / 64];
            let bit = 1 << (at % 64);
            assert_ne!(*live & bit, 0);
            for k in 0..8 {
                let colour = (n >> k) & 1;
                assert_ne!(p[k][colour] & bit, 0);
                assert_eq!(p[k][1 - colour] & bit, 0);
            }
            assert_eq!((p[8][0] & p[8][1]) & bit, bit);
        }
    }

    #[test]
    fn rectangle_ranks_cover_exactly_the_valid_patterns() {
        let board = Board::new(4, 4, vec![false; 12], vec![false; 12], vec![Some(3)]).unwrap();
        let model = AnswerModel::new(&board);
        let cells = Band::whole(&board, false).cells(&board);
        let mut valid = HashSet::new();
        for mask in 0u32..(1 << 16) {
            if mask.count_ones() != 3 {
                continue;
            }
            let mut a = model.clone();
            for (i, &c) in cells.iter().enumerate() {
                a.set(
                    c,
                    if mask & (1 << i) != 0 {
                        CellState::Black
                    } else {
                        CellState::White
                    },
                )
                .unwrap();
            }
            if validate_solution(&board, &a).is_empty() {
                valid.insert(mask);
            }
        }
        assert!(valid.len() > 64);
        assert!(Family::rectangle(&board, &model, 0, valid.len() - 1)
            .unwrap()
            .is_none());
        let family = Family::rectangle(&board, &model, 0, valid.len())
            .unwrap()
            .unwrap();
        let graph = family.diagram(&board, &model);
        assert_eq!(family.size(), valid.len());
        for (p, mut live) in family.parts {
            let mut test = p.clone();
            let mut supported = live;
            graph.filter(&mut test, &mut supported, &mut Vec::new());
            assert_eq!(supported, live);
            while live != 0 {
                let bit = live & live.wrapping_neg();
                live ^= bit;
                let mut mask = 0;
                for (i, &c) in cells.iter().enumerate() {
                    assert_ne!(p[c][0] & bit, p[c][1] & bit);
                    if p[c][1] & bit != 0 {
                        mask |= 1 << i;
                    }
                }
                assert!(valid.remove(&mask));
            }
        }
        assert!(valid.is_empty());
    }
}
