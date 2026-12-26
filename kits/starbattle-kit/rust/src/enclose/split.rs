// 囲みの ★ を行・列・部屋ごとに分ける。
use crate::bands::Bounds;

use super::{
    App, Base, Board, Cell, Contradiction, Details, Emit, Enclosed, Group, Limits, Reason, Replay,
    Technique, Unit, Usage, CROSS, MAX_PAIRS, WAY_LIMIT,
};
use serde::Serialize;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Part {
    inside: Vec<Cell>,
    outside: Vec<Cell>,
    need: usize,
    bounds: Bounds,
}

#[derive(Clone, Serialize)]
pub(super) struct Share {
    at: usize,
    need: usize,
    count: usize,
}

impl Group {
    // 外側だけでは足りない数 lo を満たす置き方を、全列挙済みのものから順に残す。
    // 合計で絞った least ではなく lo を使う。上限は列挙時に Limits::fits で調べている。
    fn filter_ways(&mut self, b: &Board, axis: usize, parts: &[Part]) -> Result<(), Reason> {
        let Some(ways) = self.ways.get_mut() else {
            return Ok(());
        };
        let ways = Rc::make_mut(ways);
        for part in parts
            .iter()
            .filter(|p| !p.inside.is_empty() && p.bounds.lo > 0)
        {
            let u = b.through[part.inside[0]][axis];
            let mut end = 0;
            for start in (0..ways.len()).step_by(self.count) {
                let way = &ways[start..start + self.count];
                if way.iter().filter(|&&i| b.through[i][axis] == u).count() >= part.bounds.lo {
                    if start != end {
                        ways.copy_within(start..start + self.count, end);
                    }
                    end += self.count;
                }
            }
            if end == 0 {
                return Err(Reason::EnclosureSplitNoWay { count: self.count });
            }
            ways.truncate(end);
        }
        Ok(())
    }

    fn split_moves(
        &self,
        b: &Board,
        unit: Unit,
        lines: &[Vec<Cell>],
        parts: &[Part],
        groups: &[Group],
        emit: &mut Emit,
    ) -> bool {
        let active = || {
            parts
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.inside.is_empty())
        };
        let make = |found, other: Option<&Group>, filled: Option<usize>| {
            let mut focus = Vec::new();
            let mut split = Vec::new();
            for (at, part) in active() {
                focus.extend_from_slice(&lines[at]);
                split.push(Share {
                    at,
                    need: part.need,
                    count: if filled == Some(at) {
                        part.need
                    } else {
                        part.bounds.least
                    },
                });
            }
            let mut rooms = self.cells.clone();
            if let Some(other) = other {
                rooms.extend_from_slice(&other.cells);
            }
            App {
                id: Technique::Enclose,
                found,
                details: Details {
                    focus,
                    rooms,
                    unit: Some(unit),
                    need: Some(self.count + other.map_or(0, |g| g.count)),
                    enclosed: Some(Box::new(Enclosed {
                        split,
                        ..self.describe(b, other, Usage::Split)
                    })),
                    ..Details::default()
                },
            }
        };

        // 単位の順に、残りが全部入るなら外側、0 個なら内側を消す。
        let mut found = Vec::new();
        for (_, part) in active() {
            if part.bounds.least == part.need {
                found.extend(part.outside.iter().map(|&i| (i, CROSS)));
            }
            if part.bounds.least == 0 {
                found.extend(part.inside.iter().map(|&i| (i, CROSS)));
            }
        }
        if !found.is_empty() {
            return emit(make(found, None, None));
        }

        // 単位の残りを外側にすっぽり入る別の囲みで補えるなら、両方の外を消す。
        for (at, part) in active() {
            let left = part.need - part.bounds.least;
            if left == 0 || part.outside.len() <= left {
                continue;
            }
            for other in groups {
                if other.count != left
                    || other.cells.len() >= part.outside.len()
                    || !other.cells.iter().all(|i| part.outside.contains(i))
                {
                    continue;
                }
                let rest = part
                    .outside
                    .iter()
                    .filter(|i| !other.cells.contains(i))
                    .map(|&i| (i, CROSS))
                    .collect();
                if emit(make(rest, Some(other), Some(at))) {
                    return true;
                }
            }
        }
        false
    }
}

impl Limits<'_> {
    // 分割の下限を満たす置き方が MAX_PAIRS より多ければ、どの相手とも組にならない。
    // 次の分割で下限が増えたときは、ここまでの下限をすべて使って列挙し直す。
    // 上限 WAY_LIMIT は従来どおり、下限で絞る「前」の通り数に適用する。
    fn deferred_ways(
        &self,
        group: &mut Group,
        lower: &[(usize, usize, usize)],
    ) -> Result<(), Reason> {
        let mut ways = group
            .ways
            .take()
            .map(Rc::unwrap_or_clone)
            .unwrap_or_default();
        ways.clear();
        let mut n = 0;
        self.b.choices(
            &group.cells,
            group.count,
            |chosen, i| self.fits(chosen, i),
            |way| {
                n += 1;
                if n > WAY_LIMIT {
                    return true;
                }
                if lower.iter().all(|&(axis, u, lo)| {
                    way.iter().filter(|&&i| self.through[i][axis] == u).count() >= lo
                }) {
                    ways.extend_from_slice(way);
                }
                ways.len() > group.count * MAX_PAIRS
            },
        );
        group.deferred = ways.len() > group.count * MAX_PAIRS;
        if n > WAY_LIMIT {
            return Ok(());
        }
        if ways.is_empty() {
            return Err(Reason::EnclosureSplitNoWay { count: group.count });
        }
        group.ways.set(Rc::new(ways)).unwrap();
        Ok(())
    }

    pub(super) fn splits(
        &self,
        groups: &mut [Group],
        replay: Option<&Replay>,
        base: Option<&Base>,
        emit: &mut Emit,
    ) -> Result<bool, Contradiction> {
        let b = self.b;
        let (rows, rest) = self.units.split_at(b.rows.len());
        let (cols, areas) = rest.split_at(b.cols.len());
        let families = [
            (Unit::Row, &b.rows, rows, 0),
            (Unit::Col, &b.cols, cols, rows.len()),
            (Unit::Room, &b.areas, areas, rows.len() + cols.len()),
        ];
        let mut parts = vec![Part::default(); rows.len().max(cols.len()).max(areas.len())];
        let mut enclosed = vec![false; b.room.len()];
        let mut lower = Vec::new();
        let mut changed = Vec::new();
        if let Some(base) = base.filter(|_| self.one) {
            for (old, u) in base.units.iter().zip(self.units) {
                if !u.cells.is_empty() && u.cells.len() != old.cells.len() {
                    changed.push(u);
                }
            }
        }
        for index in 0..groups.len() {
            lower.clear();
            enclosed.fill(false);
            for &i in &groups[index].cells {
                enclosed[i] = true;
            }
            // 1 星なら上限は 1。外側が空になるときだけ下限が 0 から 1 に変わる。
            // 個数が既に決まっていた単位では、0 なら内側、1 なら外側を消し切っており、
            // 別の囲みを足す余地もない。
            if self.one
                && groups[index].unchanged
                && changed
                    .iter()
                    .all(|u| u.cells.iter().any(|&i| !enclosed[i]))
            {
                continue;
            }
            let previous = base
                .filter(|_| groups[index].unchanged)
                .and_then(|b| b.previous(&groups[index]));
            for (axis, (unit, lines, units, offset)) in families.into_iter().enumerate() {
                if replay.is_some_and(|r| r.step.usage == Usage::Split && r.unit != Some(unit)) {
                    continue;
                }
                // 添字を単位の番号にそろえ、内側にマスのない単位は数えない。
                let parts = &mut parts[..units.len()];
                let mut n = 0;
                for part in parts.iter_mut() {
                    part.inside.clear();
                }
                // 囲みのマスは昇順。単位ごとに全盤を調べなくても同じ順になる。
                for &i in &groups[index].cells {
                    let part = &mut parts[self.through[i][axis] - offset];
                    n += usize::from(part.inside.is_empty());
                    part.inside.push(i);
                }
                if n < 2 {
                    continue;
                }
                let (mut hi, mut lo) = (0, 0);
                for (part, u) in parts.iter_mut().zip(units) {
                    if part.inside.is_empty() {
                        continue;
                    }
                    part.need = u.count;
                    part.bounds.most = b.open_capacity(&part.inside, u.count);
                    let outside = u.cells.len() - part.inside.len();
                    // 外側も未定マスだけ。5 マス以上なら必ず隣り合わない 2 マスがある。
                    part.outside.clear();
                    part.bounds.lo = if outside == 0 {
                        u.count
                    } else if u.count <= 1 || (u.count == 2 && outside > 4) {
                        0
                    } else {
                        part.outside
                            .extend(u.cells.iter().copied().filter(|&i| !enclosed[i]));
                        u.count
                            .saturating_sub(b.open_capacity(&part.outside, u.count))
                    };
                    hi += part.bounds.most;
                    lo += part.bounds.lo;
                }
                let group = &mut groups[index];
                Bounds::tighten(
                    parts
                        .iter_mut()
                        .filter(|p| !p.inside.is_empty())
                        .map(|p| &mut p.bounds),
                    group.count,
                    hi,
                    lo,
                )
                .and_then(|_| {
                    let old = lower.len();
                    for part in parts
                        .iter()
                        .filter(|p| !p.inside.is_empty() && p.bounds.lo > 0)
                    {
                        lower.push((axis, self.through[part.inside[0]][axis], part.bounds.lo));
                    }
                    if !group.deferred {
                        return group.filter_ways(b, axis, parts);
                    }
                    // ここまでの分割の下限がすべて同じなら、仮置き前の列挙結果を使える。
                    if group.unchanged {
                        let prior = &previous.unwrap().lower;
                        group.unchanged = prior.get(old..lower.len()) == Some(&lower[old..])
                            && prior.get(lower.len()).is_none_or(|&(a, _, _)| a > axis);
                        if group.unchanged {
                            return Ok(());
                        }
                        self.deferred_ways(group, &lower)?;
                    } else if lower.len() != old {
                        self.deferred_ways(group, &lower)?;
                    }
                    Ok(())
                })
                .map_err(|reason| {
                    b.contradiction(|| {
                        let mut ctx = group.context(b, reason, &group.cells, None);
                        ctx.unit = Some(unit);
                        for (line, part) in lines.iter().zip(parts.iter()) {
                            if !part.inside.is_empty() {
                                ctx.rooms.extend_from_slice(line);
                            }
                        }
                        ctx
                    })
                })?;
                if replay.is_some_and(|r| r.step.joint)
                    || parts
                        .iter()
                        .any(|p| !p.inside.is_empty() && p.bounds.least != p.bounds.most)
                {
                    continue;
                }
                for (part, u) in parts.iter_mut().zip(units) {
                    if !part.inside.is_empty()
                        && part.outside.is_empty()
                        && u.cells.len() > part.inside.len()
                    {
                        part.outside
                            .extend(u.cells.iter().copied().filter(|&i| !enclosed[i]));
                    }
                }
                if groups[index].split_moves(b, unit, lines, parts, groups, emit) {
                    return Ok(true);
                }
            }
            if base.is_none() && replay.is_none() {
                groups[index].lower = std::mem::take(&mut lower);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enclose::Origin;
    use crate::OPEN;

    #[test]
    fn later_lower_bounds_can_bring_a_large_group_back_under_the_pair_limit() {
        let p = serde_json::from_str(r#"{"h":1,"w":26,"clusterSize":2}"#).unwrap();
        let b = Board::setup(&p);
        let units = b.open_units(&[OPEN; 26]);
        let limits = Limits::new(&b, &units);
        let mut group = Group::new((0..26).collect(), 2, Origin::Unit(0));
        let row = (0, 0, 2);
        let col = (1, 1, 1);
        limits.deferred_ways(&mut group, &[row]).unwrap();
        assert!(group.deferred);
        assert_eq!(group.ways.get().unwrap().len(), (MAX_PAIRS + 1) * 2);
        // 最初の列に必ず 1 星。1 は 0 の隣なので相手は 2..26 の 24 通り。
        limits.deferred_ways(&mut group, &[row, col]).unwrap();
        assert!(!group.deferred);
        let expected: Vec<_> = (2..26).flat_map(|i| [0, i]).collect();
        assert_eq!(group.ways.get().unwrap().as_slice(), expected);
        assert!(matches!(
            limits.deferred_ways(&mut group, &[col, (1, 2, 1)]),
            Err(Reason::EnclosureSplitNoWay { count: 2 })
        ));
    }

    #[test]
    fn enumeration_limit_precedes_the_split_lower_bounds() {
        let p = serde_json::from_str(r#"{"h":1,"w":202,"clusterSize":2}"#).unwrap();
        let b = Board::setup(&p);
        let units = b.open_units(&[OPEN; 202]);
        let limits = Limits::new(&b, &units);
        let mut group = Group::new((0..202).collect(), 2, Origin::Unit(0));
        // 全 20,100 通り。下限を満たす組がなくても、列挙上限で検査対象外。
        limits
            .deferred_ways(&mut group, &[(1, 1, 1), (1, 2, 1)])
            .unwrap();
        assert!(group.ways.get().is_none());
    }
}
