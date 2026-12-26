use super::board::stars;
use super::{
    App, Board, Cell, Context, Details, Emit, Mark, Reason, Scan, Technique, Unit, Via, CROSS,
    OPEN, STAR, WAY_LIMIT,
};
use Technique::*;

impl Board {
    pub fn around(&self, s: &[i8], emit: &mut Emit) -> Scan {
        for (i, &v) in s.iter().enumerate() {
            if v != STAR {
                continue;
            }
            let found: Vec<_> = self.near[i]
                .iter()
                .filter(|&&j| s[j] == OPEN)
                .map(|&j| (j, CROSS))
                .collect();
            if !found.is_empty()
                && emit(App {
                    id: Around,
                    found,
                    details: Details {
                        focus: vec![i],
                        ..Details::default()
                    },
                })
            {
                break;
            }
        }
        Ok(())
    }

    pub fn full_or_last(&self, s: &[i8], id: Technique, emit: &mut Emit) -> Scan {
        for (kind, unit) in self.units() {
            let mut count = 0;
            let mut open = 0;
            for &i in unit {
                count += usize::from(s[i] == STAR);
                open += usize::from(s[i] == OPEN);
            }
            if count > self.k || count + open < self.k {
                return Err(self.contradiction(|| {
                    let reason = if count > self.k {
                        Reason::TooManyStars {
                            count,
                            limit: self.k,
                        }
                    } else {
                        Reason::TooFewCells {
                            need: self.k - count,
                            open,
                        }
                    };
                    Context::unit(reason, unit, kind)
                }));
            }
            let value = match id {
                Full if open > 0 && count == self.k => CROSS,
                Last if open > 0 && count + open == self.k => STAR,
                _ => continue,
            };
            if emit(App {
                id,
                found: unit
                    .iter()
                    .filter(|&&i| s[i] == OPEN)
                    .map(|&i| (i, value))
                    .collect(),
                details: Details {
                    focus: unit.to_vec(),
                    unit: Some(kind),
                    ..Details::default()
                },
            }) {
                break;
            }
        }
        Ok(())
    }

    // 互いに隣接せず、fits の上限を守る need マスを辞書順に列挙。
    // visit が true を返せば打ち切る。
    pub fn choices(
        &self,
        open: &[Cell],
        need: usize,
        fits: impl Fn(&[Cell], Cell) -> bool,
        mut visit: impl FnMut(&[Cell]) -> bool,
    ) -> bool {
        let can_add =
            |chosen: &[Cell], i: Cell| !chosen.iter().any(|&j| self.touch(i, j)) && fits(chosen, i);
        // 仮置き中にも頻繁に呼ばれる 3 星までは、再帰用の配列を作らず同じ順で試す。
        if need == 1 {
            return open.iter().any(|&i| can_add(&[], i) && visit(&[i]));
        }
        if need == 2 || need == 3 {
            for (a, &i) in open.iter().enumerate() {
                if !can_add(&[], i) {
                    continue;
                }
                for b in a + 1..open.len() {
                    let j = open[b];
                    if !can_add(&[i], j) {
                        continue;
                    }
                    let done = if need == 2 {
                        visit(&[i, j])
                    } else {
                        open[b + 1..]
                            .iter()
                            .any(|&k| can_add(&[i, j], k) && visit(&[i, j, k]))
                    };
                    if done {
                        return true;
                    }
                }
            }
            return false;
        }

        fn pick(
            open: &[Cell],
            left: usize,
            chosen: &mut Vec<Cell>,
            can_add: &impl Fn(&[Cell], Cell) -> bool,
            visit: &mut impl FnMut(&[Cell]) -> bool,
        ) -> bool {
            if left == 0 {
                return visit(chosen);
            }
            if left > open.len() {
                return false;
            }
            for a in 0..=open.len() - left {
                if !can_add(chosen, open[a]) {
                    continue;
                }
                chosen.push(open[a]);
                if pick(&open[a + 1..], left - 1, chosen, can_add, visit) {
                    return true;
                }
                chosen.pop();
            }
            false
        }
        pick(open, need, &mut Vec::new(), &can_add, &mut visit)
    }

    // need マスごとの平らな配列に並べる。上限を超えた場合も 1 通り余分に残す。
    pub fn list_ways(
        &self,
        open: &[Cell],
        need: usize,
        limit: usize,
        fits: impl Fn(&[Cell], Cell) -> bool,
        ways: &mut Vec<Cell>,
    ) -> bool {
        ways.clear();
        let max_cells = limit.saturating_mul(need);
        self.choices(open, need, fits, |way| {
            ways.extend_from_slice(way);
            ways.len() > max_cells
        })
    }

    // 広い範囲の 2・3 星は、全列挙の前に「印が決まらない」ことだけを安く確かめる。
    // 各マスを先頭に 1 通りずつ置け、どの置き方にも共通する ★ やその隣が
    // なければ、さらに置き方を足しても印は決まらない。不明なら通常どおり列挙する。
    pub fn no_forced(
        &self,
        open: &[Cell],
        need: usize,
        fits: impl Fn(&[Cell], Cell) -> bool,
    ) -> bool {
        if !(2..=3).contains(&need) || open.len() < 16 {
            return false;
        }
        let mut common = Vec::new();
        for (at, &i) in open.iter().enumerate() {
            if !fits(&[], i) {
                return false;
            }
            let mut way = [i; 3];
            let mut n = 1;
            // マス順に並んだ同じ行・部屋を端から試し続けないよう、離れた所から探す。
            while n < need {
                let start = (at + open.len() * n / need) % open.len();
                let Some(&j) = open[start..].iter().chain(&open[..start]).find(|&&j| {
                    !way[..n].iter().any(|&c| c == j || self.touch(c, j)) && fits(&way[..n], j)
                }) else {
                    break;
                };
                way[n] = j;
                n += 1;
            }
            if n < need {
                // 2 個目の選び方によって 3 個目が置けないことがある。
                // そのマスを使う別の 1 通りを探す。
                if n != 2
                    || !self.choices(
                        open,
                        2,
                        |chosen, j| {
                            j != i
                                && !self.touch(i, j)
                                && if chosen.is_empty() {
                                    fits(&[i], j)
                                } else {
                                    fits(&[i, chosen[0]], j)
                                }
                        },
                        |pair| {
                            way[1..].copy_from_slice(pair);
                            true
                        },
                    )
                {
                    return false;
                }
            }
            let way = &way[..need];
            if at == 0 {
                for &c in way {
                    common.push(c);
                    common.extend_from_slice(&self.near[c]);
                }
            } else if !common.is_empty() {
                common.retain(|&j| way.iter().any(|&c| c == j || self.touch(c, j)));
            }
        }
        common.is_empty()
    }

    // 候補内、次に最初の置き方の隣接順で印を足す。
    // すべての置き方に共通かどうかの検査は、最初と異なることの多い末尾から行う。
    pub fn forced(
        &self,
        s: &[i8],
        open: &[Cell],
        need: usize,
        ways: &[Cell],
        used: &mut [usize],
    ) -> Option<Vec<Mark>> {
        if ways.is_empty() {
            return None;
        }
        let count = ways.len() / need;
        used.fill(0);
        for &i in ways {
            used[i] += 1;
        }
        let mut found = Vec::new();
        for &i in open {
            if used[i] == 0 {
                found.push((i, CROSS));
            } else if used[i] == count {
                found.push((i, STAR));
            }
        }
        for &c in &ways[..need] {
            for &i in &self.near[c] {
                if s[i] == OPEN
                    && used[i] == 0
                    && !found.iter().any(|&(j, _)| j == i)
                    && ways
                        .chunks_exact(need)
                        .rev()
                        .all(|way| way.iter().any(|&q| self.touch(q, i)))
                {
                    found.push((i, CROSS));
                }
            }
        }
        Some(found)
    }

    fn can_place(&self, open: &[Cell], need: usize) -> bool {
        self.choices(open, need, |_, _| true, |_| true)
    }

    // 未定のマスだけを受け取る。互いに隣接するマスは 2×2 の 4 マスまで。
    pub fn open_capacity(&self, open: &[Cell], limit: usize) -> usize {
        if limit <= 1 || open.len() <= 1 {
            return limit.min(open.len());
        }
        if limit == 2 {
            return 1 + usize::from(open.len() > 4 || self.can_place(open, 2));
        }
        let mut most = 1;
        for need in 2..=limit.min(open.len()) {
            if !self.can_place(open, need) {
                break;
            }
            most += 1;
        }
        most
    }

    // どの置き方でも星がちょうど 1 個入る連結成分。ways は need 個ずつの並び。
    pub fn one_of(&self, usable: Vec<Cell>, need: usize, ways: &[Cell]) -> Vec<Vec<Cell>> {
        if need == 1 {
            return vec![usable];
        }
        let mut seen = vec![false; self.room.len()];
        let mut groups = Vec::new();
        for &i in &usable {
            if seen[i] {
                continue;
            }
            let mut group = vec![i];
            seen[i] = true;
            let mut q = 0;
            while q < group.len() {
                for &j in &usable {
                    if !seen[j] && self.touch(group[q], j) {
                        seen[j] = true;
                        group.push(j);
                    }
                }
                q += 1;
            }
            if ways
                .chunks_exact(need)
                .all(|way| way.iter().filter(|i| group.contains(i)).count() == 1)
            {
                group.sort_unstable();
                groups.push(group);
            }
        }
        groups
    }

    pub fn placements(&self, s: &[i8], trial_base: Option<&[i8]>, emit: &mut Emit) -> Scan {
        let mut used = vec![0; s.len()];
        let mut ways = Vec::new();
        let mut open = Vec::new();
        for (kind, unit) in self.units() {
            // 仮置き前にこの手筋を使い切っている。範囲内に変化がなければ置き方は
            // 同じで、周りの未定マスは減るだけなので、新しい印は決まらない。
            if trial_base.is_some_and(|base| unit.iter().all(|&i| base[i] == s[i])) {
                continue;
            }
            let need = self.k.saturating_sub(stars(s, unit));
            if need == 0 {
                continue;
            }
            open.clear();
            open.extend(unit.iter().copied().filter(|&i| s[i] == OPEN));
            // 1 星で 9 マス以上なら、すべてに隣接するマスはない。
            // 2 星で 14 マス以上なら、任意のマスとその隣を除いても 5 マス以上残り、
            // 隣り合わない 2 マスを選べる。どのマスも他の 1 マスと組にできる。
            if (need == 1 && open.len() >= 9) || (need == 2 && open.len() >= 14) {
                continue;
            }
            if self.list_ways(&open, need, WAY_LIMIT, |_, _| true, &mut ways) {
                continue;
            }
            let found = self
                .forced(s, &open, need, &ways, &mut used)
                .ok_or_else(|| {
                    self.contradiction(|| {
                        Context::unit(Reason::UnitNoWay { count: need }, unit, kind)
                    })
                })?;
            if found.is_empty() {
                continue;
            }
            let usable = open.iter().copied().filter(|&i| used[i] > 0).collect();
            if emit(App {
                id: Placements,
                found,
                details: Details {
                    focus: unit.to_vec(),
                    unit: Some(kind),
                    need: Some(need),
                    blocks: Some(self.one_of(usable, need, &ways)),
                    ..Details::default()
                },
            }) {
                break;
            }
        }
        Ok(())
    }

    pub fn block(&self, s: &[i8], emit: &mut Emit) -> Scan {
        let areas: Vec<_> = self
            .areas
            .iter()
            .map(|area| {
                let need = self.k.saturating_sub(stars(s, area));
                let open: Vec<_> = area.iter().copied().filter(|&j| s[j] == OPEN).collect();
                (need, open)
            })
            .collect();
        let mut kill = vec![None; s.len()];
        let mut affected = vec![false; areas.len()];
        let fills = |line: &Vec<Cell>| stars(s, line) + 1 == self.k;
        let row_full: Vec<_> = self.rows.iter().map(fills).collect();
        let col_full: Vec<_> = self.cols.iter().map(fills).collect();
        let mut left = Vec::new();
        for i in 0..s.len() {
            if s[i] != OPEN || self.near[i].iter().any(|&j| s[j] == STAR) {
                continue;
            }
            kill.fill(None);
            affected.fill(false);
            for &j in &self.near[i] {
                if s[j] == OPEN {
                    kill[j] = Some(Via::Near);
                    affected[self.room[j]] = true;
                }
            }
            let (y, x) = self.coords[i];
            for (line, full, via) in [
                (&self.rows[y], row_full[y], Via::Row),
                (&self.cols[x], col_full[x], Via::Col),
            ] {
                if full {
                    for &j in line {
                        if j != i && s[j] == OPEN {
                            kill[j].get_or_insert(via);
                            affected[self.room[j]] = true;
                        }
                    }
                }
            }
            for (r, &(need, ref open)) in areas.iter().enumerate() {
                if r == self.room[i] || need == 0 || !affected[r] {
                    continue;
                }
                left.clear();
                // 2 星までなら、それ以上マスを調べても置けると分かっている。
                let limit = match need {
                    1 => 1,
                    2 => 5,
                    _ => open.len(),
                };
                left.extend(
                    open.iter()
                        .copied()
                        .filter(|&j| kill[j].is_none())
                        .take(limit),
                );
                if self.can_place(&left, need) {
                    continue;
                }
                let hit: Vec<_> = open
                    .iter()
                    .copied()
                    .filter(|&j| kill[j].is_some())
                    .collect();
                let via = [Via::Near, Via::Row, Via::Col]
                    .into_iter()
                    .filter(|&v| hit.iter().any(|&j| kill[j] == Some(v)))
                    .collect();
                if emit(App {
                    id: Block,
                    found: vec![(i, CROSS)],
                    details: Details {
                        focus: self.areas[r].clone(),
                        rooms: hit,
                        unit: Some(Unit::Room),
                        need: Some(need),
                        via: Some(via),
                        ..Details::default()
                    },
                }) {
                    return Ok(());
                }
                // この仮定でふさがる部屋は最初の一つだけを示す。
                break;
            }
        }
        Ok(())
    }
}
