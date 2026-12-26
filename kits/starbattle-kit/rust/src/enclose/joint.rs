// 2 か所を合わせるときだけ、何度も使う置き方を 64 マスごとのビット列にする。
// ★ の位置とその隣、相手側の ★ を置けないマスを分けて持つ。
use super::{
    small_enough, Base, Candidate, Cell, Contradiction, Emit, Group, Limits, Mark, Mode, Reason,
    Replay, CROSS, MAX_PAIRS, OPEN, STAR,
};
use std::rc::Rc;

fn bit(i: Cell) -> u64 {
    1 << (i % 64)
}

#[derive(Default, Clone, Copy)]
pub(super) struct Masks {
    stars: u64,
    near: u64,
    excluded: u64,
}

impl Group {
    fn alternatives(&self, limits: &Limits) -> impl Iterator<Item = (&[Cell], &[Masks])> + Clone {
        let b = limits.b;
        let width = b.room.len().div_ceil(64);
        let ways = self.ways.get().unwrap().chunks_exact(self.count);
        let masks = self.masks.get_or_init(|| {
            let mut table = vec![Masks::default(); width * ways.len()];
            for (way, row) in ways.clone().zip(table.chunks_exact_mut(width)) {
                for &i in &self.cells {
                    row[i / 64].excluded |= bit(i);
                }
                for &i in way {
                    row[i / 64].stars |= bit(i);
                    for &j in &b.near[i] {
                        row[j / 64].near |= bit(j);
                    }
                    // 2 星以下で上限を超えるなら、片方だけで必ず上限に達している。
                    // 3 星以上では 2+2 のような組もあるので、合わせるときに数える。
                    if b.k <= 2 {
                        for (k, &u) in limits.through[i].iter().enumerate() {
                            let unit = &limits.units[u];
                            if unit.count == 1
                                || way.iter().any(|&j| i != j && limits.through[j][k] == u)
                            {
                                for &j in &unit.cells {
                                    row[j / 64].excluded |= bit(j);
                                }
                            }
                        }
                    }
                }
                for m in row {
                    m.excluded = (m.excluded | m.near) & !m.stars;
                }
            }
            Rc::new(table)
        });
        ways.zip(masks.chunks_exact(width))
    }
}

impl Limits<'_> {
    pub(super) fn joints(
        &self,
        s: &[i8],
        enclosures: &[Group],
        replay: Option<&Replay>,
        base: Option<&Base>,
        emit: &mut Emit,
    ) -> Result<bool, Contradiction> {
        let matches = |u: &Group| replay.is_none_or(|r| r.matches(u));
        // 組み合わせでは囲みが先。通常の単位どうしの組も調べる。
        let mut all: Vec<_> = enclosures
            .iter()
            .chain(self.units)
            .filter(|e| e.count > 0 && small_enough(e.cells.len(), e.count))
            .filter(|e| replay.is_none_or(|r| e.cells == r.wanted[0] || matches(e)))
            .map(|e| {
                let same =
                    base.filter(|b| e.unchanged || (e.unit().is_some() && b.unchanged(self, e)));
                let previous = same.and_then(|b| b.previous(e));
                let ways = e.ways.get_or_init(|| {
                    if let Some(old) = previous {
                        // 以前のマスクが余分に除外するのは、既に未定でなくなったマスだけ。
                        if let Some(masks) = old.masks.get() {
                            let _ = e.masks.set(Rc::clone(masks));
                        }
                        return Rc::clone(old.ways.get().unwrap());
                    }
                    Rc::new(self.choices(&e.cells, e.count, MAX_PAIRS))
                });
                (e, ways.len() / e.count, previous.is_some())
            })
            .collect();
        // 置き方が 0 通りなら、相手の通り数にかかわらず積は 0（矛盾を調べる）。
        if all.iter().all(|&(_, n, _)| n > 0) {
            all.retain(|&(_, n, _)| n <= MAX_PAIRS);
        }
        let mut pairs = Vec::new();
        for (i, &(e, left, same_left)) in all.iter().enumerate() {
            if replay.is_some_and(|r| e.cells != r.wanted[0]) {
                continue;
            }
            for &(u, right, same_right) in &all[i + 1..] {
                // 両方とも分割後の置き方まで同じなら、組の可否も共通の ★・隣も同じ。
                // 囲みの外側の未定マスは仮置き前より減るだけ。
                if same_left && same_right {
                    continue;
                }
                let cost = left * right;
                if cost <= MAX_PAIRS && matches(u) {
                    pairs.push(Candidate {
                        e,
                        u: Some(u),
                        count: u.count,
                        cost,
                        mode: Mode::Joint,
                    });
                }
            }
        }
        self.try_candidates(s, pairs, emit)
    }

    fn combined_fits(&self, left: &[Cell], right: &[Cell]) -> bool {
        let mut both = [0; 8]; // small_enough で片側は 4 星まで
        let mut n = left.len();
        both[..n].copy_from_slice(left);
        for &i in right {
            if left.contains(&i) {
                continue;
            }
            if !self.fits(&both[..n], i) {
                return false;
            }
            both[n] = i;
            n += 1;
        }
        true
    }
}

#[derive(Clone, Copy)]
struct Common {
    possible: u64,
    certain: u64,
    shadow: u64,
}

pub(super) struct Joint {
    common: Vec<Common>,
    shadow: Vec<Cell>,
}

impl Joint {
    pub fn new(n: usize) -> Self {
        Self {
            common: Vec::with_capacity(n.div_ceil(64)),
            shadow: Vec::new(),
        }
    }

    // ともに 1 星なら、全マスに相手がいることを片側ずつ確かめる。
    // 各側に 2 通り以上あり、見つけた組に共通の隣もなければ印は決まらない。
    fn no_single_marks(&mut self, limits: &Limits, e: &Group, u: &Group) -> bool {
        let b = limits.b;
        if b.k > 2
            || [e, u].iter().any(|g| {
                g.count != 1 || g.cells.len() < 2 || g.ways.get().unwrap().len() != g.cells.len()
            })
        {
            return false;
        }
        let width = b.room.len().div_ceil(64);
        self.shadow.clear();
        let mut first = true;
        for (a, z) in [(e, u), (u, e)] {
            let rows = a.masks.get().unwrap().chunks_exact(width);
            let other = z.masks.get().unwrap();
            let mut at = 0;
            for (&i, row) in a.cells.iter().zip(rows) {
                let start = at;
                let j = loop {
                    let j = z.cells[at];
                    let excluded = other[at * width + i / 64].excluded;
                    at += 1;
                    if at == z.cells.len() {
                        at = 0;
                    }
                    if row[j / 64].excluded & bit(j) == 0 && excluded & bit(i) == 0 {
                        break j;
                    }
                    if at == start {
                        return false;
                    }
                };
                if first {
                    first = false;
                    self.shadow.extend_from_slice(&b.near[i]);
                    self.shadow.extend_from_slice(&b.near[j]);
                } else if !self.shadow.is_empty() {
                    self.shadow.retain(|&c| b.touch(i, c) || b.touch(j, c));
                }
            }
        }
        self.shadow.is_empty()
    }

    // 両方の置き方で重なる ★ は OR で 1 個にまとめ、
    // 成立する組すべてで ★ が入るマス、入らないマス、必ず隣になるマスを求める。
    pub fn marks(
        &mut self,
        limits: &Limits,
        s: &[i8],
        e: &Group,
        u: &Group,
    ) -> Result<Vec<Mark>, Contradiction> {
        let b = limits.b;
        let no_pair = || {
            b.contradiction(|| {
                let mut cells = e.cells.clone();
                cells.extend(u.cells.iter().copied().filter(|i| !e.cells.contains(i)));
                e.context(b, Reason::EnclosureJointNoWay, &cells, Some(u))
            })
        };
        if e.ways.get().unwrap().is_empty() || u.ways.get().unwrap().is_empty() {
            return Err(no_pair());
        }
        let left = e.alternatives(limits);
        let right = u.alternatives(limits);
        if self.no_single_marks(limits, e, u) {
            return Ok(Vec::new());
        }
        let mut first = None;
        self.common.clear();
        self.common.resize(
            s.len().div_ceil(64),
            Common {
                possible: 0,
                certain: !0,
                shadow: !0,
            },
        );
        for (w, x) in left {
            for (v, y) in right.clone() {
                if x.iter()
                    .zip(y)
                    .any(|(a, b)| a.stars & b.excluded != 0 || b.stars & a.excluded != 0)
                {
                    continue;
                }
                if b.k > 2 && !limits.combined_fits(w, v) {
                    continue;
                }
                first.get_or_insert((w, v));
                for (common, (a, b)) in self.common.iter_mut().zip(x.iter().zip(y)) {
                    let stars = a.stars | b.stars;
                    common.possible |= stars;
                    common.certain &= stars;
                    common.shadow &= a.near | b.near;
                }
            }
        }
        let (w, v) = first.ok_or_else(no_pair)?;
        let mut found = Vec::new();
        // 左の囲みから順に見る。共通のマスは最初の 1 回だけ。
        for &i in e.cells.iter().chain(&u.cells) {
            let word = &self.common[i / 64];
            let value = if word.possible & bit(i) == 0 {
                CROSS
            } else if word.certain & bit(i) != 0 {
                STAR
            } else {
                continue;
            };
            if !found.iter().any(|&(j, _)| j == i) {
                found.push((i, value));
            }
        }
        if self.common.iter().any(|word| word.shadow != 0) {
            for &c in w.iter().chain(v) {
                for &i in &b.near[c] {
                    if s[i] == OPEN
                        && self.common[i / 64].shadow & bit(i) != 0
                        && !found.iter().any(|&(j, _)| j == i)
                    {
                        found.push((i, CROSS));
                    }
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{enclose::Origin, Board};

    fn combine(
        k: usize,
        placed: Option<Cell>,
        left: &[Cell],
        right: &[Cell],
        count: usize,
    ) -> Result<Vec<Mark>, Contradiction> {
        // 1 行が 1 部屋。63 と 64 は同じ行で隣り合うが、別の 64 ビットに入る。
        let mut borders = [0; 144];
        borders[72..].fill(1);
        let p = serde_json::from_value(serde_json::json!({
            "h": 9, "w": 9, "borders": borders.as_slice(), "clusterSize": k
        }))
        .unwrap();
        let b = Board::setup(&p);
        let mut s = [OPEN; 81];
        if let Some(i) = placed {
            s[i] = STAR;
        }
        let units = b.open_units(&s);
        let limits = Limits::new(&b, &units);
        let group = |cells: &[Cell]| {
            let g = Group::new(cells.to_vec(), count, Origin::OneOf(7));
            g.ways
                .set(std::rc::Rc::new(limits.choices(
                    cells,
                    count,
                    super::super::MAX_PAIRS,
                )))
                .unwrap();
            g
        };
        Joint::new(s.len()).marks(&limits, &s, &group(left), &group(right))
    }

    #[test]
    fn shared_star_and_neighbor_order_across_words() {
        let run = |k, placed| combine(k, placed, &[63, 64], &[64, 65], 1).unwrap();
        // 残りが 1 星なら共通の 64 にしか置けない。
        let one = run(1, None);
        assert_eq!(
            one,
            [
                (63, CROSS),
                (64, STAR),
                (65, CROSS),
                (54, CROSS),
                (55, CROSS),
                (56, CROSS),
                (72, CROSS),
                (73, CROSS),
                (74, CROSS),
            ]
        );
        assert_eq!(run(2, Some(70)), one);
        // 残り 2 星なら [63, 65] と [64] の両方が成立。最初の組の隣接順を保つ。
        assert_eq!(
            run(2, None),
            [
                (54, CROSS),
                (55, CROSS),
                (72, CROSS),
                (73, CROSS),
                (56, CROSS),
                (74, CROSS),
            ]
        );
    }

    #[test]
    fn three_star_limit_counts_the_overlap_once() {
        assert!(combine(3, None, &[63, 65], &[67, 69], 2).is_err());
        let found = combine(3, None, &[63, 65], &[65, 67], 2).unwrap();
        assert_eq!(found[..3], [(63, STAR), (65, STAR), (67, STAR)]);
    }
}
