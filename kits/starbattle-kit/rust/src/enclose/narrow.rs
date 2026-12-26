// 結論の証明に残った囲みのうち、同じ範囲・同じ個数をもっと狭い束から作れるものを探す。
use super::why::{Part, Why};
use super::{
    Bands, Board, Cell, Details, Group, Origin, Source, Strip, Technique, Unit, Usage, CROSS, OPEN,
    STAR,
};
use crate::Whole;

// 同じ単位は、もう一方の囲みや印の理由にも登場していても 1 回だけ数える。
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
struct Cost {
    together: (usize, usize),
    alone: (usize, usize),
}

impl Cost {
    fn fits(self, old: Self) -> bool {
        self.together.0 <= old.together.0
            && self.together.1 <= old.together.1
            && self.alone.0 <= old.alone.0
            && self.alone.1 <= old.alone.1
    }
}

impl Board {
    // 差が 0 のときや分割先が埋まるときは、既にその単位の上限で外を
    // 消している。同じ上限を印ごとの理由に移すだけでは前提は減らない。
    pub(super) fn keeps_limits(&self, d: &Details, why: &[Why]) -> bool {
        let Some(kind @ (Unit::Row | Unit::Col | Unit::Room)) = d.unit else {
            return false;
        };
        let stated = self.stated_units(why);
        self.units()
            .enumerate()
            .filter(|(_, (k, cells))| *k == kind && d.focus.contains(&cells[0]))
            .all(|(u, _)| stated.contains(&u))
    }

    fn source_units(&self, s: &[i8], src: &Source, cell: Cell) -> Vec<usize> {
        if let Some(kind) = src.unit {
            let axis = match kind {
                Unit::Row => 0,
                Unit::Col => 1,
                _ => 2,
            };
            return vec![self.through[cell][axis]];
        }
        let strip = src.strip.unwrap();
        let start = strip.at
            + if strip.dir == Unit::Col {
                self.rows.len()
            } else {
                0
            };
        let mut ids: Vec<_> = (start..start + strip.size).collect();
        if src.whole.is_some() || src.span.is_some() || src.outside.is_some() {
            let focus = strip.focus(self);
            let groups = self.strip_rooms(s, &focus, src.whole.is_none());
            ids.extend(groups.map(|a| self.through[a[0]][2]));
        }
        ids
    }

    fn source_cost(&self, s: &[i8], src: &Source, cell: Cell, fixed: &[usize]) -> Cost {
        let measure = |ids: &[usize]| {
            let area = self
                .through
                .iter()
                .filter(|us| us.iter().any(|u| ids.contains(u)))
                .count();
            (ids.len(), area)
        };
        let mut ids = self.source_units(s, src, cell);
        let alone = measure(&ids);
        ids.extend_from_slice(fixed);
        ids.sort_unstable();
        ids.dedup();
        Cost {
            together: measure(&ids),
            alone,
        }
    }

    // 行で先に見つけた数え合わせが、短い列の束でも成り立つことがある。
    fn shorter_count(
        &self,
        s: &[i8],
        target: Part,
        src: &Source,
        fixed: &[usize],
    ) -> Option<Group> {
        let original = src.strip?;
        let room = self.room[target.cells[0]];
        let limit = self.source_cost(s, src, target.cells[0], fixed);
        let mut bands = Bands::default();
        let mut best = None;
        for (dir, lines) in self.lines() {
            let ranges = bands.get(self, s, dir, lines);
            for strip in Strip::all(dir, lines.len()).take_while(|r| r.size < original.size) {
                ranges.split(strip);
                let Some((_, part, n)) = ranges
                    .fixed_rooms(self, s, strip)
                    .ok()?
                    .find(|x| x.0 == room)
                else {
                    continue;
                };
                let outside = !part.inside().contains(&target.cells[0]);
                let (side, count) = if outside {
                    (part.outside().collect(), self.k - n)
                } else {
                    (part.inside().to_vec(), n)
                };
                // すでに数がそろった囲みは、表示している ★ も含めて比較する。
                let placed = side
                    .iter()
                    .filter(|&&i| s[i] == STAR && !target.cells.contains(&i))
                    .count();
                if count != target.count + placed
                    || side.len() != target.cells.len() + placed
                    || !target.cells.iter().all(|i| side.contains(i))
                {
                    continue;
                }
                let new = Source {
                    strip: Some(strip),
                    outside: Some(outside),
                    ..Source::default()
                };
                let score = self.source_cost(s, &new, target.cells[0], fixed);
                if score.fits(limit) && best.as_ref().is_none_or(|&(prev, _, _)| score < prev) {
                    best = Some((score, strip, outside));
                }
            }
        }
        let (_, strip, outside) = best?;
        Some(Group::new(
            target.cells.to_vec(),
            target.count,
            Origin::Bound {
                strip,
                room,
                outside,
                filled: None,
            },
        ))
    }

    // 余りが同じなら、逆側の短い束から数えられることがある。
    // 個数・候補マスは変えず、数える単位も図の面積も増やさない。
    fn narrower_remainder(
        &self,
        s: &[i8],
        target: Part,
        src: &Source,
        fixed: &[usize],
    ) -> Option<Group> {
        let original = self.source_cost(s, src, target.cells[0], fixed);
        if original.alone.0 <= 1 {
            return None;
        }
        let mut best = original;
        let mut result = None;
        let mut bands = Bands::default();
        let available: Vec<_> = self
            .near
            .iter()
            .enumerate()
            .map(|(i, near)| s[i] == OPEN && !near.iter().any(|&j| s[j] == STAR))
            .collect();
        let mut consider = |cells: Vec<Cell>, n: isize, origin: Origin| {
            if n == target.count as isize
                && cells.len() == target.cells.len()
                && cells.iter().all(|i| target.cells.contains(i))
            {
                let group = Group::new(cells, target.count, origin);
                let src = group.origin.source(self).1;
                let score = self.source_cost(s, &src, target.cells[0], fixed);
                if score < best && score.fits(original) {
                    best = score;
                    result = Some(group);
                }
            }
            Ok(())
        };
        for (dir, lines) in self.lines() {
            let ranges = bands.get(self, s, dir, lines);
            for strip in Strip::all(dir, lines.len()).take_while(|r| r.size <= original.alone.0) {
                ranges.split(strip);
                self.remainder_enclosures(s, &available, strip, &ranges.rooms, &mut consider)
                    .unwrap();
            }
        }
        result
    }

    fn strip_rooms<'a>(
        &'a self,
        s: &'a [i8],
        focus: &'a [Cell],
        reverse: bool,
    ) -> impl Iterator<Item = &'a Vec<Cell>> {
        self.areas.iter().filter(move |area| {
            let mut available = area.iter().filter(|&&i| s[i] != CROSS);
            if reverse {
                available.any(|i| focus.contains(i))
            } else {
                available.clone().next().is_some() && available.all(|i| focus.contains(i))
            }
        })
    }

    pub(super) fn remainder_rooms(&self, s: &[i8], focus: &[Cell], reverse: bool) -> Vec<Cell> {
        self.strip_rooms(s, focus, reverse)
            .flatten()
            .copied()
            .collect()
    }

    pub(super) fn narrow_sources(&self, s: &[i8], d: &mut Details, why: &[Why]) {
        let stated = self.stated_units(why);
        if let Some(Whole::Count(whole)) = d.whole {
            let dir = d.dir.unwrap();
            let (y, x) = self.coords[d.focus[0]];
            let src = Source {
                strip: Some(Strip {
                    dir,
                    at: if dir == Unit::Row { y } else { x },
                    size: d.size.unwrap(),
                }),
                whole: Some(whole),
                ..Source::default()
            };
            let part = Part {
                cells: &d.blocks.as_ref().unwrap()[0],
                count: d.need.unwrap(),
            };
            if let Some(g) = self.narrower_remainder(s, part, &src, &stated) {
                let src = g.origin.source(self).1;
                let strip = src.strip.unwrap();
                d.focus = strip.focus(self);
                d.rooms = g.rooms(self);
                d.dir = Some(strip.dir);
                d.size = Some(strip.size);
                d.whole = src.whole.map(Whole::Count);
                d.span = src.span;
            }
        }
        let Some(e) = d.enclosed.as_mut() else { return };
        for i in 0..e.enclosures.len() {
            let mut fixed = stated.clone();
            if e.enclosures.len() == 2 {
                fixed.extend(self.source_units(s, &e.sources[1 - i], e.enclosures[1 - i].cells[0]));
            } else if d.unit.is_some() {
                fixed.extend(e.focus_unit);
            }
            let p = &mut e.enclosures[i];
            let src = &mut e.sources[i];
            let part = Part {
                cells: &p.cells,
                count: p.count,
            };
            let alternative = match p.from {
                Technique::Remainder => self.narrower_remainder(s, part, src, &fixed),
                Technique::Count => self.shorter_count(s, part, src, &fixed),
                _ => None,
            };
            let Some(g) = alternative else { continue };
            (p.from, *src) = g.origin.source(self);
            // split の図は分割先の単位を、差の右辺は候補マスだけを示す。
            if d.unit.is_none() {
                d.focus = g.focus(self).0;
                d.rooms = g.rooms(self);
            } else if e.usage != Usage::Split {
                if i == 0 {
                    d.rooms = g.focus(self).0;
                } else if e.joint {
                    d.focus = g.focus(self).0;
                }
            }
        }
        // 束を選び直した後の、表示する手にだけ内訳を付ける。
        for src in &mut e.sources {
            let Some(strip) = src.strip else { continue };
            if src.whole.is_some() || src.span.is_some() {
                src.room_ids = self
                    .strip_rooms(s, &strip.focus(self), src.span.is_some())
                    .map(|area| self.room[area[0]])
                    .collect();
            } else if src.outside.is_some() {
                src.tally = self.strip_tally(s, strip);
            }
        }
    }
}
