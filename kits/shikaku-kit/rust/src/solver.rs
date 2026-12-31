use crate::{check_solution, Clue, Puzzle, Rect};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
#[path = "incremental.rs"]
pub(crate) mod incremental;
use incremental::Incremental;
#[path = "techniques/mod.rs"]
mod techniques;
use techniques::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Solved,
    Stuck,
    Broken,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub technique: &'static str,
    pub tier: u8,
    pub cells: Vec<(usize, usize)>,
    pub rects: Vec<usize>,
    pub wall: Vec<usize>,
    pub open: Vec<usize>,
    pub focus: Vec<usize>,
    pub assumed: Vec<(usize, usize)>,
    pub rounds: Option<u8>,
    pub work: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Solved {
    pub state: State,
    pub owner: Vec<Option<usize>>,
    pub rects: Vec<Option<Rect>>,
    pub walls: Vec<Option<bool>>,
    pub steps: Vec<Step>,
    pub tier: u8,
    pub work: u64,
    initial_candidates: usize,
    numbered_candidates: usize,
    candidate_stats_complete: bool,
}
#[derive(Clone, Debug)]
pub struct Limits {
    pub max_tier: u8,
    pub trial_work: u64,
    pub total_work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tier: 7,
            trial_work: 12_000_000,
            total_work: 40_000_000,
        }
    }
}
impl Limits {
    pub fn unlimited() -> Self {
        Self {
            max_tier: 7,
            trial_work: u64::MAX,
            total_work: u64::MAX,
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct TechniqueInfo {
    pub id: &'static str,
    pub tier: u8,
    pub name_ja: &'static str,
    pub name_en: &'static str,
    pub text_ja: &'static str,
    pub text_en: &'static str,
}
macro_rules! info {
    ($id:literal,$tier:literal,$ja:literal,$en:literal,$text:literal,$eng:literal) => {
        TechniqueInfo {
            id: $id,
            tier: $tier,
            name_ja: $ja,
            name_en: $en,
            text_ja: $text,
            text_en: $eng,
        }
    };
}
const ONLY_RECT: usize = 0;
const COMMON: usize = 1;
const ONLY_OWNER: usize = 2;
const STRAND: usize = 3;
const PAIR: usize = 4;
const AREA: usize = 5;
const READ_STRAND: usize = 6;
const READ_SQUEEZE: usize = 7;
const READ_AREA: usize = 8;
const SHORT_READ: usize = 9;
const TRIAL: usize = 10;
const NESTED_TRIAL: usize = 11;
static INFO: &[TechniqueInfo] = &[
    info!(
        "only_rect",
        1,
        "置き方が1通り",
        "Only rectangle",
        "残った長方形が1通りならそのマスが決まる。",
        "A sole rectangle fixes its cells."
    ),
    info!(
        "common",
        1,
        "置き方の共通部分",
        "Common cells",
        "すべての置き方に入るマスはその数字に属する。",
        "Every placement contains these cells."
    ),
    info!(
        "only_owner",
        1,
        "届く数字が1つ",
        "Only owner",
        "一つの数字しか届かないマスはその数字に属する。",
        "Only one clue can cover the cell."
    ),
    info!(
        "strand",
        2,
        "取り残し",
        "Stranded cell",
        "届かないマスが生じる置き方を除く。",
        "Remove placements leaving a cell uncovered."
    ),
    info!(
        "pair",
        3,
        "数字の組",
        "Clue pair",
        "二つの数字が分担するマスを覆えない組を除く。",
        "Two clues must cover all cells exclusive to them."
    ),
    info!(
        "area",
        3,
        "面積の勘定",
        "Area balance",
        "区画に入る面積の上下限を合計し、区画の面積と比べる。",
        "Compare the area of a region with the minimum and maximum covered area."
    ),
    info!(
        "read_strand",
        4,
        "届かないマスの矛盾",
        "Read uncovered",
        "仮の所属から基本の手を1巡進めると届かないマスができる。",
        "One basic round leaves an uncovered cell."
    ),
    info!(
        "read_squeeze",
        4,
        "置き場の矛盾",
        "Read placement",
        "仮の所属から基本の手を1巡進めると置き場がなくなる。",
        "One basic round removes every placement."
    ),
    info!(
        "read_area",
        4,
        "面積の矛盾",
        "Read area",
        "仮の所属から基本の手を1巡進めると長方形の面積の上下限が盤面と合わなくなる。",
        "One basic round leaves incompatible area bounds."
    ),
    info!(
        "short_read",
        5,
        "短い読み",
        "Short read",
        "仮の所属から基本の手を3巡以内進めると矛盾する。",
        "Up to three basic rounds reveal a contradiction."
    ),
    info!(
        "trial",
        6,
        "仮置き",
        "Trial",
        "可能な所属をすべて試し矛盾と共通部分を調べる。",
        "Try every owner and retain common consequences."
    ),
    info!(
        "nested_trial",
        7,
        "入れ子の仮置き",
        "Nested trial",
        "仮置きの中で近くのマスにも仮置きする。",
        "Try nearby cells within a trial."
    ),
];
pub fn techniques() -> &'static [TechniqueInfo] {
    INFO
}
#[derive(Clone)]
struct Domains {
    owner: Vec<Option<usize>>,
    rects: Vec<Vec<Rect>>,
    dirty: BTreeSet<usize>,
    assigned: Vec<(usize, usize)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Placement,
    Uncovered,
    Area,
    Budget,
}
type Outcome<T> = Result<T, Stop>;
struct Budget {
    used: u64,
    limit: u64,
}
impl Budget {
    fn charge(&mut self, n: usize) -> Outcome<()> {
        self.charge_work(n as u64)
    }
    fn charge_work(&mut self, n: u64) -> Outcome<()> {
        let next = self.used.saturating_add(n);
        if next > self.limit {
            self.used = self.limit;
            Err(Stop::Budget)
        } else {
            self.used = next;
            Ok(())
        }
    }
}
fn initial(p: &Puzzle, b: &mut Budget) -> Outcome<Domains> {
    let mut owner = vec![None; p.len()];
    for (id, &(i, _)) in p.numbers().iter().enumerate() {
        owner[i] = Some(id);
    }
    let min_total: usize = p
        .numbers()
        .iter()
        .map(|&(_, c)| match c {
            Clue::Unknown => 1,
            Clue::Number(n) => n as usize,
        })
        .sum();
    let max_unknown = p.len().saturating_sub(min_total) + 1;
    let unknown_count = p
        .numbers()
        .iter()
        .filter(|(_, c)| *c == Clue::Unknown)
        .count();
    let mut rects = Vec::new();
    let mut total = 0;
    let cap = crate::candidate_limit(p.len(), 250_000, 16);
    // Closest clue to either side, excluding the cell itself.
    let mut left = vec![0; p.len()];
    let mut right = vec![p.w(); p.len()];
    for y in 0..p.h() {
        let mut edge = 0;
        for x in 0..p.w() {
            let i = y * p.w() + x;
            left[i] = edge;
            if owner[i].is_some() {
                edge = x + 1;
            }
        }
        edge = p.w();
        for x in (0..p.w()).rev() {
            let i = y * p.w() + x;
            right[i] = edge;
            if owner[i].is_some() {
                edge = x;
            }
        }
    }
    for (id, &(i, c)) in p.numbers().iter().enumerate() {
        let (cx, cy) = (i % p.w(), i / p.w());
        let mut list = Vec::new();
        let size = match c {
            Clue::Number(n) => Some(n as usize),
            Clue::Unknown if unknown_count == 1 => Some(max_unknown),
            Clue::Unknown => None,
        };
        if size == Some(1) {
            b.charge(1)?;
            rects.push(vec![Rect {
                x: cx,
                y: cy,
                w: 1,
                h: 1,
            }]);
            total += 1;
            continue;
        }
        // For an unknown clue, horizontal extent of each vertical span is
        // limited by the nearest other clue in every row of that span.
        b.charge(p.len())?;
        let bounds = |y: usize| {
            let i = y * p.w() + cx;
            (left[i], right[i], owner[i].is_some_and(|v| v != id))
        };
        let mut top_left = 0;
        let mut top_right = p.w();
        for y in (0..=cy).rev() {
            let (l, r, blocked) = bounds(y);
            if blocked {
                break;
            }
            top_left = top_left.max(l);
            top_right = top_right.min(r);
            let (mut left, mut right) = (top_left, top_right);
            for bottom in cy..p.h() {
                let (l, r, blocked) = bounds(bottom);
                if blocked {
                    break;
                }
                left = left.max(l);
                right = right.min(r);
                let h = bottom - y + 1;
                b.charge(1)?;
                if h > size.unwrap_or(max_unknown) {
                    break;
                }
                let max_w = match size {
                    Some(n) if n % h == 0 => n / h,
                    Some(_) => continue,
                    None => max_unknown / h,
                }
                .min(right - left);
                let min_w = size.map_or(1, |n| n / h);
                for w in min_w..=max_w {
                    let start = left.max((cx + 1).saturating_sub(w));
                    let end = cx.min(right - w);
                    for x in start..=end {
                        b.charge(1)?;
                        list.push(Rect { x, y, w, h });
                        total += 1;
                        if total > cap {
                            return Err(Stop::Budget);
                        }
                    }
                }
            }
        }
        rects.push(list);
    }
    Ok(Domains {
        owner,
        rects,
        dirty: BTreeSet::new(),
        assigned: Vec::new(),
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reach {
    by_cell: Vec<Vec<usize>>,
    by_clue: Vec<Vec<usize>>,
    pairs: BTreeMap<(usize, usize), BTreeSet<usize>>,
    active: BTreeSet<usize>,
}
fn refresh(p: &Puzzle, d: &mut Domains, b: &mut Budget) -> Outcome<Reach> {
    let mut owned = vec![0; d.rects.len()];
    let mut bounds = vec![(p.w(), p.h(), 0, 0); d.rects.len()];
    let stride = p.w() + 1;
    let mut occupied = vec![0usize; stride * (p.h() + 1)];
    b.charge(p.len())?;
    for (i, id) in d.owner.iter().enumerate() {
        let (x, y) = (i % p.w(), i / p.w());
        let j = (y + 1) * stride + x + 1;
        occupied[j] = occupied[j - 1] + occupied[j - stride] - occupied[j - stride - 1]
            + usize::from(id.is_some());
        if let Some(id) = id {
            owned[*id] += 1;
            let (l, t, r, b) = &mut bounds[*id];
            *l = (*l).min(x);
            *t = (*t).min(y);
            *r = (*r).max(x + 1);
            *b = (*b).max(y + 1);
        }
    }
    let mut by_cell = vec![Vec::new(); p.len()];
    let mut by_clue = vec![Vec::new(); d.rects.len()];
    let mut seen = vec![usize::MAX; p.len()];
    let (mut minimum, mut maximum) = (0, 0);
    for (id, list) in d.rects.iter_mut().enumerate() {
        b.charge(list.len())?;
        let (l, t, r, bottom) = bounds[id];
        list.retain(|rect| {
            let (x, y, x2, y2) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
            x <= l
                && y <= t
                && x2 >= r
                && y2 >= bottom
                && occupied[y2 * stride + x2] + occupied[y * stride + x]
                    - occupied[y2 * stride + x]
                    - occupied[y * stride + x2]
                    == owned[id]
        });
        if list.is_empty() {
            return Err(Stop::Placement);
        }
        let (area, low, high) = list
            .iter()
            .map(|r| r.area())
            .fold((0u64, usize::MAX, 0), |(sum, l, h), a| {
                (sum + a as u64, l.min(a), h.max(a))
            });
        minimum += low;
        maximum += high;
        if area > p.len() as u64 * 3 {
            // Difference grid represents the union of even very large candidate rectangles.
            b.charge(list.len() + p.len())?;
            let mut delta = vec![0i32; occupied.len()];
            for r in list.iter() {
                delta[r.y * stride + r.x] += 1;
                delta[r.y * stride + r.x + r.w] -= 1;
                delta[(r.y + r.h) * stride + r.x] -= 1;
                delta[(r.y + r.h) * stride + r.x + r.w] += 1;
            }
            for y in 0..p.h() {
                for x in 0..p.w() {
                    let j = y * stride + x;
                    if x > 0 {
                        delta[j] += delta[j - 1];
                    }
                    if y > 0 {
                        delta[j] += delta[j - stride];
                    }
                    if x > 0 && y > 0 {
                        delta[j] -= delta[j - stride - 1];
                    }
                    if delta[j] > 0 {
                        let i = y * p.w() + x;
                        by_cell[i].push(id);
                        by_clue[id].push(i);
                    }
                }
            }
        } else {
            b.charge_work(area)?;
            for &r in list.iter() {
                for i in r.cells(p.w()) {
                    if seen[i] != id {
                        seen[i] = id;
                        by_cell[i].push(id);
                        by_clue[id].push(i);
                    }
                }
            }
        }
    }
    if by_cell.iter().any(Vec::is_empty) {
        return Err(Stop::Uncovered);
    }
    if minimum > p.len() || maximum < p.len() {
        return Err(Stop::Area);
    }
    d.assigned.clear();
    d.dirty.clear();
    let mut pairs = BTreeMap::<_, BTreeSet<_>>::new();
    for (i, ids) in by_cell.iter().enumerate() {
        if let [a, c] = ids[..] {
            pairs.entry((a, c)).or_default().insert(i);
        }
    }
    let active = d
        .rects
        .iter()
        .enumerate()
        .filter_map(|(id, list)| (list.len() > 1).then_some(id))
        .collect();
    Ok(Reach {
        by_cell,
        by_clue,
        pairs,
        active,
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Deduction {
    reason: usize,
    cells: Vec<(usize, usize)>,
    focus: Vec<usize>,
    assumed: Vec<(usize, usize)>,
    rounds: Option<u8>,
    excluded: Vec<(usize, usize)>,
}
fn rects_and_walls(p: &Puzzle, d: &Domains) -> (Vec<Option<Rect>>, Vec<Option<bool>>) {
    let mut bounds = vec![(p.w(), p.h(), 0, 0, 0); d.rects.len()];
    for (i, &id) in d.owner.iter().enumerate() {
        if let Some(id) = id {
            let (x, y) = (i % p.w(), i / p.w());
            let (l, t, r, b, n) = &mut bounds[id];
            *l = (*l).min(x);
            *t = (*t).min(y);
            *r = (*r).max(x + 1);
            *b = (*b).max(y + 1);
            *n += 1;
        }
    }
    let rects: Vec<_> = d
        .rects
        .iter()
        .enumerate()
        .map(|(id, list)| {
            let (x, y, r, b, n) = bounds[id];
            let fixed_number = matches!(p.numbers()[id].1,Clue::Number(v) if v as usize==n);
            let fixed_unknown = list.len() == 1 && list[0].area() == n;
            if (fixed_number || fixed_unknown) && (r - x) * (b - y) == n {
                Some(Rect {
                    x,
                    y,
                    w: r - x,
                    h: b - y,
                })
            } else {
                None
            }
        })
        .collect();
    let walls = p
        .edges()
        .map(|(a, b)| match (d.owner[a], d.owner[b]) {
            (Some(x), Some(y)) => Some(x != y),
            (Some(x), None) | (None, Some(x)) if rects[x].is_some() => Some(true),
            _ => None,
        })
        .collect();
    (rects, walls)
}
#[cfg(test)]
fn geometry_changes(
    p: &Puzzle,
    d: &Domains,
    out: &mut Solved,
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let (rects, walls) = rects_and_walls(p, d);
    let mut wall = Vec::new();
    let mut open = Vec::new();
    for (i, (&old, &new)) in out.walls.iter().zip(&walls).enumerate() {
        if old.is_none() {
            match new {
                Some(true) => wall.push(i),
                Some(false) => open.push(i),
                None => {}
            }
        }
    }
    let fixed = rects
        .iter()
        .zip(&out.rects)
        .enumerate()
        .filter_map(|(id, (new, old))| (new.is_some() && old.is_none()).then_some(id))
        .collect();
    out.rects = rects;
    out.walls = walls;
    (fixed, wall, open)
}
// If a clue has both an exclusive cell and common cells, the exclusive
// cell is a sufficient starting point: its own common part follows below.
#[cfg(test)]
fn display_basic(p: &Puzzle, d: &Domains, reach: &Reach) -> Vec<Deduction> {
    let mut changes = basic(p, d, reach);
    let mut common = vec![None; d.rects.len()];
    for (index, change) in changes.iter().enumerate() {
        if change.reason == COMMON {
            common[change.cells[0].1] = Some(index);
        }
    }
    for index in 0..changes.len() {
        if changes[index].reason == ONLY_OWNER {
            if let Some(first) = common[changes[index].cells[0].1] {
                changes.swap(first, index);
                changes[index].cells.clear();
            }
        }
    }
    changes.retain(|change| !change.cells.is_empty());
    changes
}

// Close each affected clue using only its own remaining placements. All
// changes are prepared before publishing ownership, including on a budget stop.
fn close_clues(
    p: &Puzzle,
    d: &mut Domains,
    cells: &mut Vec<(usize, usize)>,
    b: &mut Budget,
) -> Outcome<()> {
    let mut groups = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for &(i, id) in cells.iter() {
        groups.entry(id).or_default().push(i);
    }
    let mut updates = Vec::new();
    for (id, seeds) in groups {
        let list = &d.rects[id];
        b.charge_work(list.len() as u64 * seeds.len() as u64)?;
        let kept: Vec<_> = list
            .iter()
            .copied()
            .filter(|r| seeds.iter().all(|&i| r.contains(i, p.w())))
            .collect();
        if kept.is_empty() {
            return Err(Stop::Placement);
        }
        let common = common_rect(&kept);
        b.charge(common.area())?;
        for i in common.cells(p.w()) {
            match d.owner[i] {
                Some(other) if other != id => return Err(Stop::Placement),
                None => cells.push((i, id)),
                _ => {}
            }
        }
        updates.push((id, kept));
    }
    cells.sort_unstable();
    cells.dedup();
    if cells.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(Stop::Placement);
    }
    apply(d, cells)?;
    for (id, kept) in updates {
        d.rects[id] = kept;
        d.dirty.insert(id);
    }
    Ok(())
}

fn record(
    p: &Puzzle,
    d: &mut Domains,
    out: &mut Solved,
    mut change: Deduction,
    b: &mut Budget,
    previous: &mut u64,
    cache: &mut Incremental,
) -> Outcome<()> {
    if change
        .cells
        .iter()
        .any(|&(i, id)| d.owner[i].is_some_and(|other| other != id))
    {
        return Err(Stop::Placement);
    }
    change.cells.retain(|&(i, _)| d.owner[i].is_none());
    if change.cells.is_empty() {
        return Ok(());
    }
    close_clues(p, d, &mut change.cells, b)?;
    cache.assign_geometry(p, &change.cells);
    let (fixed, wall, open) = cache.geometry(p, d, out);
    change.focus.sort_unstable();
    change.focus.dedup();
    let info = &INFO[change.reason];
    let work = b.used.saturating_sub(*previous);
    *previous = b.used;
    out.steps.push(Step {
        technique: info.id,
        tier: info.tier,
        cells: change.cells,
        rects: fixed,
        wall,
        open,
        focus: change.focus,
        assumed: change.assumed,
        rounds: change.rounds,
        work,
    });
    out.tier = out.tier.max(info.tier);
    Ok(())
}
pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    let mut out = Solved {
        state: State::Stuck,
        owner: vec![None; p.len()],
        rects: vec![None; p.numbers().len()],
        walls: vec![None; p.edge_count()],
        steps: vec![],
        tier: 0,
        work: 0,
        initial_candidates: 0,
        numbered_candidates: 0,
        candidate_stats_complete: false,
    };
    for (id, &(i, c)) in p.numbers().iter().enumerate() {
        out.owner[i] = Some(id);
        if c == Clue::Number(1) {
            out.rects[id] = Some(Rect {
                x: i % p.w(),
                y: i / p.w(),
                w: 1,
                h: 1,
            });
        }
    }
    out.walls = p
        .edges()
        .map(|(a, b)| match (out.owner[a], out.owner[b]) {
            (Some(x), Some(y)) => Some(x != y),
            (Some(x), None) | (None, Some(x)) if out.rects[x].is_some() => Some(true),
            _ => None,
        })
        .collect();
    if !p.area_possible() {
        out.state = State::Broken;
        return out;
    }
    if p.len() > crate::MAX_CELLS {
        return out;
    }
    let mut budget = Budget {
        used: 0,
        limit: limits.total_work,
    };
    let mut d = match initial(p, &mut budget) {
        Ok(d) => d,
        Err(_) => {
            out.work = budget.used;
            return out;
        }
    };
    out.candidate_stats_complete = true;
    out.initial_candidates = d.rects.iter().map(Vec::len).sum();
    out.numbered_candidates = d
        .rects
        .iter()
        .zip(p.numbers())
        .filter(|(_, (_, c))| matches!(c, Clue::Number(_)))
        .map(|(r, _)| r.len())
        .sum();
    let (r, w) = rects_and_walls(p, &d);
    out.rects = r;
    out.walls = w;
    let mut previous = 0;
    let mut cache = Incremental::new(p);
    let result = (|| {
        let mut pending_reason: Option<Deduction> = None;
        let mut deep_work = 0u64;
        loop {
            cache.refresh(p, &mut d, &mut budget)?;
            if pending_reason.is_none() {
                let (rects, wall, open) = cache.geometry(p, &d, &mut out);
                if let Some(step) = out.steps.last_mut() {
                    step.rects.extend(rects);
                    step.wall.extend(wall);
                    step.open.extend(open);
                    step.rects.sort_unstable();
                    step.wall.sort_unstable();
                    step.open.sort_unstable();
                }
            }
            let changes = cache.changes(p, &d, pending_reason.is_some(), &mut budget)?;
            if !changes.is_empty() {
                for mut change in changes {
                    if let Some(cause) = &pending_reason {
                        change.reason = cause.reason;
                        change.focus.extend(&cause.focus);
                        change.assumed.clone_from(&cause.assumed);
                        change.rounds = cause.rounds;
                    }
                    record(
                        p,
                        &mut d,
                        &mut out,
                        change,
                        &mut budget,
                        &mut previous,
                        &mut cache,
                    )?;
                }
                pending_reason = None;
                deep_work = 0;
                continue;
            }
            if cache.remaining == 0 {
                let (r, w) = rects_and_walls(p, &d);
                out.rects = r;
                out.walls = w;
                let answer: Vec<_> = out.walls.iter().map(|v| v.unwrap()).collect();
                return if check_solution(p, &answer).is_ok() {
                    Ok(State::Solved)
                } else {
                    Err(Stop::Placement)
                };
            }
            let mut changed = false;
            for reason in [STRAND, PAIR, AREA] {
                if INFO[reason].tier > limits.max_tier {
                    continue;
                }
                let result = match reason {
                    STRAND => strand_filter(p, &mut d, &mut cache, &mut budget),
                    PAIR => pair_filter(p, &mut d, &cache.reach, &mut budget),
                    _ => area_filter(p, &mut d, &cache, &mut budget),
                }?;
                if let Some(focus) = result {
                    out.tier = out.tier.max(INFO[reason].tier);
                    pending_reason = Some(Deduction {
                        reason,
                        focus,
                        cells: vec![],
                        assumed: vec![],
                        rounds: None,
                        excluded: vec![],
                    });
                    changed = true;
                    break;
                }
            }
            if changed {
                continue;
            }
            for tier in 4..=limits.max_tier.min(7) {
                if tier >= 6 && deep_work >= limits.trial_work {
                    break;
                }
                let total = budget.limit;
                let allowance = match tier {
                    4 => 100_000,
                    5 => 300_000,
                    6 if limits.max_tier >= 7 && limits.trial_work != u64::MAX => {
                        (limits.trial_work - deep_work).div_ceil(2)
                    }
                    _ => limits.trial_work - deep_work,
                };
                let before = budget.used;
                budget.limit = total.min(budget.used.saturating_add(allowance));
                let result = trial(p, &mut d, &mut cache, &mut budget, tier);
                budget.limit = total;
                if tier >= 6 {
                    deep_work = deep_work.saturating_add(budget.used - before);
                }
                match result {
                    Ok(Some(change)) => {
                        exclude(p, &mut d, &change.excluded, &mut budget)?;
                        cache.mark_geometry(change.excluded.iter().map(|&(_, id)| id));
                        out.tier = out.tier.max(INFO[change.reason].tier);
                        if change.cells.is_empty() {
                            pending_reason = Some(change);
                        } else {
                            record(
                                p,
                                &mut d,
                                &mut out,
                                change,
                                &mut budget,
                                &mut previous,
                                &mut cache,
                            )?;
                            pending_reason = None;
                            deep_work = 0;
                        }
                        changed = true;
                        break;
                    }
                    Ok(None) | Err(Stop::Budget) => {
                        if budget.used >= total {
                            return Err(Stop::Budget);
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
            if !changed {
                return Ok(State::Stuck);
            }
        }
    })();
    out.state = match result {
        Ok(s) => s,
        Err(Stop::Budget) => State::Stuck,
        Err(_) => State::Broken,
    };
    let (rects, walls) = rects_and_walls(p, &d);
    out.rects = rects;
    out.walls = walls;
    out.owner = d.owner;
    out.work = budget.used;
    out
}
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub state: State,
    pub tier: u8,
    pub steps: usize,
    pub technique_counts: Vec<usize>,
    pub technique_cells: Vec<usize>,
    pub tier_counts: [usize; 7],
    pub trials: usize,
    pub nested_trials: usize,
    pub work: u64,
    pub max_step_work: u64,
    pub w: usize,
    pub h: usize,
    pub cells: usize,
    pub clues: usize,
    pub unknown: usize,
    pub max_number: usize,
    pub mean_number: f64,
    pub ones: usize,
    pub initial_candidates: usize,
    pub mean_candidates: f64,
    pub numbered_candidates: usize,
    pub candidate_stats_complete: bool,
    pub mean_numbered_candidates: f64,
    pub tier1_cells: usize,
    /// Mean ln((unfinished clues + 1) / (clues with one visible placement + 1)).
    pub obvious_scarcity: f64,
    pub no_obvious_count: usize,
    pub no_obvious_share: f64,
    pub ambiguity_mean: f64,
    pub ambiguity_count: usize,
    pub ambiguity_share: f64,
    pub ambiguity4_count: usize,
    pub ambiguity_max: f64,
    pub visible_reach_mean: f64,
}
pub fn summary(p: &Puzzle, s: &Solved) -> Summary {
    let values: Vec<_> = p
        .numbers()
        .iter()
        .filter_map(|&(_, c)| match c {
            Clue::Number(n) => Some(n as usize),
            _ => None,
        })
        .collect();
    let visibility = crate::visibility::replay(p, &s.steps);
    let mut out = Summary {
        state: s.state,
        tier: s.tier,
        steps: s.steps.len(),
        technique_counts: vec![0; INFO.len()],
        technique_cells: vec![0; INFO.len()],
        tier_counts: [0; 7],
        trials: 0,
        nested_trials: 0,
        work: s.work,
        max_step_work: 0,
        w: p.w(),
        h: p.h(),
        cells: p.len(),
        clues: p.numbers().len(),
        unknown: p.numbers().len() - values.len(),
        max_number: values.iter().copied().max().unwrap_or(0),
        mean_number: values.iter().map(|&v| v as u64).sum::<u64>() as f64
            / values.len().max(1) as f64,
        ones: values.iter().filter(|&&v| v == 1).count(),
        initial_candidates: s.initial_candidates,
        mean_candidates: s.initial_candidates as f64 / p.numbers().len().max(1) as f64,
        numbered_candidates: s.numbered_candidates,
        candidate_stats_complete: s.candidate_stats_complete,
        mean_numbered_candidates: s.numbered_candidates as f64 / values.len().max(1) as f64,
        tier1_cells: 0,
        obvious_scarcity: visibility.obvious_scarcity,
        no_obvious_count: visibility.no_obvious_count,
        no_obvious_share: visibility.no_obvious_share,
        ambiguity_mean: visibility.ambiguity_mean,
        ambiguity_count: visibility.ambiguity_count,
        ambiguity_share: visibility.ambiguity_share,
        ambiguity4_count: visibility.ambiguity4_count,
        ambiguity_max: visibility.ambiguity_max,
        visible_reach_mean: visibility.visible_reach_mean,
    };
    let mut basic = true;
    for step in &s.steps {
        let i = INFO.iter().position(|t| t.id == step.technique).unwrap();
        out.technique_counts[i] += 1;
        out.technique_cells[i] += step.cells.len();
        out.tier_counts[step.tier as usize - 1] += 1;
        out.trials += usize::from(step.tier == 6);
        out.nested_trials += usize::from(step.tier == 7);
        out.max_step_work = out.max_step_work.max(step.work);
        basic &= step.tier == 1;
        if basic {
            out.tier1_cells += step.cells.len();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{count_solutions, puzzlink, solution_owner};
    fn trial_example(tier: u8) -> Deduction {
        let p = puzzlink::parse("shikaku/11/8/gan2m6v-14iai.oai4g6t.g32h6j.g1").unwrap();
        let mut b = Budget {
            limit: 40_000_000,
            used: 0,
        };
        let mut d = initial(&p, &mut b).unwrap();
        let mut rounds = 0;
        basic_rounds(&p, &mut d, &mut b, usize::MAX, &mut rounds).unwrap();
        let r = refresh(&p, &mut d, &mut b).unwrap();
        let expected = legacy_trial(&p, &d, &r, &mut b, tier, None)
            .unwrap()
            .unwrap();
        let mut cache = Incremental::new(&p);
        let mut actual_budget = Budget {
            limit: 40_000_000,
            used: 0,
        };
        cache.refresh(&p, &mut d, &mut actual_budget).unwrap();
        let result = trial(&p, &mut d, &mut cache, &mut actual_budget, tier)
            .unwrap()
            .unwrap();
        assert_eq!(result, expected);
        let count = count_solutions(&p, 2, 5_000_000);
        assert_eq!(count.solutions, 1);
        let owner = solution_owner(&p, &count.first.unwrap()).unwrap();
        assert!(result.cells.iter().all(|&(i, id)| owner[i] == id));
        result
    }
    #[test]
    fn incremental_matches_full_refresh() {
        for line in include_str!("../../testdata/own-extra.tsv").lines() {
            let p = puzzlink::parse(line.split_once('\t').unwrap().1).unwrap();
            let s = solve(&p, &Limits::unlimited());
            assert_eq!(s.state, State::Solved);
            for &(cell, _) in p.numbers() {
                let mut clues = p.clues().to_vec();
                clues[cell] = None;
                let modified = Puzzle::new(p.w(), p.h(), clues).unwrap();
                solve(&modified, &Limits::default());
            }
            for total_work in [1000, 3000, 10_000, 30_000] {
                solve(
                    &p,
                    &Limits {
                        total_work,
                        ..Limits::default()
                    },
                );
            }
        }
    }
    #[test]
    fn trial_forces_cell() {
        let change = trial_example(6);
        assert_eq!(change.reason, TRIAL);
        assert_eq!(change.cells, vec![(21, 1)]);
    }
    #[test]
    fn nested_trial_forces_extra_cells() {
        let change = trial_example(7);
        assert_eq!(change.reason, NESTED_TRIAL);
        assert!(change.cells.contains(&(2, 3)));
        assert!(change.cells.contains(&(84, 4)));
        assert!(!trial_example(6).cells.contains(&(2, 3)));
    }
}
