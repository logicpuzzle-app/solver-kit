use crate::{Clue, Puzzle};
use std::{collections::BTreeMap, rc::Rc};
pub(crate) const ALL: u8 = 31;
#[derive(Clone)]
pub(crate) struct Rule {
    pub cells: Vec<usize>,
    pub table: Rc<Table>,
    pub kind: usize,
    pub focus: Vec<usize>,
}
pub(crate) struct Table {
    masks: Vec<[[u64; 10]; 32]>,
    blocks: usize,
}
impl Table {
    pub(crate) fn new(tuples: Vec<Vec<u8>>, count: usize) -> Self {
        let mut masks = vec![[[0; 10]; 32]; count];
        for (index, t) in tuples.iter().enumerate() {
            for (pos, &v) in t.iter().enumerate() {
                for (m, bits) in masks[pos].iter_mut().enumerate().skip(1) {
                    if m & v as usize != 0 {
                        bits[index / 64] |= 1 << (index % 64);
                    }
                }
            }
        }
        Self {
            masks,
            blocks: tuples.len().div_ceil(64),
        }
    }
    pub fn support(&self, cells: &[usize], a: &[u8]) -> Option<[u8; 4]> {
        let mut support = [0; 4];
        let mut found = false;
        for block in 0..self.blocks {
            let viable = cells.iter().enumerate().fold(u64::MAX, |bits, (pos, &i)| {
                bits & self.masks[pos][a[i] as usize][block]
            });
            if viable == 0 {
                continue;
            }
            found = true;
            for (pos, &i) in cells.iter().enumerate() {
                let mut m = a[i] & !support[pos];
                while m != 0 {
                    let bit = 1u8 << m.trailing_zeros();
                    if viable & self.masks[pos][bit as usize][block] != 0 {
                        support[pos] |= bit;
                    }
                    m &= !bit;
                }
            }
        }
        found.then_some(support)
    }
}
fn sectors(state: u8, corner: usize) -> u8 {
    if state == 0 {
        return 3;
    }
    match (state as usize - 1 + 4 - corner) % 4 {
        0 => 0,
        1 => 2,
        2 => 3,
        _ => 1,
    }
}
fn valid(mask: u8) -> bool {
    if mask == 255 || mask == 0 {
        return true;
    }
    let start = mask.trailing_zeros();
    let rotated = mask.rotate_right(start);
    // Find each clockwise run of white octants, starting just after a black octant.
    let zero = (!rotated).trailing_zeros();
    let mut bits = rotated.rotate_right(zero + 1);
    let mut len = 0;
    for _ in 0..8 {
        if bits & 1 == 1 {
            len += 1
        } else {
            if len != 0 && len != 2 && len != 4 {
                return false;
            }
            len = 0;
        }
        bits >>= 1;
    }
    len == 0 || len == 2 || len == 4
}
pub(crate) fn rules(p: &Puzzle) -> Vec<Rule> {
    let mut rules = Vec::new();
    let mut cache = BTreeMap::new();
    for (i, &c) in p.clues().iter().enumerate() {
        if let Clue::Number(n) = c {
            let cells: Vec<_> = p
                .neighbors(i)
                .into_iter()
                .flatten()
                .filter(|&j| p.clues()[j] == Clue::None)
                .collect();
            let table = cache
                .entry((0, cells.len(), n as usize))
                .or_insert_with(|| {
                    let tuples = (0usize..5usize.pow(cells.len() as u32))
                        .filter_map(|mut code| {
                            let t: Vec<_> = (0..cells.len())
                                .map(|_| {
                                    let v = code % 5;
                                    code /= 5;
                                    1 << v
                                })
                                .collect();
                            (t.iter().filter(|&&v| v != 1).count() == n as usize).then_some(t)
                        })
                        .collect();
                    Rc::new(Table::new(tuples, cells.len()))
                })
                .clone();
            rules.push(Rule {
                cells,
                table,
                kind: if n == 0 { 0 } else { 1 },
                focus: vec![i],
            });
        }
    }
    for y in 0..=p.h() {
        for x in 0..=p.w() {
            let quadrants = [
                (x, y.wrapping_sub(1), 3),
                (x, y, 0),
                (x.wrapping_sub(1), y, 1),
                (x.wrapping_sub(1), y.wrapping_sub(1), 2),
            ];
            let parts: Vec<_> = quadrants
                .into_iter()
                .enumerate()
                .filter_map(|(q, (x, y, c))| {
                    (x < p.w() && y < p.h())
                        .then(|| y * p.w() + x)
                        .filter(|&i| p.clues()[i] == Clue::None)
                        .map(|i| (q, c, i))
                })
                .collect();
            if parts.is_empty() {
                continue;
            }
            let pattern = parts.iter().fold(0, |m, &(q, _, _)| m | 1 << q);
            let table = cache
                .entry((1, pattern, 0))
                .or_insert_with(|| {
                    let tuples = (0usize..5usize.pow(parts.len() as u32))
                        .filter_map(|mut code| {
                            let mut mask = 0;
                            let mut tuple = Vec::new();
                            for &(q, c, _) in &parts {
                                let v = (code % 5) as u8;
                                code /= 5;
                                mask |= sectors(v, c) << (2 * q);
                                tuple.push(1 << v);
                            }
                            valid(mask).then_some(tuple)
                        })
                        .collect();
                    Rc::new(Table::new(tuples, parts.len()))
                })
                .clone();
            let cells: Vec<_> = parts.iter().map(|&(_, _, i)| i).collect();
            let focus = quadrants
                .into_iter()
                .filter(|&(x, y, _)| x < p.w() && y < p.h())
                .map(|(x, y, _)| y * p.w() + x)
                .collect();
            rules.push(Rule {
                focus,
                cells,
                table,
                kind: if parts.len() < 4 { 2 } else { 3 },
            });
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertex_and_component_checks_agree() {
        // Exhaust all black-cell patterns and triangle assignments on 3x2.
        // The checker uses connected components; the rules use octants.
        for black in 0..64 {
            let p = Puzzle::new(
                3,
                2,
                (0..6)
                    .map(|i| {
                        if black & (1 << i) != 0 {
                            Clue::Unknown
                        } else {
                            Clue::None
                        }
                    })
                    .collect(),
            )
            .unwrap();
            let rs = rules(&p);
            let free: Vec<_> = (0..6).filter(|&i| p.clues()[i] == Clue::None).collect();
            for mut code in 1..5usize.pow(free.len() as u32) {
                let mut a = vec![0; 6];
                for &i in &free {
                    a[i] = (code % 5) as u8;
                    code /= 5;
                }
                let masks: Vec<_> = a.iter().map(|&v| 1 << v).collect();
                let local = rs
                    .iter()
                    .all(|r| r.table.support(&r.cells, &masks).is_some());
                assert_eq!(
                    local,
                    crate::check_solution(&p, &a).is_ok(),
                    "{black} {a:?}"
                );
            }
        }
    }
}
