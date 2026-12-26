// first_move で結論が決まった後に限り、同じ全印を説明できる小さい前提を探す。
use super::why::{Checks, Part, Why};
use super::{
    small_enough, Board, Details, Enclosed, Enclosure, Group, Mark, Source, Technique, Unit, Usage,
    STAR,
};
use crate::Explanation;

#[derive(Clone, Copy)]
enum Scope<'a> {
    Derived(&'a Enclosure, &'a Source),
    Whole(&'a Group),
}

impl<'a> Scope<'a> {
    fn part(self) -> Part<'a> {
        match self {
            Self::Derived(e, _) => Part {
                cells: &e.cells,
                count: e.count,
            },
            Self::Whole(u) => Part {
                cells: &u.cells,
                count: u.count,
            },
        }
    }

    // 計算で求めた範囲の代わりに、それを含む単位で同じ印が出るか。
    fn units(self, b: &Board, units: &'a [Group]) -> Vec<&'a Group> {
        let e = match self {
            Self::Whole(u) => return vec![u],
            Self::Derived(e, _) => e,
        };
        b.through[e.cells[0]]
            .iter()
            .map(|&i| &units[i])
            .filter(|u| {
                u.count >= e.count
                    && small_enough(u.cells.len(), u.count)
                    && e.cells.iter().all(|i| u.cells.contains(i))
            })
            .collect()
    }

    // 差の focus は引かれる側の候補マスしかない。残す側の作り方から
    // 束と、差し引いた部屋を復元する。
    fn details(self, b: &Board, s: &[i8], other: Option<&Group>) -> Details {
        let (e, source, first) = match self {
            Self::Whole(u) => {
                let (e, source) = u.shown(b);
                (e, source, u.focus(b).0)
            }
            Self::Derived(e, source) => {
                let focus = if let Some(strip) = source.strip {
                    strip.focus(b)
                } else {
                    let i = e.cells[0];
                    match source.unit.unwrap() {
                        Unit::Row => b.rows[b.coords[i].0].clone(),
                        Unit::Col => b.cols[b.coords[i].1].clone(),
                        _ => b.areas[b.room[i]].clone(),
                    }
                };
                (e.clone(), source.clone(), focus)
            }
        };
        let (focus, rooms, unit, need) = if let Some(u) = other {
            (u.focus(b).0, first, u.origin.source(b).1.unit, u.count)
        } else {
            let rooms = match e.from {
                Technique::Count | Technique::Reserve => b.areas[b.room[e.cells[0]]].clone(),
                Technique::Remainder => b.remainder_rooms(s, &first, source.span.is_some()),
                _ => vec![],
            };
            (first, rooms, None, e.count)
        };
        Details {
            focus,
            rooms,
            unit,
            need: Some(need),
            enclosed: Some(Box::new(Enclosed {
                enclosures: vec![e],
                sources: vec![source],
                usage: Usage::Placements,
                joint: other.is_some(),
                focus_unit: other.and_then(Group::unit),
                split: vec![],
            })),
            ..Details::default()
        }
    }
}

impl Board {
    // 合併がちょうど 1 単位なら内訳を捨てる。重なる囲みの個数を足したり
    // 分割の下限を持ち込んだりせず、盤上の残数と上限だけで最初から試す。
    // 余りや数の幅でも、より小さい別の 1 単位で全印が決まればそれでよい。
    fn whole_proof(
        &self,
        units: &[Group],
        d: &Details,
        found: &[Mark],
    ) -> Option<(Details, Vec<Why>)> {
        let is_union = |u: &Group| {
            d.enclosed.as_deref().is_some_and(|e| {
                let [a, b] = e.enclosures.as_slice() else {
                    return false;
                };
                e.joint
                    && a.count + b.count == u.count
                    && a.cells.len() + b.cells.len() == u.cells.len()
                    && u.cells
                        .iter()
                        .all(|i| a.cells.contains(i) || b.cells.contains(i))
            })
        };
        // 外の × は隣接だけでなく、仮定した ★ と共通の単位の上限でも決まる。
        // 囲み片方を試す場合と同じく、印との位置関係は proof で確かめる。
        let mut candidates: Vec<_> = units
            .iter()
            .filter(|u| u.count > 0 && (small_enough(u.cells.len(), u.count) || is_union(u)))
            .collect();
        candidates.sort_by_key(|u| (u.cells.len(), !is_union(u)));
        for u in candidates {
            if let Some(why) = self.proof(units, &[Scope::Whole(u).part()], found, Checks::Upper) {
                return Some((
                    Details {
                        focus: u.focus(self).0,
                        unit: u.origin.source(self).1.unit,
                        need: Some(u.count),
                        ..Details::default()
                    },
                    why,
                ));
            }
        }
        None
    }

    fn enclosure_proof(
        &self,
        s: &[i8],
        units: &[Group],
        d: &mut Details,
        found: &[Mark],
    ) -> Option<Vec<Why>> {
        let e = d.enclosed.as_deref()?;
        let a = Scope::Derived(&e.enclosures[0], &e.sources[0]);
        let other = if let Some(second) = e.enclosures.get(1) {
            Some(Scope::Derived(second, &e.sources[1]))
        } else if e.usage != Usage::Split && d.unit.is_some() {
            Some(Scope::Whole(&units[e.focus_unit?]))
        } else {
            None
        };
        let Some(b) = other else {
            if e.usage != Usage::Placements && e.usage != Usage::Split {
                return None;
            }
            let why = self.proof(units, &[a.part()], found, Checks::Split)?;
            if e.usage == Usage::Split {
                if self.keeps_limits(d, &why) {
                    return None;
                }
                *d = a.details(self, s, None);
            }
            return Some(why);
        };

        // 差でも両方の元の個数を使う。d.need は差を取った後の数。
        // joint で元から使っていた側は、従来どおり下限込みの単独証明も残す。
        let mut sides = [a, b];
        sides.sort_by_key(|p| p.part().cells.len());
        for &p in &sides {
            if e.joint || matches!(p, Scope::Derived(..)) {
                if let Some(why) = self.proof(units, &[p.part()], found, Checks::Split) {
                    if e.usage == Usage::Full && self.keeps_limits(d, &why) {
                        continue;
                    }
                    *d = p.details(self, s, None);
                    return Some(why);
                }
            }
        }

        // 2 か所とも必要でも、単位全体なら数え合わせや囲みの作図を省ける。
        let left = a.units(self, units);
        let right = b.units(self, units);
        let mut pairs = vec![];
        for &x in &left {
            for &y in &right {
                if x.unit() != y.unit() {
                    pairs.push((Scope::Whole(x), y));
                }
            }
        }
        if matches!(b, Scope::Derived(..)) {
            pairs.extend(left.iter().map(|&u| (b, u)));
            pairs.extend(right.iter().map(|&u| (a, u)));
        }
        pairs.sort_by_key(|(p, u)| {
            (
                matches!(p, Scope::Derived(..)),
                p.part().cells.len() + u.cells.len(),
            )
        });
        for &(p, u) in &pairs {
            let checks = if matches!(p, Scope::Whole(_)) {
                Checks::Upper
            } else {
                Checks::First
            };
            if let Some(why) = self.proof(units, &[p.part(), Scope::Whole(u).part()], found, checks)
            {
                *d = p.details(self, s, Some(u));
                return Some(why);
            }
        }

        if e.usage != Usage::Placements {
            return None;
        }
        let (a, b) = (a.part(), b.part());
        if e.joint {
            self.proof(units, &[a, b], found, Checks::Split)
        } else {
            let rest: Vec<_> = b
                .cells
                .iter()
                .copied()
                .filter(|i| !a.cells.contains(i))
                .collect();
            self.proof(
                units,
                &[Part {
                    cells: &rest,
                    count: d.need?,
                }],
                found,
                Checks::Split,
            )
        }
    }

    pub fn explain_placements(&self, s: &[i8], id: Technique, found: &[Mark], d: &mut Details) {
        let units = self.open_units(s);
        let proof = if let Some((details, why)) = self.whole_proof(&units, d, found) {
            *d = details;
            Some(why)
        } else {
            match id {
                Technique::Enclose => self.enclosure_proof(s, &units, d, found),
                Technique::Remainder => {
                    let cells = &d.blocks.as_ref().unwrap()[0];
                    self.proof(
                        &units,
                        &[Part {
                            cells,
                            count: d.need.unwrap(),
                        }],
                        found,
                        Checks::Rooms,
                    )
                }
                Technique::Bounds => {
                    let chain = d.chain.as_mut().unwrap();
                    for link in chain.iter_mut() {
                        if let Some((cells, n)) = link.capacity() {
                            link.units = self.capacity_units(s, &units, cells, n);
                        }
                    }
                    let count = chain.last().unwrap().lo;
                    if count == 0 || count == d.focus.len() {
                        return;
                    }
                    let cells: Vec<_> = d
                        .focus
                        .iter()
                        .copied()
                        .filter(|&i| !self.near[i].iter().any(|&j| s[j] == STAR))
                        .collect();
                    self.proof(
                        &units,
                        &[Part {
                            cells: &cells,
                            count,
                        }],
                        found,
                        Checks::Upper,
                    )
                }
                _ => None,
            }
        };
        self.narrow_sources(s, d, proof.as_deref().unwrap_or_default());
        if let Some(why) = proof.filter(|v| !v.is_empty()) {
            d.explanation = Some(Box::new(Explanation::Placements { why }));
        }
    }
}
