//! 大きな部屋では行の途中でも境界をまとめる。後から余分な黒を取り除けるので、
//! 同じ境界に来たら、置けた黒の最大数だけを残す。

use super::{Floor, Grid, Pass};

/// 6 ビットずつ、境界の黒の属する木を表す。5 ビットの番号と比較用の 1 ビット。
/// 0 は白。外周・確定黒を含む木はその番号、それ以外は最後に置いた黒の番号。
const ONES: u128 = (u128::MAX >> 2) / 63;
const HIGH: u128 = ONES << 5;

fn rename(groups: u128, a: u128, b: u128) -> u128 {
    if a == 0 || a == b {
        return groups;
    }
    // 各桁の上位を 1 にしてから引くと、借りはその桁で止まる。
    // a と一致した桁だけ上位ビットが消えるので、一括で b に置き換えられる。
    let x = groups ^ (a * ONES);
    let same = (!((x | HIGH) - ONES) & HIGH) >> 5;
    groups ^ (same * (a ^ b))
}

#[derive(Clone, Copy)]
struct Node {
    groups: u128,
    mask: usize,
    count: i32,
    penalty: i32,
}

fn insert(slots: &mut [u32], next: &mut Vec<Node>, node: Node) -> u32 {
    let g = node.groups;
    let h = (g as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ ((g >> 64) as u64).wrapping_mul(0xc2b2ae3d27d4eb4f);
    let mut at = (h ^ (h >> 32)) as usize & (slots.len() - 1);
    loop {
        let id = slots[at];
        if id == 0 {
            next.push(node);
            slots[at] = next.len() as u32;
            return slots[at];
        }
        let old = &mut next[id as usize - 1];
        if old.groups == node.groups {
            // 同じ境界なら下に足せる黒の数も同じ。余分な黒は後から白に戻せる。
            // ペナルティは枝刈り専用の下界なので、最大数を達成した道と別の道でもよい。
            old.count = old.count.max(node.count);
            old.penalty = old.penalty.min(node.penalty);
            return id;
        }
        at = (at + 1) & (slots.len() - 1);
    }
}

impl Grid {
    pub(super) fn frontier(&self, cells: usize, floor: &Floor, budget: usize) -> Option<Pass> {
        let w = self.width;
        if self.need == 0 || w + 1 + self.anchors > 21 {
            return None;
        }
        let limit = self.limit + (self.anchors == 0) as i32;
        let mut groups = 0u128;
        for i in w + 1..w + 1 + self.anchors {
            groups |= (i as u128 + 1) << (6 * i);
        }
        let mut nodes = vec![Node {
            groups,
            mask: 0,
            count: 0,
            penalty: 0,
        }];
        let mut next = Vec::new();
        let mut slots = Vec::new();
        let mut edges = Vec::new();
        let mut work = 0;
        for row in 0..self.height {
            // 上の行の左上を消した場所を、今のマスに再利用する。
            // 行替わりで境界の先頭だけを移し、木の名前は変えずに済ませる。
            let slot = |c| (c + (w + 1) - row % (w + 1)) % (w + 1);
            for col in 0..w {
                if work + nodes.len() > budget || nodes.len() > 300_000
                    || !crate::work::spend((14 * nodes.len()) as u64)
                {
                    return None;
                }
                work += nodes.len();
                let last = col + 1 == w;
                let end = last && row + 1 == self.height;
                let bit = 1 << col;
                let free = self.open[row] & bit as u64 != 0;
                let cost = (self.points[row] & (bit as u64) != 0) as i32;
                let right = (last && (self.points[row] >> w) != 0) as i32;
                let save = self.saving[row][col];
                let anchors = &self.anchors_at[row][col];
                let me = slot(col);
                let up = slot(col + 1);
                let ur = slot(col + 2);
                let mine = me as u128 + 1;
                let mut clear = 31u128 << (6 * me);
                if last {
                    clear |= 31u128 << (6 * up);
                }
                let pos = row * w + col;
                let left = bit >> 1;
                let future = |mask| {
                    if end {
                        0
                    } else {
                        floor.costs[pos + 1][floor.rank[mask]]
                    }
                };
                slots.clear();
                slots.resize((nodes.len() * 3).next_power_of_two(), 0);
                next.clear();
                let mut layer = Vec::with_capacity(nodes.len());
                for &n in &nodes {
                    let g = n.groups;
                    let ul = (g >> (6 * me)) & 31;
                    let top = (g >> (6 * up)) & 31;
                    let mut children = [0u32; 2];
                    // 古い黒から順に境界を離れる。最後に置いた黒まで離れた木は閉じる。
                    let closed = (ul == mine) as i32 + (last && top == up as u128 + 1) as i32;
                    let wasted = cost * ((n.mask & (left | bit | (bit << 1))) == 0) as i32
                        + right * (top == 0) as i32;
                    let penalty = n.penalty + wasted + closed;
                    let mask = if last {
                        (n.mask & (bit - 1)) << 1
                    } else {
                        n.mask & !bit
                    };
                    if penalty + future(mask) <= limit {
                        children[0] = insert(
                            &mut slots,
                            &mut next,
                            Node {
                                groups: g & !clear,
                                mask,
                                count: n.count,
                                penalty,
                            },
                        );
                    }
                    if free && n.mask & (left | (bit << 1)) == 0 {
                        let mask = mask | if last { bit << 1 } else { bit };
                        let penalty = n.penalty - save;
                        if penalty + future(mask) <= limit {
                            let diag = if last { 0 } else { (g >> (6 * ur)) & 31 };
                            let mut fits = ul == 0 || ul != diag;
                            let mut name = mine;
                            let mut joined = g & !clear;
                            for root in [ul, diag] {
                                if root > (w + 1) as u128 {
                                    name = root;
                                }
                            }
                            joined = rename(rename(joined, ul, name), diag, name);
                            for &a in anchors {
                                let root = (joined >> (6 * (w + 1 + a as usize))) & 31;
                                if root == name {
                                    fits = false;
                                    break;
                                }
                                joined = rename(joined, name, root);
                                name = root;
                            }
                            if fits {
                                children[1] = insert(
                                    &mut slots,
                                    &mut next,
                                    Node {
                                        groups: joined | (name << (6 * me)),
                                        mask,
                                        count: n.count + 1,
                                        penalty,
                                    },
                                );
                            }
                        }
                    }
                    layer.push((children, n.count));
                }
                if next.is_empty() {
                    return None;
                }
                super::STEPS.store(work, std::sync::atomic::Ordering::Relaxed);
                super::STATES.fetch_max(next.len(), std::sync::atomic::Ordering::Relaxed);
                edges.push(layer);
                std::mem::swap(&mut nodes, &mut next);
            }
        }
        // ある色を通る道で黒が数字以上なら、そのマスを残して余分な黒だけ消せる。
        const DEAD: i32 = i32::MIN / 2;
        let mut pass = Pass {
            can_black: vec![false; cells],
            can_white: vec![false; cells],
            hint: Vec::new(),
        };
        let mut rest = vec![0; nodes.len() + 1];
        rest[0] = DEAD;
        let mut before = Vec::new();
        for (pos, layer) in edges.into_iter().enumerate().rev() {
            if !crate::work::spend((2 * layer.len()) as u64) {
                return None;
            }
            let mut yes = [false; 2];
            before.clear();
            before.push(DEAD);
            for ([a, b], count) in layer {
                let white = rest[a as usize];
                let black = rest[b as usize] + 1;
                yes[0] |= count + white >= self.need;
                yes[1] |= count + black >= self.need;
                before.push(white.max(black));
            }
            if let Some(at) = self.cell_at[pos / w][pos % w] {
                if yes == [false; 2] {
                    return None;
                }
                pass.can_white[at] = yes[0];
                pass.can_black[at] = yes[1];
            }
            std::mem::swap(&mut rest, &mut before);
        }
        Some(pass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_does_not_carry_between_components() {
        let pack = |a, b| {
            (0..21).fold(0u128, |groups, i| {
                let name = (i * 5 + 1) % 8;
                groups | (if name == a { b } else { name }) << (6 * i)
            })
        };
        let groups = pack(0, 0);
        for a in 1..=8 {
            for b in [1, 7, 16, 21] {
                assert_eq!(rename(groups, a, b), pack(a, b));
            }
        }
    }
}
