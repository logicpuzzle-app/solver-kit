// 空きマスの集合ごとに ★ の下限と上限を持つ。途中の推論では盤を書き換えない。
use super::bands::Strip;
use super::board::stars;
use super::enclose::UnitAt;
use super::search::Pass;
use super::{
    App, Board, Cell, Context, Details, Emit, Mark, Reason, Scan, Technique, CROSS, OPEN, STAR,
};
use serde::Serialize;
use std::{collections::HashMap, rc::Rc};

const MAX_CELLS: usize = 12;
const MAX_RANGES: usize = 12_000;
const MAX_DIFFERENCES: usize = 1024;
const MAX_SPLITS: usize = 20_000;
const MAX_ROUNDS: usize = 12;

type Id = usize;

#[derive(Clone, Serialize)]
pub(super) struct Link {
    cells: Vec<Cell>,
    pub(super) lo: usize,
    hi: usize,
    #[serde(flatten)]
    source: Source,
    // 採用された手の capacity にだけ付ける。空配列なら隣接条件で足りる。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) units: Option<Vec<UnitAt>>,
}

impl Link {
    pub(super) fn capacity(&self) -> Option<(&[Cell], usize)> {
        matches!(self.source, Source::Capacity).then_some((&self.cells, self.hi))
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Source {
    Lines(Strip),
    Rooms { rooms: Vec<usize> },
    Capacity,
    Size,
    Difference { from: Id, subtract: Vec<Id> },
}

// 証明は更新前の番号を参照する。あとで同じ範囲が狭まっても循環しない。
struct Proof {
    range: Id,
    lo: usize,
    hi: usize,
    source: Source,
}

struct Range {
    cells: Rc<[Cell]>,
    lo: usize,
    hi: usize,
    lower: Option<Id>,
    upper: Option<Id>,
}

struct Split {
    total: Id,
    parts: Vec<Id>,
}

#[derive(Default)]
struct Table {
    ids: HashMap<Rc<[Cell]>, Id>,
    ranges: Vec<Range>,
    proofs: Vec<Proof>,
    splits: Vec<Split>,
    // 同じ部屋（または 2 部屋）を別の行・列で切った範囲。
    cuts: Vec<Vec<Id>>,
}

impl Table {
    fn range(&mut self, mut cells: Vec<Cell>) -> Id {
        cells.sort_unstable();
        if let Some(&id) = self.ids.get(&cells[..]) {
            return id;
        }
        let id = self.ranges.len();
        let cells: Rc<[Cell]> = cells.into();
        self.ids.insert(cells.clone(), id);
        self.ranges.push(Range {
            lo: 0,
            hi: cells.len(),
            cells,
            lower: None,
            upper: None,
        });
        id
    }

    fn record(&mut self, range: Id, lo: usize, hi: usize, source: Source) {
        let id = self.proofs.len();
        self.proofs.push(Proof {
            range,
            lo,
            hi,
            source,
        });
        let r = &mut self.ranges[range];
        if lo > r.lo {
            r.lo = lo;
            r.lower = Some(id);
        }
        if hi < r.hi || r.upper.is_none() {
            r.hi = hi;
            r.upper = Some(id);
        }
    }

    fn exact(&mut self, cells: Vec<Cell>, n: usize, source: Source) -> Id {
        let id = self.range(cells);
        self.record(id, n, n, source);
        id
    }

    fn split(&mut self, total: Id, parts: Vec<Id>) {
        if parts.len() >= 2 {
            self.splits.push(Split { total, parts });
        }
    }

    fn cut(&mut self, group: Id, total: Id, inside: Vec<Cell>, outside: Vec<Cell>) -> Id {
        if outside.is_empty() {
            return total;
        }
        let a = self.range(inside);
        let b = self.range(outside);
        self.split(total, vec![a, b]);
        self.cuts[group].extend([a, b]);
        a
    }

    // 束を部屋ごとに、部屋を束の中と外に分ける。境をまたぐ 2 部屋は
    // まとめても数える（別々の上限を足すより小さくなることがある）。
    fn build(&mut self, b: &Board, s: &[i8], left: &[usize]) {
        let n = b.areas.len();
        self.cuts.resize_with(n * n, Vec::new);
        let mut totals = vec![None; n * n];
        let need_room = &left[b.rows.len() + b.cols.len()..];
        let open = |cells: &[Cell]| {
            cells
                .iter()
                .copied()
                .filter(|&i| s[i] == OPEN)
                .collect::<Vec<_>>()
        };
        let rooms: Vec<_> = b.areas.iter().map(|a| open(a)).collect();
        for (i, room) in rooms.iter().enumerate() {
            totals[i * n + i] =
                Some(self.exact(room.clone(), need_room[i], Source::Rooms { rooms: vec![i] }));
        }
        // 2 部屋の候補が多い盤でも、先に全方向の束を登録しておく。
        let mut strips = Vec::new();
        for (dir, lines) in b.lines() {
            for strip in Strip::all(dir, lines.len()) {
                let focus = strip.focus(b);
                let need = b.k * strip.size - stars(s, &focus);
                if need > 0 {
                    let total = self.exact(open(&focus), need, Source::Lines(strip));
                    strips.push((strip, total, need));
                }
            }
        }
        for (strip, total, mut remaining) in strips {
            if self.full() {
                return;
            }
            let mut parts = vec![];
            let mut crossing = vec![];
            for (i, room) in rooms.iter().enumerate() {
                let (inside, outside): (Vec<_>, Vec<_>) = room
                    .iter()
                    .copied()
                    .partition(|&c| strip.contains(b.coords[c]));
                if inside.is_empty() {
                    continue;
                }
                let group = i * n + i;
                let unit = totals[group].unwrap();
                if outside.is_empty() {
                    remaining = remaining.saturating_sub(need_room[i]);
                } else {
                    crossing.push((i, parts.len(), inside.clone(), outside.clone()));
                }
                parts.push(self.cut(group, unit, inside, outside));
            }
            self.split(total, parts.clone());
            for (k, (i, a, ia, oa)) in crossing.iter().enumerate() {
                for (j, d, ib, ob) in &crossing[k + 1..] {
                    if self.full() {
                        return;
                    }
                    let group = i * n + j;
                    let count = need_room[*i] + need_room[*j];
                    // 小さな側を全探索できる組、または束の残数で上限を絞れる組。
                    if ia.len() + ib.len() > MAX_CELLS
                        && oa.len() + ob.len() > MAX_CELLS
                        && remaining >= count
                    {
                        continue;
                    }
                    let pair = *totals[group].get_or_insert_with(|| {
                        self.exact(
                            [rooms[*i].as_slice(), &rooms[*j]].concat(),
                            count,
                            Source::Rooms {
                                rooms: vec![*i, *j],
                            },
                        )
                    });
                    let both = self.cut(
                        group,
                        pair,
                        [ia.as_slice(), ib].concat(),
                        [oa.as_slice(), ob].concat(),
                    );
                    let mut paired = parts.clone();
                    paired[*a] = both;
                    paired.remove(*d);
                    self.split(total, paired);
                }
            }
        }
    }

    fn full(&self) -> bool {
        self.ranges.len() + MAX_DIFFERENCES + 2 * 32 >= MAX_RANGES
            || self.splits.len() + 32 >= MAX_SPLITS
    }

    fn tighten(&mut self, b: &Board) -> Scan {
        let splits = std::mem::take(&mut self.splits);
        let mut cuts = std::mem::take(&mut self.cuts);
        for group in &mut cuts {
            group.sort_unstable();
            group.dedup();
        }
        let limit = (self.ranges.len() + MAX_DIFFERENCES).min(MAX_RANGES - 3 * 32);
        for _ in 0..MAX_ROUNDS {
            let before = self.proofs.len();
            for split in &splits {
                let t = &self.ranges[split.total];
                let (tlo, thi, lower, upper) = (t.lo, t.hi, t.lower, t.upper);
                let lo: usize = split.parts.iter().map(|&i| self.ranges[i].lo).sum();
                let hi: usize = split.parts.iter().map(|&i| self.ranges[i].hi).sum();
                if lo > thi || hi < tlo {
                    return Err(b.contradiction(|| {
                        Context::new(
                            if lo > thi {
                                Reason::LowerBoundTooHigh { total: thi, lo }
                            } else {
                                Reason::UpperBoundTooLow { total: tlo, hi }
                            },
                            t.cells.to_vec(),
                        )
                    }));
                }
                for &i in &split.parts {
                    let r = &self.ranges[i];
                    let least = tlo.saturating_sub(hi - r.hi);
                    let most = thi - (lo - r.lo);
                    if least > r.lo {
                        let subtract = split
                            .parts
                            .iter()
                            .filter(|&&j| j != i)
                            .map(|&j| self.ranges[j].upper.unwrap())
                            .collect();
                        self.record(
                            i,
                            least,
                            r.cells.len(),
                            Source::Difference {
                                from: lower.unwrap(),
                                subtract,
                            },
                        );
                    }
                    if most < self.ranges[i].hi {
                        let subtract = split
                            .parts
                            .iter()
                            .filter(|&&j| j != i)
                            .filter_map(|&j| self.ranges[j].lower)
                            .collect();
                        self.record(
                            i,
                            0,
                            most,
                            Source::Difference {
                                from: upper.unwrap(),
                                subtract,
                            },
                        );
                    }
                }
            }
            if before == self.proofs.len() {
                self.differences(&cuts, limit);
                if before == self.proofs.len() {
                    break;
                }
            }
        }
        Ok(())
    }
}

// 個数別に、どれかの置き方で ★ になるマスと、必ず ★ になるマスを残す。
// ★ を減らしても隣接や上限の条件は保たれるため、下限個の結果だけで判定できる。
struct Ways {
    max: usize,
    any: [u16; MAX_CELLS + 1],
    all: [u16; MAX_CELLS + 1],
}

impl Ways {
    fn visit(
        &mut self,
        b: &Board,
        cells: &[Cell],
        left: &mut [usize],
        mut choices: u16,
        chosen: u16,
        conflicts: &[u16],
    ) {
        let n = chosen.count_ones() as usize;
        self.max = self.max.max(n);
        self.any[n] |= chosen;
        self.all[n] &= chosen;
        while choices != 0 {
            let k = choices.trailing_zeros() as usize;
            choices &= choices - 1;
            let units = b.through[cells[k]];
            if units.iter().any(|&u| left[u] == 0) {
                continue;
            }
            for u in units {
                left[u] -= 1;
            }
            self.visit(
                b,
                cells,
                left,
                choices & !conflicts[k],
                chosen | (1 << k),
                conflicts,
            );
            for u in units {
                left[u] += 1;
            }
        }
    }

    fn count(b: &Board, s: &[i8], cells: &[Cell], left: &mut [usize]) -> Self {
        let mut conflicts = [0; MAX_CELLS];
        let mut choices = 0;
        for (k, &i) in cells.iter().enumerate() {
            if b.near[i].iter().any(|&j| s[j] == STAR) {
                continue;
            }
            choices |= 1 << k;
            for (l, &j) in cells.iter().enumerate().skip(k + 1) {
                if b.touch(i, j) {
                    conflicts[k] |= 1 << l;
                }
            }
        }
        let mut ways = Self {
            max: 0,
            any: [0; MAX_CELLS + 1],
            all: [u16::MAX; MAX_CELLS + 1],
        };
        ways.visit(b, cells, left, choices, 0, &conflicts);
        ways
    }
}

impl Table {
    // A と B が一部だけ重なる場合も、A の下限から B の上限を
    // 引けば A − B の下限になる。行側で得た数を列側でも使う。
    fn differences(&mut self, cuts: &[Vec<Id>], limit: usize) {
        for group in cuts {
            for &i in group {
                if self.ranges[i].lo < 2 {
                    continue;
                }
                for &j in group {
                    if self.ranges.len() >= limit {
                        return;
                    }
                    let (a, b) = (&self.ranges[i], &self.ranges[j]);
                    if b.hi >= a.lo || a.cells.len() > b.cells.len() + MAX_CELLS {
                        continue;
                    }
                    let rest: Vec<_> = a
                        .cells
                        .iter()
                        .copied()
                        .filter(|c| b.cells.binary_search(c).is_err())
                        .collect();
                    if rest.len() > MAX_CELLS || rest.len() == a.cells.len() || rest.is_empty() {
                        continue;
                    }
                    let least = a.lo - b.hi;
                    let source = Source::Difference {
                        from: a.lower.unwrap(),
                        subtract: vec![b.upper.unwrap()],
                    };
                    let id = self.range(rest);
                    if least > self.ranges[id].lo {
                        self.record(id, least, self.ranges[id].cells.len(), source);
                    }
                }
            }
        }
    }

    // 異なる束から来た下限も、重ならなければ足せる。1 単位につき
    // 小さい範囲を優先し、組み合わせを調べる回数にも上限を置く。
    fn filled_units(&mut self, b: &Board, s: &[i8], emit: &mut Emit) {
        let mut inside = vec![vec![]; b.rows.len() + b.cols.len() + b.areas.len()];
        for (i, r) in self.ranges.iter().enumerate() {
            if r.lo == 0 || r.cells.is_empty() {
                continue;
            }
            for unit in b.through[r.cells[0]] {
                if r.cells.iter().all(|&c| b.through[c].contains(&unit)) {
                    inside[unit].push(i);
                }
            }
        }
        for ((_, unit), mut parts) in b.units().zip(inside) {
            let cells: Vec<_> = unit.iter().copied().filter(|&i| s[i] == OPEN).collect();
            let Some(&whole) = self.ids.get(&cells[..]) else {
                continue;
            };
            let Some(from) = self.ranges[whole].upper else {
                continue;
            };
            parts.retain(|&i| i != whole);
            parts.sort_by_key(|&i| self.ranges[i].cells.len());
            let mut subtract = vec![];
            if let Some(rest) = self.cover(
                &cells,
                self.ranges[whole].hi,
                &parts,
                &mut subtract,
                &mut 256,
            ) {
                let id = self.range(rest.clone());
                self.record(id, 0, 0, Source::Difference { from, subtract });
                if self.show(
                    self.proofs.len() - 1,
                    rest.into_iter().map(|c| (c, CROSS)).collect(),
                    emit,
                ) {
                    return;
                }
            }
        }
    }

    fn cover(
        &self,
        cells: &[Cell],
        need: usize,
        parts: &[Id],
        used: &mut Vec<Id>,
        budget: &mut usize,
    ) -> Option<Vec<Cell>> {
        if need == 0 {
            return (!used.is_empty() && !cells.is_empty()).then(|| cells.to_vec());
        }
        for (k, &id) in parts.iter().enumerate() {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let r = &self.ranges[id];
            if r.lo > need
                || r.cells.len() >= cells.len()
                || !r.cells.iter().all(|c| cells.binary_search(c).is_ok())
            {
                continue;
            }
            let rest: Vec<_> = cells
                .iter()
                .copied()
                .filter(|c| r.cells.binary_search(c).is_err())
                .collect();
            used.push(r.lower.unwrap());
            if let Some(found) = self.cover(&rest, need - r.lo, &parts[k + 1..], used, budget) {
                return Some(found);
            }
            used.pop();
        }
        None
    }

    fn chain(&self, id: Id, links: &mut Vec<Link>, seen: &mut HashMap<Id, Id>) -> Id {
        if let Some(&k) = seen.get(&id) {
            return k;
        }
        let proof = &self.proofs[id];
        let mut source = proof.source.clone();
        if let Source::Difference { from, subtract } = &mut source {
            for parent in subtract.iter_mut().chain([from]) {
                *parent = self.chain(*parent, links, seen);
            }
        }
        let k = links.len();
        seen.insert(id, k);
        links.push(Link {
            cells: self.ranges[proof.range].cells.to_vec(),
            lo: proof.lo,
            hi: proof.hi,
            source,
            units: None,
        });
        k
    }

    fn show(&self, id: Id, found: Vec<Mark>, emit: &mut Emit) -> bool {
        let mut chain = vec![];
        self.chain(id, &mut chain, &mut HashMap::new());
        let focus = chain.last().unwrap().cells.clone();
        emit(App {
            id: Technique::Bounds,
            found,
            details: Details {
                focus,
                chain: Some(chain),
                ..Details::default()
            },
        })
    }
}

impl Board {
    pub fn range_bounds(&self, s: &[i8], pass: &Pass, emit: &mut Emit) -> Scan {
        // 仮置きでは、候補が多いと各枝で表の作り直しが探索期限を圧迫する。
        if self.areas.len() > 32
            || self.rows.len() > 32
            || self.cols.len() > 32
            || pass.large_assumption()
        {
            return Ok(());
        }
        let mut left: Vec<_> = self
            .units()
            .map(|(_, u)| self.k.saturating_sub(stars(s, u)))
            .collect();
        let mut table = Table::default();
        table.build(self, s, &left);
        let mut ways = Vec::with_capacity(table.ranges.len());
        for i in 0..table.ranges.len() {
            let r = &table.ranges[i];
            let w = (r.cells.len() <= MAX_CELLS).then(|| Ways::count(self, s, &r.cells, &mut left));
            if r.upper.is_none() || w.as_ref().is_some_and(|w| w.max < r.hi) {
                table.record(
                    i,
                    0,
                    w.as_ref().map_or(r.cells.len(), |w| w.max),
                    if w.is_some() {
                        Source::Capacity
                    } else {
                        Source::Size
                    },
                );
            }
            ways.push(w);
        }
        table.tighten(self)?;
        for (i, r) in table.ranges.iter().enumerate() {
            if r.cells.is_empty() {
                continue;
            }
            if r.lo > r.hi {
                return Err(self.contradiction(|| {
                    Context::new(
                        Reason::IncompatibleBounds {
                            least: r.lo,
                            most: r.hi,
                        },
                        r.cells.to_vec(),
                    )
                }));
            }
            if r.hi == 0 || r.lo == r.cells.len() {
                let (id, v) = if r.hi == 0 {
                    (r.upper.unwrap(), CROSS)
                } else {
                    (r.lower.unwrap(), STAR)
                };
                if table.show(id, r.cells.iter().map(|&c| (c, v)).collect(), emit) {
                    return Ok(());
                }
            } else if let Some(id) = r.lower {
                let found: Vec<_> = self.near[r.cells[0]]
                    .iter()
                    .copied()
                    .filter(|&c| s[c] == OPEN && r.cells.iter().all(|&j| self.touch(c, j)))
                    .map(|c| (c, CROSS))
                    .collect();
                if !found.is_empty() && table.show(id, found, emit) {
                    return Ok(());
                }
            }
            if i >= ways.len() {
                ways.push(Some(Ways::count(self, s, &r.cells, &mut left)));
            }
        }
        for (r, w) in table.ranges.iter().zip(ways) {
            let (Some(id), Some(w)) = (r.lower, w) else {
                continue;
            };
            if r.lo > w.max {
                return Err(self.contradiction(|| {
                    Context::new(
                        Reason::IncompatibleBounds {
                            least: r.lo,
                            most: w.max,
                        },
                        r.cells.to_vec(),
                    )
                }));
            }
            let mut found = vec![];
            for (k, &c) in r.cells.iter().enumerate() {
                if w.any[r.lo] & (1 << k) == 0 {
                    found.push((c, CROSS));
                }
                if w.all[r.lo] & (1 << k) != 0 {
                    found.push((c, STAR));
                }
            }
            if !found.is_empty() && table.show(id, found, emit) {
                return Ok(());
            }
        }
        table.filled_units(self, s, emit);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placements_obey_unit_limits_and_keep_forced_marks() {
        let p = serde_json::from_str(r#"{"h":5,"w":5,"clusterSize":2}"#).unwrap();
        let b = Board::setup(&p);
        let mut left = vec![2; b.units().count()];
        let s = [OPEN; 25];
        // 横 3 マスに 2 個置くと、両端は ★、中央は ×。
        let ways = Ways::count(&b, &s, &[0, 1, 2], &mut left);
        assert_eq!(ways.max, 2);
        assert_eq!((ways.any[2], ways.all[2]), (0b101, 0b101));
        assert_eq!((ways.any[1], ways.all[1]), (0b111, 0));
        for unit in b.through[0] {
            left[unit] = 1;
            let second = if unit == 0 {
                2
            } else if unit == 5 {
                10
            } else {
                12
            };
            let ways = Ways::count(&b, &s, &[0, second], &mut left);
            assert_eq!(ways.max, 1);
            assert_eq!(left[unit], 1);
            left[unit] = 2;
        }
    }

    #[test]
    fn only_disjoint_lower_bounds_fill_a_unit() {
        let mut t = Table::default();
        for cells in [vec![0, 1], vec![1, 2], vec![2, 3]] {
            let id = t.range(cells);
            t.record(id, 1, 2, Source::Size);
        }
        let mut used = Vec::new();
        assert_eq!(
            t.cover(&[0, 1, 2, 3, 4], 2, &[0, 1], &mut used, &mut 256),
            None
        );
        assert_eq!(
            t.cover(&[0, 1, 2, 3, 4], 2, &[0, 1, 2], &mut used, &mut 256),
            Some(vec![4])
        );
        assert_eq!(used, [0, 2]);
    }
}
