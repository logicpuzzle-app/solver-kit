// 返す印を逆にしたら、どの行・列・部屋で行き詰まるか。探索中の ways は
// 既に上限・下限で絞られているので、採用した範囲だけ隣接条件から並べ直す。
use super::{Board, Cell, Group, Mark, Unit, CROSS, STAR};
use serde::Serialize;

#[derive(Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UnitAt {
    kind: Unit,
    at: usize,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
struct Minimum {
    // どちらの範囲に少なくとも何個要るか。counts は units と同順。
    part: usize,
    counts: Vec<usize>,
}

#[derive(Clone, Serialize)]
pub(crate) struct Why {
    cells: Vec<Cell>,
    #[serde(flatten)]
    cause: Cause,
    // 逆の印を仮定し、隣接と囲みの個数だけを守ると、必ず ★ が来る別のマス。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    forced: Vec<Cell>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Cause {
    units: Vec<UnitAt>,
    // 範囲外の ×。隣の候補が全部 × だと、外の ★ を数えなくても行き詰まる。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    neighbor: bool,
    // 外に仮定した ★ 自身も上限に数える場合。隣のうち消す必要があるマスだけを示す。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    assume_star: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    blocked: Vec<Cell>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    touch: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    by_count: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    too_many: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    minimum: Option<Minimum>,
    #[serde(skip_serializing_if = "Option::is_none")]
    given: Option<Unit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    given_at: Vec<usize>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    more: bool,
}

impl Cause {
    fn uses(&self, at: &UnitAt) -> bool {
        self.units.contains(at)
            || self.given == Some(at.kind)
                && (self.given_at.is_empty() || self.given_at.contains(&at.at))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Part<'a> {
    pub cells: &'a [Cell],
    pub count: usize,
}

// 余りは部屋の上限、数の幅は全単位の上限。囲みでは外に置ける数も使う。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Checks {
    Rooms,
    Upper,
    // 片方を単位に置き換えたとき、下限は残した囲みだけに使う。
    First,
    Split,
}

// 隣接を無視しても個数だけで印が決まるか。重なりに置ける数の幅を調べる。
fn by_count(parts: &[Part], (i, v): Mark) -> bool {
    let remaining = |p: &Part| {
        let here = p.cells.contains(&i);
        let cells = p.cells.len() - usize::from(here);
        let need = p.count - usize::from(here && v == CROSS);
        (cells, need)
    };
    let (a, n) = remaining(&parts[0]);
    let Some(other) = parts.get(1) else {
        return n > a;
    };
    let (b, m) = remaining(other);
    let shared = other
        .cells
        .iter()
        .filter(|&&j| j != i && parts[0].cells.contains(&j))
        .count();
    let least = n
        .saturating_sub(a - shared)
        .max(m.saturating_sub(b - shared));
    least > n.min(m).min(shared)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    Upper,
    Lower(usize, usize),
    Mixed,
}

struct Limit {
    unit: usize,
    upper: usize,
    lower: [usize; 2],
}

impl Limit {
    fn failed(
        &self,
        b: &Board,
        way: &[Cell],
        parts: &[Part],
        outside: Option<Cell>,
    ) -> Option<Bound> {
        let inside = |i: &&Cell| b.through[**i].contains(&self.unit);
        // 外の ★ は所属する単位には入るが、どちらの囲みの下限にも数えない。
        let extra = outside.is_some_and(|i| b.through[i].contains(&self.unit));
        if way.iter().filter(inside).count() + usize::from(extra) > self.upper {
            return Some(Bound::Upper);
        }
        for (k, p) in parts.iter().enumerate() {
            let n = self.lower[k];
            if n > 0
                && way
                    .iter()
                    .filter(inside)
                    .filter(|i| p.cells.contains(i))
                    .count()
                    < n
            {
                return Some(Bound::Lower(k, n));
            }
        }
        None
    }
}

// どの失敗例にも少なくとも一つ当たる単位の組を、1 個から順に探す。
// まだ説明できない例のうち、失敗した単位が少ないものから枝を出す。
fn cover(
    failures: &[Vec<usize>],
    weight: impl Fn(usize) -> usize + Copy,
    chosen: &mut Vec<usize>,
    limit: usize,
) -> Option<Vec<usize>> {
    let Some(row) = failures
        .iter()
        .filter(|row| !row.iter().any(|u| chosen.contains(u)))
        .min_by_key(|row| row.len())
    else {
        return Some(chosen.clone());
    };
    if chosen.len() == limit {
        return None;
    }
    // 同じ数の単位で済むなら、調べる空きマスが少ない組を採る。
    row.iter()
        .filter_map(|&u| {
            chosen.push(u);
            let answer = cover(failures, weight, chosen, limit);
            chosen.pop();
            answer
        })
        .min_by_key(|answer| {
            (
                answer.len(),
                answer.iter().copied().map(weight).sum::<usize>(),
            )
        })
}

#[derive(Default)]
struct Evidence {
    failures: Vec<Vec<usize>>,
    forced: Vec<Cell>,
    directions: Vec<Option<Bound>>,
}

impl Evidence {
    fn record(&mut self, cell: Cell, way: &[Cell], failed: &[(usize, Bound)]) {
        if self.failures.is_empty() {
            self.forced
                .extend(way.iter().copied().filter(|&i| i != cell));
        } else {
            self.forced.retain(|i| way.contains(i));
        }
        for &(u, bound) in failed {
            let direction = self.directions[u].get_or_insert(bound);
            if *direction != bound {
                *direction = Bound::Mixed;
            }
        }
        // 例えば「行だけ」で落ちる置き方があれば「同じ行または列」で
        // 落ちる置き方を別に覚える必要はない。特に 2 か所の直積で重複が多い。
        if !self
            .failures
            .iter()
            .any(|row| row.iter().all(|u| failed.iter().any(|(v, _)| v == u)))
        {
            self.failures
                .retain(|row| !failed.iter().all(|(u, _)| row.contains(u)));
            self.failures.push(failed.iter().map(|x| x.0).collect());
        }
    }

    fn explain(&mut self, b: &Board, units: &[Group]) -> Cause {
        debug_assert!(!self.failures.is_empty());
        self.failures.sort_unstable();
        let weight = |u: usize| units[u].cells.len();
        let mut picked = (1..=5)
            .find_map(|n| cover(&self.failures, weight, &mut vec![], n))
            .unwrap_or_default();
        let mut given = None;
        let mut given_at = vec![];
        // 4〜5 単位なら、先にそろえる行・列・部屋も必要なものだけに絞る。
        if picked.len() > 3 {
            picked.sort_unstable();
            let kind = [Unit::Row, Unit::Col, Unit::Room]
                .into_iter()
                .max_by_key(|&kind| {
                    picked
                        .iter()
                        .filter(|&&u| b.unit_at(u).kind == kind)
                        .count()
                })
                .unwrap();
            let max = picked.len() - 1;
            picked.retain(|&u| {
                let name = b.unit_at(u);
                if name.kind != kind || given_at.len() == max {
                    return true;
                }
                given_at.push(name.at);
                false
            });
            given = Some(kind);
        }
        let mut more = picked.is_empty();
        if more {
            for kind in [Unit::Row, Unit::Col, Unit::Room] {
                let rest: Vec<_> = self
                    .failures
                    .iter()
                    .filter(|row| !row.iter().any(|&u| b.unit_at(u).kind == kind))
                    .cloned()
                    .collect();
                if rest.is_empty() {
                    continue;
                }
                let Some(trial) = cover(&rest, weight, &mut vec![], 3) else {
                    continue;
                };
                if more || trial.len() < picked.len() {
                    picked = trial;
                    more = false;
                    given = Some(kind);
                }
            }
        }
        if more {
            // 3 単位では足りないときは、これだけで証明できるとは書かない。
            for _ in 0..3 {
                let mut freq = vec![0; self.directions.len()];
                for &u in self.failures.iter().flatten() {
                    freq[u] += 1;
                }
                let u = (0..freq.len()).max_by_key(|&i| freq[i]).unwrap();
                self.failures.retain(|row| !row.contains(&u));
                picked.push(u);
            }
        }
        picked.sort_unstable();
        let too_many = picked
            .iter()
            .all(|&u| matches!(self.directions[u], Some(Bound::Upper)));
        let minimum = (0..2).find_map(|part| {
            let counts = picked
                .iter()
                .map(|&u| match self.directions[u] {
                    Some(Bound::Lower(k, n)) if k == part => Some(n),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Minimum { part, counts })
        });
        Cause {
            units: picked.into_iter().map(|u| b.unit_at(u)).collect(),
            too_many,
            minimum,
            given,
            given_at,
            more,
            ..Cause::default()
        }
    }
}

impl Board {
    pub(super) fn stated_units(&self, why: &[Why]) -> Vec<usize> {
        (0..self.units().count())
            .filter(|&u| {
                let at = self.unit_at(u);
                why.iter().any(|w| w.cause.uses(&at))
            })
            .collect()
    }

    // 数の幅の途中の上限 n は、n+1 個を置く反例をすべて除ければ十分。
    pub(super) fn capacity_units(
        &self,
        s: &[i8],
        units: &[Group],
        cells: &[Cell],
        n: usize,
    ) -> Option<Vec<UnitAt>> {
        let mut failures = Vec::new();
        self.choices(
            cells,
            n + 1,
            |_, i| !self.near[i].iter().any(|&j| s[j] == STAR),
            |way| {
                let failed = units
                    .iter()
                    .enumerate()
                    .filter_map(|(k, u)| {
                        let count = way
                            .iter()
                            .filter(|&&i| self.through[i].contains(&k))
                            .count();
                        (count > u.count).then_some(k)
                    })
                    .collect();
                failures.push(failed);
                false
            },
        );
        let weight = |u: usize| units[u].cells.len();
        let mut picked = (0..=5).find_map(|n| cover(&failures, weight, &mut vec![], n))?;
        picked.sort_unstable();
        Some(picked.into_iter().map(|u| self.unit_at(u)).collect())
    }

    fn unit_at(&self, u: usize) -> UnitAt {
        let (kind, at) = if u < self.rows.len() {
            (Unit::Row, u)
        } else if u < self.rows.len() + self.cols.len() {
            (Unit::Col, u - self.rows.len())
        } else {
            (Unit::Room, u - self.rows.len() - self.cols.len())
        };
        UnitAt { kind, at }
    }

    // 重なりの ★ の有無は最初の範囲で決め、2 つ目では差の分だけを足す。
    fn layouts(&self, parts: &[Part], mut visit: impl FnMut(&[Cell]) -> bool) {
        let a = parts[0];
        let Some(b) = parts.get(1) else {
            self.choices(a.cells, a.count, |_, _| true, visit);
            return;
        };
        let rest: Vec<_> = b
            .cells
            .iter()
            .copied()
            .filter(|i| !a.cells.contains(i))
            .collect();
        let mut both = Vec::with_capacity(a.count + b.count);
        self.choices(
            a.cells,
            a.count,
            |_, _| true,
            |left| {
                let shared = left.iter().filter(|i| b.cells.contains(i)).count();
                let Some(n) = b.count.checked_sub(shared) else {
                    return false;
                };
                if n == 0 {
                    return visit(left);
                }
                self.choices(
                    &rest,
                    n,
                    |_, i| !left.iter().any(|&j| self.touch(i, j)),
                    |right| {
                        both.clear();
                        both.extend_from_slice(left);
                        both.extend_from_slice(right);
                        visit(&both)
                    },
                )
            },
        );
    }

    // 採用した単位に外の ★ を数えてもまだ残る配置ごとに、
    // どの隣を消せば除けるかを調べる。隣を消さずに済むこともある。
    fn blocked_neighbors(
        &self,
        parts: &[Part],
        limits: &[Limit],
        i: Cell,
        cause: &mut Cause,
        forced: &mut Vec<Cell>,
    ) -> Option<()> {
        let named: Vec<_> = limits
            .iter()
            .filter(|l| cause.uses(&self.unit_at(l.unit)))
            .collect();
        let mut hits = vec![];
        self.layouts(parts, |way| {
            if named.iter().any(|l| {
                let Some(bound) = l.failed(self, way, parts, Some(i)) else {
                    return false;
                };
                cause.given == Some(self.unit_at(l.unit).kind)
                    || (!cause.too_many || bound == Bound::Upper)
                        && cause
                            .minimum
                            .as_ref()
                            .is_none_or(|m| matches!(bound, Bound::Lower(k, _) if k == m.part))
            }) {
                return false;
            }
            let near: Vec<_> = way.iter().copied().filter(|&j| self.touch(i, j)).collect();
            if !hits.contains(&near) {
                hits.push(near);
            }
            false
        });
        cause.blocked =
            (0..=self.near[i].len()).find_map(|n| cover(&hits, |_| 1, &mut vec![], n))?;
        cause.blocked.sort_unstable();
        // 本文で消さなかった隣に置けるものとしても決まる ★ だけを残す。
        if !forced.is_empty() {
            self.layouts(parts, |way| {
                if !way.iter().any(|j| cause.blocked.contains(j)) {
                    forced.retain(|j| way.contains(j));
                }
                forced.is_empty()
            });
        }
        Some(())
    }

    // 外の × も含め、全印がこの範囲だけで成立する場合に限り Some。
    pub(super) fn proof(
        &self,
        units: &[Group],
        parts: &[Part],
        found: &[Mark],
        checks: Checks,
    ) -> Option<Vec<Why>> {
        let inside = |i: Cell| parts.iter().any(|p| p.cells.contains(&i));
        let mut marks = vec![];
        for &(i, v) in found {
            let outside = !inside(i);
            if outside {
                // 隣でなくても、外の ★ と合わせて上限を超え得る単位があれば試す。
                if v == STAR
                    || !self.near[i].iter().any(|&j| inside(j))
                        && !self.through[i].iter().any(|&u| {
                            units[u].count > 0
                                && units[u].cells.iter().filter(|&&j| inside(j)).count()
                                    >= units[u].count
                        })
                {
                    return None;
                }
                // 同じ手で決まる ★ の隣なら、その ★ の証明で足りる。
                if self.near[i].iter().any(|&j| found.contains(&(j, STAR))) {
                    continue;
                }
            }
            marks.push((i, v, outside));
        }
        let mut limits = Vec::new();
        for (unit, u) in units.iter().enumerate() {
            if checks == Checks::Rooms && unit < self.rows.len() + self.cols.len() {
                continue;
            }
            let mut lower = [0; 2];
            let n = u.cells.iter().filter(|&&i| inside(i)).count();
            if n == 0 {
                continue;
            }
            if matches!(checks, Checks::Split | Checks::First) {
                // split で使った下限は、合わせた後も各囲みの内側に必要。
                for (k, p) in parts.iter().enumerate() {
                    if k == 1 && checks == Checks::First {
                        break;
                    }
                    let rest: Vec<_> = u
                        .cells
                        .iter()
                        .copied()
                        .filter(|i| !p.cells.contains(i))
                        .collect();
                    if rest.len() != u.cells.len() {
                        lower[k] = u.count - self.open_capacity(&rest, u.count);
                    }
                }
            }
            if n >= u.count || lower != [0, 0] {
                limits.push(Limit {
                    unit,
                    upper: u.count,
                    lower,
                });
            }
        }
        // 同じ範囲で「必ず隣に ★」が言えるなら、外の ★ を上限に数える
        // 別の行・列・部屋を持ち込まず、従来の根拠を使う。
        let empty = || Evidence {
            directions: vec![None; units.len()],
            ..Evidence::default()
        };
        let mut evidence: Vec<_> = marks
            .iter()
            .map(|&(_, _, outside)| (empty(), outside.then(empty)))
            .collect();
        let mut failed = Vec::new();
        let mut assumed = Vec::new();
        let mut valid = false;
        self.layouts(parts, |way| {
            let failures = |outside, out: &mut Vec<_>| {
                out.clear();
                out.extend(limits.iter().filter_map(|l| {
                    l.failed(self, way, parts, outside)
                        .map(|bound| (l.unit, bound))
                }));
            };
            failures(None, &mut failed);
            if failed.is_empty() {
                valid = true;
            }
            for (&(i, v, outside), (e, neighbor)) in marks.iter().zip(&mut evidence) {
                let conflicts = if outside {
                    if way.iter().any(|&j| self.touch(i, j)) {
                        continue;
                    }
                    if failed.is_empty() {
                        *neighbor = None;
                    } else if let Some(simple) = neighbor {
                        simple.record(i, way, &failed);
                    }
                    failures(Some(i), &mut assumed);
                    &assumed
                } else if way.contains(&i) != (v == STAR) {
                    &failed
                } else {
                    continue;
                };
                if conflicts.is_empty() {
                    valid = false;
                    return true;
                }
                e.record(i, way, conflicts);
            }
            false
        });
        if !valid {
            return None;
        }
        let mut why: Vec<Why> = Vec::new();
        for ((i, v, outside), (full, simple)) in marks.into_iter().zip(evidence) {
            let neighbor = simple.is_some();
            let mut e = simple.unwrap_or(full);
            let mut cause = if e.failures.is_empty() {
                if outside {
                    // 個数と隣接だけで決まる外側の × は図からそのまま読める。
                    continue;
                }
                let by_count = by_count(parts, (i, v));
                Cause {
                    by_count,
                    touch: !by_count,
                    ..Cause::default()
                }
            } else {
                e.explain(self, units)
            };
            cause.neighbor = neighbor;
            if outside && !neighbor {
                cause.assume_star = true;
                self.blocked_neighbors(parts, &limits, i, &mut cause, &mut e.forced)?;
            }
            if let Some(same) = why
                .iter_mut()
                .find(|w| w.cause == cause && found.contains(&(w.cells[0], v)))
            {
                same.cells.push(i);
                same.forced.retain(|j| e.forced.contains(j));
            } else {
                why.push(Why {
                    cells: vec![i],
                    cause,
                    forced: e.forced,
                });
            }
        }
        Some(why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enclose::{Candidate, Mode, Usage};
    use crate::{Technique, OPEN};
    use serde_json::json;

    fn board(k: usize) -> Board {
        let mut borders = vec![0; 40];
        borders[20..].fill(1);
        Board::setup(
            &serde_json::from_value(json!({
                "h": 5, "w": 5, "borders": borders, "clusterSize": k
            }))
            .unwrap(),
        )
    }

    #[test]
    fn overlap_counts_once_and_an_unrelated_outside_cross_fails() {
        let b = board(1);
        let units = b.open_units(&[OPEN; 25]);
        // 12 を外すと 0 と 10 に置くしかなく、1 列目に 2 個になる。
        let parts = [
            Part {
                cells: &[0, 12],
                count: 1,
            },
            Part {
                cells: &[10, 12],
                count: 1,
            },
        ];
        let found = [(0, CROSS), (10, CROSS), (12, STAR), (7, CROSS)];
        let why = b.proof(&units, &parts, &found, Checks::Split).unwrap();
        assert_eq!(
            serde_json::to_value(why).unwrap(),
            json!([
                {"cells":[0,10], "units":[{"kind":"col","at":0}], "tooMany":true},
                {"cells":[12], "units":[{"kind":"col","at":0}], "tooMany":true, "forced":[0,10]}
            ])
        );
        // 1 は 0 の隣だが、実際に ★ が入る 12 の隣ではない。
        assert!(b
            .proof(&units, &parts, &[(1, CROSS)], Checks::Split)
            .is_none());
    }

    #[test]
    fn outside_star_uses_one_slot_but_is_not_part_of_the_enclosure() {
        let b = board(2);
        let units = b.open_units(&[OPEN; 25]);
        // 0 に ★ → 6 が × → 2 と 4 に ★。内側はちょうど上限の 2 マスで、
        // 0 も数えて初めて 1 行目があふれる。6 を消さないなら [4, 6] も可。
        let parts = [Part {
            cells: &[2, 4, 6],
            count: 2,
        }];
        let proof = |found: &[Mark]| b.proof(&units, &parts, found, Checks::Upper);
        let why = proof(&[(0, CROSS)]).unwrap();
        assert_eq!(
            serde_json::to_value(why).unwrap(),
            json!([{"cells":[0], "assumeStar":true, "blocked":[6], "forced":[2,4],
                "units":[{"kind":"row","at":0}], "tooMany":true}])
        );
        assert!(proof(&[(0, STAR)]).is_none());
        assert!(proof(&[(0, CROSS), (6, STAR)]).is_none());
        // 仮定した 0 は同じ行でも、囲みの中に最低 1 個、の 1 個にはならない。
        let limit = Limit {
            unit: 0,
            upper: 2,
            lower: [1, 0],
        };
        assert!(matches!(
            limit.failed(&b, &[6], &parts, Some(0)),
            Some(Bound::Lower(0, 1))
        ));
    }

    #[test]
    fn name_only_neighbors_needed_for_the_conflict_and_recheck_forced_stars() {
        let b = board(2);
        let units = b.open_units(&[OPEN; 25]);
        // 0 の隣の 1 は消さなくても [1, 4] も [2, 4] も 1 行目で失敗する。
        // 6 だけ消す説明で位置まで言えるのは 4 のみ。
        let parts = [Part {
            cells: &[1, 2, 4, 6],
            count: 2,
        }];
        let why = b
            .proof(&units, &parts, &[(0, CROSS)], Checks::Upper)
            .unwrap();
        assert_eq!(why[0].cause.blocked, [6]);
        assert_eq!(why[0].forced, [4]);
    }

    #[test]
    fn a_shared_limit_can_suffice_without_removing_any_neighbors() {
        let b = board(1);
        let units = b.open_units(&[OPEN; 25]);
        let parts = [Part {
            cells: &[1, 2],
            count: 1,
        }];
        // 0 は 1 に隣接し、4 はどちらにも隣接しない。どちらの × も行だけで決まる。
        let why = b
            .proof(&units, &parts, &[(0, CROSS), (4, CROSS)], Checks::Upper)
            .unwrap();
        assert_eq!(
            serde_json::to_value(why).unwrap(),
            json!([{"cells":[0,4], "assumeStar":true, "units":[{"kind":"row","at":0}], "tooMany":true}])
        );
        // 仮定する前から配置がなければ、外の × を証明したことにはならない。
        let impossible = [Part {
            cells: &[1, 2],
            count: 2,
        }];
        assert!(b
            .proof(&units, &impossible, &[(0, CROSS)], Checks::Upper)
            .is_none());
    }

    #[test]
    fn keep_only_the_second_unit_when_it_accounts_for_all_marks() {
        let b = board(2);
        let mut s = [OPEN; 25];
        s[3..5].fill(CROSS);
        let units = b.open_units(&s);
        let mut app = Candidate {
            e: &units[4],
            u: Some(&units[0]),
            count: 2,
            cost: 1,
            mode: Mode::Joint,
        }
        .app(
            &b,
            Usage::Placements,
            vec![(0, STAR), (1, CROSS), (2, STAR), (6, CROSS)],
        );
        let marks = app.found.clone();
        b.explain_placements(&s, app.id, &app.found, &mut app.details);
        let d = serde_json::to_value(app.details).unwrap();
        assert_eq!(app.id, Technique::Enclose);
        assert_eq!(app.found, marks);
        assert_eq!(d["focus"], json!([0, 1, 2, 3, 4]));
        assert_eq!(d["rooms"], json!([]));
        assert_eq!(d["unit"], "row");
        assert_eq!(d["need"], 2);
        assert!(d.get("enclosures").is_none() && d.get("joint").is_none());
        assert_eq!(
            d["why"],
            json!([
                {"cells":[0,2], "units":[], "touch":true},
                {"cells":[1], "units":[], "touch":true}
            ])
        );
    }

    #[test]
    fn only_the_counts_force_the_last_cells() {
        let b = board(2);
        let units = b.open_units(&[OPEN; 25]);
        let part = Part {
            cells: &[0, 2],
            count: 2,
        };
        let why = b
            .proof(&units, &[part], &[(0, STAR), (2, STAR)], Checks::Rooms)
            .unwrap();
        assert_eq!(
            serde_json::to_value(why).unwrap(),
            json!([
                {"cells":[0,2], "units":[], "byCount":true}
            ])
        );
    }

    #[test]
    fn matching_union_and_total_do_not_prove_the_marks() {
        let b = board(2);
        let units = b.open_units(&[OPEN; 25]);
        let parts = [
            Part {
                cells: &[0, 2, 4],
                count: 1,
            },
            Part {
                cells: &[1, 3],
                count: 1,
            },
        ];
        // 1 と 3 のどちらかに ★ が要るので 2 は ×。合計だけでは [0, 2] が残る。
        let found = [(2, CROSS)];
        assert!(b.proof(&units, &parts, &found, Checks::Upper).is_some());
        let merged = Part {
            cells: &units[0].cells,
            count: 2,
        };
        assert!(b.proof(&units, &[merged], &found, Checks::Upper).is_none());
    }

    #[test]
    fn prefer_fewer_units_then_fewer_open_cells() {
        let b = board(1);
        let mut s = [OPEN; 25];
        s[10] = CROSS;
        s[20] = CROSS;
        let units = b.open_units(&s);
        let weight = |u: usize| units[u].cells.len();
        assert_eq!(cover(&[vec![0, 5]], weight, &mut vec![], 1), Some(vec![5]));
        assert_eq!(
            cover(&[vec![0, 5], vec![0, 6]], weight, &mut vec![], 2),
            Some(vec![0])
        );
    }

    #[test]
    fn narrow_the_candidates_before_naming_at_most_three_units() {
        let b = board(1);
        let mut e = Evidence {
            directions: vec![None; b.units().count()],
            ..Evidence::default()
        };
        for u in [0, 2, 5, 10] {
            e.record(0, &[0, 10], &[(u, Bound::Upper)]);
        }
        let cause = e.explain(&b, &b.open_units(&[OPEN; 25]));
        assert_eq!(cause.given, Some(Unit::Row));
        assert_eq!(cause.given_at, [0, 2]);
        assert!(!cause.more);
        assert_eq!(
            serde_json::to_value(cause.units).unwrap(),
            json!([
                {"kind":"col","at":0}, {"kind":"room","at":0}
            ])
        );
    }
}
