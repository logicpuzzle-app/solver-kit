//! Connect ordinary white cells without using a cape as a through vertex.
//! Split a one-cell corridor into two ports, or cut the middle edge of a
//! knight corridor. Contract all uncut adjacencies into rooms. A room with
//! a known white or a complete ordinary 2x2 must be reached. If removing
//! all crossings of one gap separates required rooms, every solution uses
//! that gap. Only marks common to all its possible crossings are forced.
//! An explicit extra budget enables the separate escape and route passes.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const INDEX: usize = 37;

struct Components(Vec<usize>);
impl Components {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn root(&self, mut a: usize) -> usize {
        while self.0[a] != a {
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

struct Route {
    rooms: [usize; 2],
    ends: [usize; 2],
    marks: Vec<Mark>,
}
pub(crate) mod escape;
mod routes;
#[derive(Default)]
struct Details {
    internal: Vec<(usize, usize)>,
    ports: Vec<[usize; 2]>,
    core: Vec<Vec<usize>>,
}
struct Map {
    routes: Vec<Route>,
    terminals: Vec<usize>,
    count: usize,
}

fn build(g: &Geometry<'_>, cells: &[u8]) -> Map {
    build_map(g, cells, None)
}

fn build_map(g: &Geometry<'_>, cells: &[u8], mut detail: Option<&mut Details>) -> Map {
    let n = cells.len();
    let w = g.p.w();
    let ordinary = |i: usize| g.p.clues()[i] == Clue::None;
    let live = |i: usize| ordinary(i) && cells[i] != BLACK;
    let mut split = vec![None; n];
    let mut cuts = BTreeSet::new();
    let mut middle = vec![false; n];
    let mut routes = vec![];
    // Process cape pairs before gaps that use a fixed black endpoint.
    // A fixed black may lie on either side of a cape in row-major order.
    let mut pairs = vec![];
    for &cape in &g.circles {
        let x = cape % w;
        let y = cape / w;
        for row in y.saturating_sub(2)..=(y + 2).min(g.p.h() - 1) {
            for col in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                if x.abs_diff(col).max(y.abs_diff(row)) != 2 {
                    continue;
                }
                let other = row * w + col;
                if !ordinary(other) && cape < other {
                    pairs.push((false, cape, other));
                } else if ordinary(other)
                    && cells[other] == BLACK
                    && x.abs_diff(col).min(y.abs_diff(row)) <= 1
                {
                    // A diagonal turn on the black side need not use the cape.
                    pairs.push((true, cape.min(other), cape.max(other)));
                }
            }
        }
    }
    pairs.sort_unstable();
    for (has_black, a, b) in pairs {
        let dx = (b % w) as isize - (a % w) as isize;
        let dy = (b / w - a / w) as isize;
        let sx = a % w + b % w;
        let sy = a / w + b / w;
        let p = sx / 2 + sy / 2 * w;
        let q = sx.div_ceil(2) + sy.div_ceil(2) * w;
        if !ordinary(p) || !ordinary(q) {
            continue;
        }
        if has_black
            && (!live(p) || !live(q) || (p == q && cuts.iter().any(|&(u, v)| u == p || v == p)))
        {
            continue;
        }
        if p == q {
            // Coincident separators are left as one permissive cut.
            if split[p].is_some() {
                continue;
            }
            split[p] = Some((dx, dy));
        } else {
            cuts.insert((p, q));
        }
        middle[p] = true;
        middle[q] = true;
        let sides = if p == q { [p, p + n] } else { [p, q] };
        if has_black {
            let cape = if ordinary(a) { b } else { a };
            // Both straight and bent crossings use this same white exit.
            let exit = if g.neighbours[cape].contains(&Some(p)) {
                p
            } else {
                q
            };
            let k = g.circles.binary_search(&cape).unwrap();
            let Some(ray) = g.rays[k].iter().find(|ray| ray.contains(&(exit, WHITE))) else {
                continue;
            };
            if !compatible(cells, ray) {
                continue;
            }
            let mut add = |path: &[usize]| {
                if !path.iter().all(|&i| live(i) && !ray.contains(&(i, BLACK))) {
                    return;
                }
                let mut marks = ray.clone();
                marks.extend(path.iter().map(|&i| (i, WHITE)));
                marks.sort_unstable();
                marks.dedup();
                routes.push(Route {
                    rooms: sides,
                    ends: [a, b],
                    marks,
                });
            };
            if p == q {
                let d = if dx == 0 { 1 } else { 0 };
                if let (Some(i), Some(j)) = (g.neighbours[p][d], g.neighbours[p][d + 2]) {
                    add(&[i, j]);
                }
            } else {
                let far = if exit == p { q } else { p };
                // The far cell touches the fixed black. Its other lateral
                // neighbour is black from the cape's chosen exit.
                let d = g.neighbours[exit]
                    .iter()
                    .position(|&v| v == Some(far))
                    .unwrap();
                if let Some(end) = g.neighbours[far][d] {
                    for i in g.neighbours[exit].into_iter().flatten() {
                        if i != far && i != cape {
                            add(&[i, far, end]);
                        }
                    }
                }
            }
            continue;
        }
        // Cape pairs still permit both axes through a diagonal gap.
        for dir in [0, 3] {
            let (Some(before), Some(after)) = (g.neighbours[p][dir], g.neighbours[q][dir ^ 2])
            else {
                continue;
            };
            if p != q && g.neighbours[p][dir ^ 2] != Some(q) {
                continue;
            }
            if ![before, p, q, after].into_iter().all(live) {
                continue;
            }
            let mut marks = vec![(before, WHITE), (p, WHITE), (after, WHITE)];
            if p != q {
                marks.push((q, WHITE));
            }
            for i in [a, b] {
                for j in g.neighbours[i].into_iter().flatten() {
                    if !marks.contains(&(j, WHITE)) {
                        marks.push((j, BLACK));
                    }
                }
            }
            marks.sort_unstable();
            marks.dedup();
            if compatible(cells, &marks) {
                routes.push(Route {
                    rooms: sides,
                    ends: [a, b],
                    marks,
                });
            }
        }
    }
    // If a knight link meets a split cell, retain that link uncut.
    // This can only add possible connections, never require an extra gate.
    cuts.retain(|&(a, b)| split[a].is_none() && split[b].is_none());
    routes.retain(|r| r.rooms[1] >= n || cuts.contains(&(r.rooms[0], r.rooms[1])));
    let port = |i: usize, j: usize| {
        if let Some((dx, dy)) = split[i] {
            let cross = dx * ((j / w) as isize - (i / w) as isize)
                - dy * ((j % w) as isize - (i % w) as isize);
            if cross > 0 {
                return i + n;
            }
        }
        i
    };
    let mut regions = Components::new(2 * n);
    for i in (0..n).filter(|&i| live(i)) {
        for j in g.neighbours[i].into_iter().flatten() {
            if i < j && live(j) && !cuts.contains(&(i, j)) {
                let edge = (port(i, j), port(j, i));
                regions.join(edge.0, edge.1);
                if let Some(d) = detail.as_mut() {
                    d.internal.push(edge);
                }
            }
        }
    }
    // Ignore rooms that have neither a crossing nor a required cell.
    let mut ids = BTreeMap::new();
    let mut id = |i| {
        let len = ids.len();
        *ids.entry(regions.root(i)).or_insert(len)
    };
    for r in &mut routes {
        let ports = r.rooms;
        r.rooms = ports.map(&mut id);
        if let Some(d) = detail.as_mut().filter(|_| r.rooms[0] != r.rooms[1]) {
            d.ports.push(ports);
        }
    }
    routes.retain(|r| r.rooms[0] != r.rooms[1]);
    let core = |i: usize| live(i) && !middle[i];
    let mut terminals = BTreeSet::new();

    for (i, &cell) in cells.iter().enumerate() {
        if core(i) && cell == WHITE {
            terminals.insert(id(i));
        }
    }
    for sq in &g.squares {
        if sq.iter().copied().all(core) {
            terminals.insert(id(sq[0]));
        }
    }
    if let Some(d) = detail {
        d.core.resize_with(ids.len(), Vec::new);
        for i in (0..n).filter(|&i| core(i)) {
            if let Some(&v) = ids.get(&regions.root(i)) {
                d.core[v].push(i);
            }
        }
    }
    Map {
        count: ids.len(),
        routes,
        terminals: terminals.into_iter().collect(),
    }
}

fn connected(map: &Map, skip: &[usize]) -> bool {
    let mut seen = vec![false; map.count];
    seen[map.terminals[0]] = true;
    loop {
        let mut changed = false;
        for r in &map.routes {
            let [a, b] = r.rooms;
            if r.ends != skip && seen[a] != seen[b] {
                seen[a] = true;
                seen[b] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    map.terminals.iter().all(|&i| seen[i])
}

// A board change always restarts at tier 1 and replaces this candidate
// before tier 5. Reuse the tier 3 graph only while the board is unchanged.
pub(crate) struct Deferred {
    marks: Vec<Mark>,
    ends: [usize; 2],
}
impl Deferred {
    pub(crate) fn emit(self, cells: &mut [u8]) -> Result<Option<Step>, ()> {
        let mut ctx = Context::new(cells, INDEX + 1);
        ctx.emit(&self.marks, &self.ends)?;
        Ok(ctx.step)
    }
}

pub(crate) fn apply(
    g: &Geometry<'_>,
    cells: &mut [u8],
    pending: &mut Option<Deferred>,
) -> Result<Option<Step>, ()> {
    *pending = None;
    let map = build(g, cells);
    if map.terminals.len() < 2 || !connected(&map, &[]) {
        return Ok(None);
    }
    for r in &map.routes {
        if connected(&map, &r.ends) {
            continue;
        }
        let choices: Vec<_> = map
            .routes
            .iter()
            .filter(|v| v.ends == r.ends)
            .map(|v| &v.marks)
            .collect();
        let marks = common(&choices);
        let [a, b] = r.ends;
        let w = g.p.w();
        let diagonal = (a % w).abs_diff(b % w) == 2 && (a / w).abs_diff(b / w) == 2;
        if diagonal {
            if pending.is_none() && marks.iter().any(|&(i, _)| cells[i] == OPEN) {
                *pending = Some(Deferred {
                    marks,
                    ends: r.ends,
                });
            }
            continue;
        }
        let mut ctx = Context::new(cells, INDEX);
        if ctx.emit(&marks, &r.ends)? {
            return Ok(ctx.step);
        }
    }
    Ok(None)
}

#[test]
fn required_gates_respect_four_by_four_solutions() {
    use crate::{check_solution, Puzzle};
    let blank = Puzzle::new(4, 4, vec![Clue::None; 16]).unwrap();
    let grid = Geometry::new(&blank);
    let mut tested = 0;
    for bits in 1u32..65536 {
        let black: Vec<_> = (0..16).map(|i| bits & (1 << i) != 0).collect();
        let clues = (0..16)
            .map(|i| {
                if !black[i]
                    && grid.neighbours[i]
                        .iter()
                        .flatten()
                        .filter(|&&j| !black[j])
                        .count()
                        == 1
                {
                    Clue::Unknown
                } else {
                    Clue::None
                }
            })
            .collect();
        let p = Puzzle::new(4, 4, clues).unwrap();
        if check_solution(&p, &black).is_err() {
            continue;
        }

        let g = Geometry::new(&p);
        for mask in [
            0usize,
            0x5555,
            0xaaaa,
            0x3333,
            0xcccc,
            0xf0f0,
            0x0f0f,
            0xaaaa & bits as usize,
            bits as usize,
        ] {
            let mut cells: Vec<_> = (0..16)
                .map(|i| {
                    if p.clues()[i] != Clue::None {
                        WHITE
                    } else if mask & (1 << i) == 0 {
                        OPEN
                    } else if black[i] {
                        BLACK
                    } else {
                        WHITE
                    }
                })
                .collect();
            escape::tests::check_partial(&g, &cells, &black);
            let mut pending = None;
            let result = apply(&g, &mut cells, &mut pending)
                .unwrap()
                .or_else(|| pending.and_then(|d| d.emit(&mut cells).unwrap()));
            if let Some(step) = result {
                tested += 1;
                assert!(
                    step.black.iter().all(|&i| black[i]) && step.white.iter().all(|&i| !black[i]),
                    "{bits:016b} {mask:016b} {step:?}"
                );
            }
        }
    }
    assert!(tested > 0);
}

#[test]
fn mixed_gaps_keep_turns_and_only_constrain_the_cape() {
    // The opposite endpoint may be above or below the cape.
    for (w, h, a, b, n) in [(3, 3, 0, 8, 0), (3, 4, 3, 8, 2), (3, 3, 3, 5, 1)] {
        for (cape, black) in [(a, b), (b, a)] {
            let mut clues = vec![Clue::None; w * h];
            clues[cape] = Clue::Unknown;
            let p = crate::Puzzle::new(w, h, clues).unwrap();
            let g = Geometry::new(&p);
            let mut cells = vec![OPEN; w * h];
            cells[cape] = WHITE;
            assert!(build(&g, &cells).routes.is_empty());
            cells[black] = BLACK;

            let map = build(&g, &cells);
            assert_eq!(map.routes.len(), n, "{cape} {black}");
            for r in &map.routes {
                for &(i, c) in &r.marks {
                    if c == BLACK {
                        assert!(g.neighbours[cape].contains(&Some(i)));
                    }
                }
            }
            if n > 0 {
                let exit = if w * h == 9 || cape == 3 { 4 } else { 7 };
                assert!(map.routes.iter().all(|r| r.marks.contains(&(exit, WHITE))));
                cells[exit] = BLACK;
                assert!(build(&g, &cells)
                    .routes
                    .iter()
                    .all(|r| !r.ends.contains(&black)));
            }
        }
    }
}

#[test]
fn mixed_numbered_exit_and_diagonal_cape_pair() {
    use crate::Puzzle;
    let mut clues = vec![Clue::None; 9];
    clues[0] = Clue::Unknown;
    clues[8] = Clue::Unknown;
    let p = Puzzle::new(3, 3, clues).unwrap();
    let mut cells = vec![OPEN; 9];
    cells[0] = WHITE;
    cells[8] = WHITE;
    assert_eq!(build(&Geometry::new(&p), &cells).routes.len(), 2);
    for n in [2, 3] {
        let mut clues = vec![Clue::None; 12];
        clues[3] = Clue::Number(n);
        let p = Puzzle::new(3, 4, clues).unwrap();
        let mut cells = vec![OPEN; 12];
        cells[3] = WHITE;
        cells[8] = BLACK;
        let map = build(&Geometry::new(&p), &cells);
        assert_eq!(map.routes.len(), if n == 2 { 1 } else { 2 });
        for route in map.routes {
            assert!(route.marks.contains(&(4, WHITE)));
            assert!(route
                .marks
                .contains(&(5, if n == 2 { BLACK } else { WHITE })));
        }
    }
}

#[test]
fn diagonal_waits_for_local_reads_and_respects_tier_limits() {
    use crate::{gates, Limits};
    // Synthetic partial puzzles. The second one admits a short trial.
    for (code, light) in [
        ("nurimisaki/6/6/m.g.q.s.", false),
        ("nurimisaki/6/6/m.q.s.h", true),
    ] {
        let p = crate::puzzlink::parse(code).unwrap();
        for max_tier in [4, 5, 6] {
            let s = gates::solve(
                &p,
                &Limits {
                    max_tier,
                    ..Limits::default()
                },
                false,
            );
            let gate = s.steps.iter().find(|s| s.technique == "diagonal_gate");
            let expected = max_tier == 5 || (max_tier == 6 && !light);
            assert_eq!(gate.is_some(), expected);
            assert!(s.steps.iter().all(|s| s.tier <= max_tier));
            if max_tier == 6 && light {
                assert!(s.steps.iter().any(|s| s.technique == "trial"));
            }
            if let Some(step) = gate {
                assert_eq!(step.work > 0, max_tier == 6);
            }
            assert_eq!(
                gates::summary(&p, &s).technique_counts[INDEX + 1],
                usize::from(expected)
            );
        }
    }
    assert_eq!(gates::techniques()[INDEX].id, "required_gate");
    assert_eq!(gates::techniques()[INDEX + 1].id, "diagonal_gate");
    assert_eq!(crate::technique_stars("required_gate"), Some(2));
    assert_eq!(crate::technique_stars("diagonal_gate"), Some(4));
}
