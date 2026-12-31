use crate::{board::shape, check_solution, Puzzle};
use serde::Serialize;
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
    pub black: Vec<usize>,
    pub white: Vec<usize>,
    pub focus: Vec<usize>,
    pub rooms: Vec<usize>,
    pub assumed: Vec<(usize, bool)>,
    pub rounds: Option<u8>,
    pub chain: Vec<(usize, bool)>,
    pub work: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Solved {
    pub state: State,
    pub steps: Vec<Step>,
    pub black: Vec<Option<bool>>,
    pub tier: u8,
    pub work: u64,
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
            trial_work: 10_000_000,
            total_work: 40_000_000,
        }
    }
}
impl Limits {
    /// No allowance at all, for a board the default one leaves unfinished:
    /// the solver stops only when no technique applies.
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
pub(crate) const ROOM_FULL: usize = 0;
pub(crate) const ROOM_EXACT: usize = 1;
pub(crate) const SQUARE: usize = 2;
pub(crate) const REACH: usize = 3;
pub(crate) const ROOM_COMMON: usize = 4;
pub(crate) const SAME_SHAPE: usize = 5;
pub(crate) const NEIGHBOUR: usize = 6;
pub(crate) const BLACK_CUT: usize = 7;
pub(crate) const SHAPE_EXIT: usize = 8;
pub(crate) const ROOM_PARTITION: usize = 9;
pub(crate) const READ_SQUARE: usize = 10;
pub(crate) const READ_CONNECT: usize = 11;
pub(crate) const READ_ROOM: usize = 12;
pub(crate) const READ_SHAPE: usize = 13;
pub(crate) const SQUARE_PAIR: usize = 14;
pub(crate) const ROOM_PAIR: usize = 15;
pub(crate) const SHORT_READ: usize = 16;
pub(crate) const TRIAL: usize = 17;
pub(crate) const NESTED_TRIAL: usize = 18;
static INFO: &[TechniqueInfo] = &[
    info!(
        "room_full",
        1, "部屋の残り", "Room full", "黒が4マスなら残りは白。", "Four black cells fill the room."
    ),
    info!(
        "room_exact",
        1,
        "残り4マス",
        "Room exact",
        "黒にできる残りが4マスなら全部黒。",
        "Only four available cells remain."
    ),
    info!(
        "square",
        1, "2×2", "Square", "黒3マスの2×2の残りは白。", "Prevent a black square."
    ),
    info!(
        "reach",
        1,
        "部屋の届く範囲",
        "Room reach",
        "黒から3辺以内で届かないマスは白。",
        "Cells beyond three edges of a black cell are white."
    ),
    info!(
        "room_common",
        2,
        "置き方の共通部分",
        "Room common",
        "成り立つ全テトロミノの共通色を決める。",
        "Take colors common to every placement."
    ),
    info!(
        "same_shape",
        2,
        "同じ形",
        "Same shape",
        "同じ形で確定黒に接する置き方を除く。",
        "Reject equal touching shapes."
    ),
    info!(
        "neighbour",
        3,
        "部屋の出口",
        "Room exit",
        "ほかの部屋に接続できない置き方を除く。",
        "Reject placements with no potential exit."
    ),
    info!(
        "black_cut",
        3,
        "黒のつなぎ目",
        "Black connectivity",
        "全室に届く黒の経路に必要なマスを決める。",
        "Require paths connecting all rooms."
    ),
    info!(
        "shape_exit",
        3,
        "異形の出口",
        "Compatible exit",
        "異なる形で接続できる隣室がない置き方を除く。",
        "Reject placements without a compatible contact."
    ),
    info!(
        "room_partition",
        3,
        "分かれた部屋群",
        "Room partition",
        "部屋を除くと離れるすべての部屋群に接続できる置き方を残す。",
        "Require contacts to every group separated by a room."
    ),
    info!(
        "read_square",
        4,
        "2×2の矛盾",
        "Square contradiction",
        "仮の色で黒の2×2ができる。",
        "An assumed color creates a black square."
    ),
    info!(
        "read_connect",
        4,
        "接続の矛盾",
        "Connectivity contradiction",
        "仮の色で黒の接続が不可能になる。",
        "An assumed color prevents connectivity."
    ),
    info!(
        "read_room",
        4,
        "部屋の矛盾",
        "Room contradiction",
        "仮の色で部屋の置き方がなくなる。",
        "An assumed color removes every room placement."
    ),
    info!(
        "read_shape",
        4,
        "同形の矛盾",
        "Shape contradiction",
        "仮の色で同形が接するため置き方がなくなる。",
        "An assumption forces incompatible touching shapes."
    ),
    info!(
        "square_pair",
        5,
        "境界の2×2",
        "Boundary square",
        "隣室と組み合わせると必ず黒の2×2を作る置き方を除く。",
        "Reject placements that inevitably create a black square across a border."
    ),
    info!(
        "room_pair",
        5,
        "部屋の組",
        "Room pair",
        "隣り合う部屋で両立する置き方だけを残す。",
        "Require compatible neighboring placements."
    ),
    info!(
        "short_read",
        5,
        "短い読み",
        "Short read",
        "仮の色で基本の確定を3巡以内進めると矛盾する。",
        "An assumption leads to contradiction within three rounds."
    ),
    info!(
        "trial",
        6,
        "仮置き",
        "Trial",
        "両色の仮置きで矛盾または共通色を探す。",
        "Try both colors and propagate."
    ),
    info!(
        "nested_trial",
        7,
        "入れ子の仮置き",
        "Nested trial",
        "仮置きの中でも仮置きする。",
        "Try a second assumption."
    ),
];
pub fn techniques() -> &'static [TechniqueInfo] {
    INFO
}
type Cells = Vec<Option<bool>>;
#[derive(Clone)]
struct Placement {
    a: [usize; 4],
    shape: u8,
    exit: Vec<usize>,
    squares: Vec<[usize; 4]>,
}
struct Geometry<'a> {
    p: &'a Puzzle,
    placements: Vec<Vec<Placement>>,
    pairs: Vec<(usize, usize)>,
}
impl<'a> Geometry<'a> {
    fn new(p: &'a Puzzle) -> Self {
        let mut placements = vec![];
        for (r, room) in p.rooms.iter().enumerate() {
            let mut out = vec![];
            for &start in room {
                let mut sets = vec![vec![start]];
                for _ in 1..4 {
                    let mut next = vec![];
                    for a in sets {
                        for &i in &a {
                            for &j in &p.room_adj[i] {
                                if j > start && p.room_ids[j] == r && !a.contains(&j) {
                                    let mut b = a.clone();
                                    b.push(j);
                                    b.sort_unstable();
                                    next.push(b);
                                }
                            }
                        }
                    }
                    next.sort_unstable();
                    next.dedup();
                    sets = next;
                }
                for a in sets {
                    // A 2x2 block is no piece. Its first cell is not the last of a row: on a board
                    // two cells wide the same numbers would be an S piece running over the row end.
                    if a[0] % p.w() + 1 < p.w()
                        && a[1] == a[0] + 1
                        && a[2] == a[0] + p.w()
                        && a[3] == a[2] + 1
                    {
                        continue;
                    }
                    let mut exit: Vec<_> = a
                        .iter()
                        .flat_map(|&i| p.adj[i].iter().copied())
                        .filter(|&i| p.room_ids[i] != r)
                        .collect();
                    exit.sort_unstable();
                    exit.dedup();
                    let mut squares: Vec<_> = a
                        .iter()
                        .flat_map(|&i| p.squares_at[i].iter().copied())
                        .filter(|s| {
                            s.iter().any(|i| a.contains(i))
                                && s.iter().all(|&i| p.room_ids[i] != r || a.contains(&i))
                        })
                        .collect();
                    squares.sort_unstable();
                    squares.dedup();
                    out.push(Placement {
                        shape: shape(p, &a),
                        a: a.try_into().unwrap(),
                        exit,
                        squares,
                    });
                }
            }
            placements.push(out);
        }
        let mut pairs = vec![];
        for i in 0..p.len() {
            for &j in &p.adj[i] {
                let (a, b) = (p.room_ids[i], p.room_ids[j]);
                if a < b {
                    pairs.push((a, b));
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        Self {
            p,
            placements,
            pairs,
        }
    }
}
type Deduction = Option<(usize, Cells, Vec<usize>)>;
fn set(c: &mut Cells, i: usize, b: bool) -> Result<(), usize> {
    if c[i].is_some_and(|v| v != b) {
        return Err(ROOM_FULL);
    }
    c[i] = Some(b);
    Ok(())
}
fn common(g: &Geometry, c: &Cells, r: usize, d: &[&Placement]) -> Result<Cells, usize> {
    if d.is_empty() {
        return Err(ROOM_COMMON);
    }
    let mut counts = vec![0; c.len()];
    for placement in d {
        for &i in &placement.a {
            counts[i] += 1;
        }
    }
    let mut next = c.clone();
    for &i in &g.p.rooms[r] {
        if c[i].is_none() {
            if counts[i] == d.len() {
                next[i] = Some(true);
            } else if counts[i] == 0 {
                next[i] = Some(false);
            }
        }
    }
    Ok(next)
}
fn connected(p: &Puzzle, c: &Cells, omit: Option<usize>) -> bool {
    let mut seen = vec![false; p.len()];
    let mut rooms = vec![false; p.rooms.len()];
    let forced = c.iter().filter(|&&b| b == Some(true)).count();
    for start in 0..p.len() {
        if seen[start] || c[start] == Some(false) || omit == Some(start) {
            continue;
        }
        rooms.fill(false);
        let mut stack = vec![start];
        seen[start] = true;
        let mut blacks = 0;
        while let Some(i) = stack.pop() {
            rooms[p.room_ids[i]] = true;
            blacks += usize::from(c[i] == Some(true));
            for &j in &p.adj[i] {
                if !seen[j] && c[j] != Some(false) && omit != Some(j) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if blacks == forced && rooms.iter().all(|&v| v) {
            return true;
        }
    }
    false
}
fn local_cut(p: &Puzzle, c: &Cells, i: usize) -> bool {
    let (x, y) = (i % p.w(), i / p.w());
    let Some(&start) = p.adj[i].iter().find(|&&j| c[j] != Some(false)) else {
        return false;
    };
    let mut seen = vec![start];
    let mut k = 0;
    while k < seen.len() {
        let a = seen[k];
        k += 1;
        for &j in &p.adj[a] {
            if j != i
                && c[j] != Some(false)
                && (j % p.w()).abs_diff(x) <= 1
                && (j / p.w()).abs_diff(y) <= 1
                && !seen.contains(&j)
            {
                seen.push(j);
            }
        }
    }
    p.adj[i]
        .iter()
        .any(|&j| c[j] != Some(false) && !seen.contains(&j))
}
fn deduct(g: &Geometry, c: &Cells, tier: u8, work: &mut u64, cap: u64) -> Result<Deduction, usize> {
    let p = g.p;
    *work += p.len() as u64;
    if *work > cap {
        return Ok(None);
    }
    if let Some(step) = room_full::apply(p, c)? {
        return Ok(Some(step));
    }
    if let Some(step) = room_exact::apply(p, c)? {
        return Ok(Some(step));
    }
    if let Some(step) = square::apply(p, c)? {
        return Ok(Some(step));
    }
    if let Some(step) = reach::apply(p, c)? {
        return Ok(Some(step));
    }
    if tier < 2 {
        return Ok(None);
    }
    let (step, mut domains) = room_common::apply(g, c, work, cap)?;
    if step.is_some() || domains.is_empty() {
        return Ok(step);
    }
    if let Some(step) = same_shape::apply(g, c, &mut domains)? {
        return Ok(Some(step));
    }
    if tier < 3 {
        return Ok(None);
    }
    if let Some(step) = neighbour::apply(g, c, &mut domains)? {
        return Ok(Some(step));
    }
    if let Some(step) = black_cut::apply(g, c, work, cap)? {
        return Ok(Some(step));
    }
    if let Some(step) = contacts::apply(g, c, &domains, work, cap)? {
        return Ok(Some(step));
    }
    if tier < 5 {
        return Ok(None);
    }
    if let Some(step) = square_pair::apply(g, c, &mut domains, work, cap)? {
        return Ok(Some(step));
    }
    room_pair::apply(g, c, &mut domains, work, cap)
}
pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    let g = Geometry::new(p);
    let mut black = vec![None; p.len()];
    let mut steps = vec![];
    let mut work = 0;
    let mut highest = 0;
    let state = 'outer: loop {
        if black.iter().all(Option::is_some) {
            break if check_solution(p, &black.iter().map(|b| b.unwrap()).collect::<Vec<_>>())
                .is_ok()
            {
                State::Solved
            } else {
                State::Broken
            };
        }
        let before = work;
        let mut found = None;
        let mut trial_start = None;
        for tier in 1..=limits.max_tier.min(7) {
            if tier == 2 || tier == 3 {
                continue;
            }
            if work >= limits.total_work {
                break;
            }

            let result = if tier == 4 {
                let cap = limits.total_work.min(work.saturating_add(100_000));
                short_read::short_read(&g, &black, &mut work, cap, 1).map(|v| {
                    v.map(|(i, c, a, rounds, chain, focus)| {
                        (i, c, vec![], a, Some(rounds), chain, focus)
                    })
                })
            } else if tier <= 5 {
                let direct = deduct(
                    &g,
                    &black,
                    if tier == 1 {
                        limits.max_tier.min(3)
                    } else {
                        tier
                    },
                    &mut work,
                    limits.total_work,
                );
                if tier == 5 && matches!(direct, Ok(None)) {
                    let cap = limits.total_work.min(work.saturating_add(300_000));
                    short_read::short_read(&g, &black, &mut work, cap, 3).map(|v| {
                        v.map(|(i, c, a, rounds, chain, focus)| {
                            (i, c, vec![], a, Some(rounds), chain, focus)
                        })
                    })
                } else {
                    direct.map(|v| v.map(|(i, c, r)| (i, c, r, vec![], None, vec![], vec![])))
                }
            } else {
                if limits.trial_work == 0 {
                    break;
                }
                let cap = limits.total_work.min(
                    trial_start
                        .get_or_insert(work)
                        .saturating_add(limits.trial_work),
                );
                trial::trial(&g, &black, tier - 5, None, &mut work, cap).map(|v| {
                    v.map(|(c, a)| {
                        (
                            if tier == 6 { TRIAL } else { NESTED_TRIAL },
                            c,
                            vec![],
                            a,
                            None,
                            vec![],
                            vec![],
                        )
                    })
                })
            };
            match result {
                Err(_) => break 'outer State::Broken,
                Ok(Some(v)) => {
                    found = Some(v);
                    break;
                }
                Ok(None) => {}
            }
        }
        let Some((index, next, mut rooms, assumed, rounds, chain, focus)) = found else {
            break State::Stuck;
        };
        let mut step = Step {
            technique: INFO[index].id,
            tier: INFO[index].tier,
            black: vec![],
            white: vec![],
            focus: vec![],
            rooms: vec![],
            assumed,
            rounds,
            chain,
            work: work - before,
        };
        for i in 0..p.len() {
            if black[i] != next[i] {
                if next[i] == Some(true) {
                    step.black.push(i)
                } else {
                    step.white.push(i)
                }
                rooms.push(p.room_ids[i]);
            }
        }
        rooms.sort_unstable();
        rooms.dedup();
        step.focus = rooms
            .iter()
            .flat_map(|&r| p.rooms[r].iter().copied())
            .collect();
        if step.rounds.is_some() {
            step.focus = focus;
            step.focus.extend(step.chain.iter().map(|&(i, _)| i));
            step.focus.sort_unstable();
            step.focus.dedup();
        }
        step.rooms = rooms;
        highest = highest.max(step.tier);
        steps.push(step);
        black = next;
    };
    Solved {
        state,
        steps,
        black,
        tier: highest,
        work,
    }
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
    pub rooms: usize,
    pub min_room: usize,
    pub max_room: usize,
    pub mean_room: f64,
    pub rooms4: usize,
    pub rooms5_6: usize,
    pub tier1_cells: usize,
    pub read_rounds: [usize; 3],
}
pub fn summary(p: &Puzzle, s: &Solved) -> Summary {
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
        rooms: p.rooms.len(),
        min_room: p.rooms.iter().map(Vec::len).min().unwrap(),
        max_room: p.rooms.iter().map(Vec::len).max().unwrap(),
        mean_room: p.len() as f64 / p.rooms.len() as f64,
        rooms4: p.rooms.iter().filter(|r| r.len() == 4).count(),
        rooms5_6: p
            .rooms
            .iter()
            .filter(|r| (5..=6).contains(&r.len()))
            .count(),
        tier1_cells: 0,
        read_rounds: [0; 3],
    };
    let mut basic = true;
    for step in &s.steps {
        let i = INFO.iter().position(|t| t.id == step.technique).unwrap();
        let n = step.black.len() + step.white.len();
        out.technique_counts[i] += 1;
        out.technique_cells[i] += n;
        out.tier_counts[step.tier as usize - 1] += 1;
        out.max_step_work = out.max_step_work.max(step.work);
        out.trials += usize::from(step.tier == 6);
        out.nested_trials += usize::from(step.tier == 7);
        if let Some(rounds) = step.rounds {
            out.read_rounds[usize::from(rounds.saturating_sub(1).min(2))] += 1;
        }
        basic &= step.tier == 1;
        if basic {
            out.tier1_cells += n;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzlink;

    #[test]
    fn read_square_conflict() {
        let p = puzzlink::parse("lits/2/3/00").unwrap();
        let g = Geometry::new(&p);
        let cells = vec![Some(true), Some(true), Some(true), None, Some(false), None];
        let mut work = 0;
        let (index, next, assumed, _, _, _) =
            short_read::short_read(&g, &cells, &mut work, 100_000, 1)
                .unwrap()
                .unwrap();
        assert_eq!(INFO[index].id, "read_square");
        assert_eq!(assumed, vec![(3, true)]);
        assert_eq!(next[3], Some(false));
    }

    #[test]
    fn nested_assumption() {
        let p = puzzlink::parse("lits/4/1/0").unwrap();
        let g = Geometry::new(&p);
        let mut work = 0;
        let (next, assumed) = trial::trial(&g, &vec![None; 4], 2, None, &mut work, 100_000)
            .unwrap()
            .unwrap();
        assert_eq!(assumed, vec![(0, false)]);
        assert_eq!(next[0], Some(true));
    }
}
