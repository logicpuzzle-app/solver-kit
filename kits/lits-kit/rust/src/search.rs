use crate::{board::shape, check_solution, Puzzle};
use std::collections::BTreeSet;
#[derive(Debug, Clone)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<bool>>,
    pub exhausted: bool,
    pub nodes: u64,
}
#[derive(Clone)]
struct Placement {
    cells: Vec<usize>,
    shape: u8,
    squares: Vec<[usize; 4]>,
    exit: Vec<usize>,
}
fn enumerate(p: &Puzzle, r: usize) -> Vec<Placement> {
    let mut sets: BTreeSet<Vec<usize>> = p.rooms[r].iter().map(|&i| vec![i]).collect();
    for _ in 1..4 {
        let mut next = BTreeSet::new();
        for a in sets {
            for &i in &a {
                for &j in &p.room_adj[i] {
                    if p.room_ids[j] == r && !a.contains(&j) {
                        let mut b = a.clone();
                        b.push(j);
                        b.sort_unstable();
                        next.insert(b);
                    }
                }
            }
        }
        sets = next;
    }
    sets.into_iter()
        .filter_map(|cells| {
            let mut squares: Vec<_> = cells
                .iter()
                .flat_map(|&i| p.squares_at[i].iter().copied())
                .filter(|s| {
                    s.iter().any(|i| cells.contains(i))
                        && s.iter().all(|&i| p.room_ids[i] != r || cells.contains(&i))
                })
                .collect();
            squares.sort_unstable();
            squares.dedup();
            if squares.iter().any(|s| s.iter().all(|i| cells.contains(i))) {
                return None;
            }
            let exit = cells
                .iter()
                .flat_map(|&i| p.adj[i].iter().copied())
                .filter(|&i| p.room_ids[i] != r)
                .collect();
            Some(Placement {
                shape: shape(p, &cells),
                cells,
                squares,
                exit,
            })
        })
        .collect()
}
pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let mut c = Count {
        solutions: 0,
        first: None,
        exhausted: false,
        nodes: 0,
    };
    if max == 0 {
        return c;
    }
    if node_limit == 0 {
        c.exhausted = true;
        return c;
    }
    let placements: Vec<_> = (0..p.rooms.len()).map(|r| enumerate(p, r)).collect();
    let domains = placements.iter().map(|a| (0..a.len()).collect()).collect();
    let mut pairs = vec![];
    for i in 0..p.len() {
        for &j in &p.adj[i] {
            let (r, s) = (p.room_ids[i], p.room_ids[j]);
            if r < s {
                pairs.push((r, s));
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    let mut placements_at = vec![vec![]; p.len()];
    for room in &placements {
        for (a, placement) in room.iter().enumerate() {
            for &i in &placement.cells {
                placements_at[i].push(a);
            }
        }
    }
    let links: Vec<_> = pairs
        .into_iter()
        .map(|(r, s)| {
            // Only pairs near each other can conflict or connect. Store sparse
            // incompatibilities and contacts instead of the dense Cartesian product.
            let mut forbidden = vec![vec![]; placements[r].len()];
            let mut back = vec![vec![]; placements[s].len()];
            let mut touches = vec![vec![]; placements[r].len()];
            let mut reverse = vec![vec![]; placements[s].len()];
            for (i, a) in placements[r].iter().enumerate() {
                let relevant = a
                    .exit
                    .iter()
                    .copied()
                    .chain(a.squares.iter().flatten().copied())
                    .filter(|&k| p.room_ids[k] == s);
                let mut nearby: Vec<_> = relevant
                    .flat_map(|k| placements_at[k].iter().copied())
                    .collect();
                nearby.sort_unstable();
                nearby.dedup();
                for j in nearby {
                    let b = &placements[s][j];
                    let touch = a.exit.iter().any(|k| b.cells.contains(k));
                    let square = a.squares.iter().any(|sq| {
                        sq.iter()
                            .all(|k| a.cells.contains(k) || b.cells.contains(k))
                    });
                    if (touch && a.shape == b.shape) || square {
                        forbidden[i].push(j);
                        back[j].push(i);
                    } else if touch {
                        touches[i].push(j);
                        reverse[j].push(i);
                    }
                }
            }
            Link {
                r,
                s,
                forbidden,
                back,
                touches,
                reverse,
            }
        })
        .collect();
    dfs(p, &placements, &links, domains, max, node_limit, &mut c);
    c
}
struct Link {
    r: usize,
    s: usize,
    forbidden: Vec<Vec<usize>>,
    back: Vec<Vec<usize>>,
    touches: Vec<Vec<usize>>,
    reverse: Vec<Vec<usize>>,
}
fn compatible(forbidden: &[usize], domain: &[usize]) -> bool {
    domain.len() > forbidden.len() || domain.iter().any(|i| forbidden.binary_search(i).is_err())
}
fn intersects(a: &[usize], b: &[usize]) -> bool {
    let (a, b) = if a.len() < b.len() { (a, b) } else { (b, a) };
    a.iter().any(|i| b.binary_search(i).is_ok())
}
// DFS low links find the mandatory edges of the possible room graph.
fn bridges(graph: &[Vec<usize>]) -> Option<Vec<(usize, usize)>> {
    struct Walk<'a> {
        graph: &'a [Vec<usize>],
        order: Vec<usize>,
        low: Vec<usize>,
        next: usize,
        bridges: Vec<(usize, usize)>,
    }
    impl Walk<'_> {
        fn visit(&mut self, i: usize, parent: usize) {
            self.next += 1;
            self.order[i] = self.next;
            self.low[i] = self.next;
            for &j in &self.graph[i] {
                if j == parent {
                    continue;
                }
                if self.order[j] == 0 {
                    self.visit(j, i);
                    self.low[i] = self.low[i].min(self.low[j]);
                    if self.low[j] > self.order[i] {
                        self.bridges.push((i.min(j), i.max(j)));
                    }
                } else {
                    self.low[i] = self.low[i].min(self.order[j]);
                }
            }
        }
    }
    let mut walk = Walk {
        graph,
        order: vec![0; graph.len()],
        low: vec![0; graph.len()],
        next: 0,
        bridges: vec![],
    };
    walk.visit(0, usize::MAX);
    if walk.order.contains(&0) {
        None
    } else {
        walk.bridges.sort_unstable();
        Some(walk.bridges)
    }
}
fn reduce(
    p: &Puzzle,
    placements: &[Vec<Placement>],
    links: &[Link],
    mut domains: Vec<Vec<usize>>,
    early: bool,
) -> Option<Vec<Vec<usize>>> {
    for _ in 0..32 {
        if domains.iter().any(Vec::is_empty) {
            return None;
        }
        let mut possible = vec![false; p.len()];
        let mut forced = vec![false; p.len()];
        let mut occurrences = vec![0; p.len()];
        for (r, d) in domains.iter().enumerate() {
            for &a in d {
                for &i in &placements[r][a].cells {
                    occurrences[i] += 1;
                }
            }
            for &i in &p.rooms[r] {
                possible[i] = occurrences[i] != 0;
                forced[i] = occurrences[i] == d.len();
            }
        }
        let start = possible.iter().position(|&b| b)?;
        // Every room must have its black cells in a single global component.
        let mut seen = vec![false; p.len()];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            for &j in &p.adj[i] {
                if possible[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        // Only use this component when it contains a forced cell; otherwise
        // disconnected components may be alternative solutions.
        if let Some(start) = forced.iter().position(|&b| b) {
            seen.fill(false);
            seen[start] = true;
            stack.push(start);
            while let Some(i) = stack.pop() {
                for &j in &p.adj[i] {
                    if possible[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            if forced.iter().zip(&seen).any(|(&a, &b)| a && !b) {
                return None;
            }
        } else {
            seen.clone_from(&possible);
        }
        let mut changed = false;
        for r in 0..domains.len() {
            let old = domains[r].len();
            let keep: Vec<_> = domains[r]
                .iter()
                .copied()
                .filter(|&a| {
                    let a = &placements[r][a];
                    a.cells.iter().all(|&i| seen[i])
                        && !a.squares.iter().any(|s| {
                            s.iter()
                                .all(|&i| a.cells.contains(&i) || (p.room_ids[i] != r && forced[i]))
                        })
                        && (p.rooms.len() == 1 || a.exit.iter().any(|&j| possible[j]))
                })
                .collect();
            changed |= old != keep.len();
            domains[r] = keep;
        }
        for link in links {
            let (r, s, forbidden, back) = (link.r, link.s, &link.forbidden, &link.back);
            let old = domains[r].len();
            let d: Vec<_> = domains[r]
                .iter()
                .copied()
                .filter(|&i| compatible(&forbidden[i], &domains[s]))
                .collect();
            changed |= old != d.len();
            domains[r] = d;
            let old = domains[s].len();
            let d: Vec<_> = domains[s]
                .iter()
                .copied()
                .filter(|&i| compatible(&back[i], &domains[r]))
                .collect();
            changed |= old != d.len();
            domains[s] = d;
            if domains[r].is_empty() || domains[s].is_empty() {
                return None;
            }
        }
        if p.rooms.len() > 1 {
            let mut contact: Vec<Vec<bool>> =
                placements.iter().map(|a| vec![false; a.len()]).collect();
            let mut graph = vec![vec![]; p.rooms.len()];
            for link in links {
                let (r, s) = (link.r, link.s);
                let mut edge = false;
                for &a in &domains[r] {
                    if intersects(&link.touches[a], &domains[s]) {
                        contact[r][a] = true;
                        edge = true;
                    }
                }
                for &b in &domains[s] {
                    if intersects(&link.reverse[b], &domains[r]) {
                        contact[s][b] = true;
                    }
                }
                if edge {
                    graph[r].push(s);
                    graph[s].push(r);
                }
            }
            let bridges = bridges(&graph)?;
            for link in links {
                let (r, s) = (link.r, link.s);
                if bridges.binary_search(&(r, s)).is_err() {
                    continue;
                }
                let d: Vec<_> = domains[r]
                    .iter()
                    .copied()
                    .filter(|&a| intersects(&link.touches[a], &domains[s]))
                    .collect();
                changed |= d.len() != domains[r].len();
                domains[r] = d;
                let d: Vec<_> = domains[s]
                    .iter()
                    .copied()
                    .filter(|&b| intersects(&link.reverse[b], &domains[r]))
                    .collect();
                changed |= d.len() != domains[s].len();
                domains[s] = d;
            }
            // Removing a room may split the remaining possible room graph
            // into several groups. Every placement in that room must reach
            // every group, possibly through different neighboring rooms.
            for r in 0..domains.len() {
                if domains[r].len() < 2 || graph[r].len() < 2 {
                    continue;
                }
                let mut group = vec![usize::MAX; graph.len()];
                let mut groups = 0;
                for &s in &graph[r] {
                    if group[s] != usize::MAX {
                        continue;
                    }
                    group[s] = groups;
                    let mut stack = vec![s];
                    while let Some(i) = stack.pop() {
                        for &j in &graph[i] {
                            if j != r && group[j] == usize::MAX {
                                group[j] = groups;
                                stack.push(j);
                            }
                        }
                    }
                    groups += 1;
                }
                if groups < 2 {
                    continue;
                }
                let relations: Vec<_> = links
                    .iter()
                    .filter_map(|l| {
                        if l.r == r && group[l.s] != usize::MAX {
                            Some((l.s, group[l.s], &l.touches))
                        } else if l.s == r && group[l.r] != usize::MAX {
                            Some((l.r, group[l.r], &l.reverse))
                        } else {
                            None
                        }
                    })
                    .collect();
                let d: Vec<_> = domains[r]
                    .iter()
                    .copied()
                    .filter(|&a| {
                        let mut connected = vec![false; groups];
                        for &(s, g, support) in &relations {
                            connected[g] |= intersects(&support[a], &domains[s]);
                        }
                        connected.into_iter().all(|b| b)
                    })
                    .collect();
                changed |= d.len() != domains[r].len();
                domains[r] = d;
                if domains[r].is_empty() {
                    return None;
                }
            }
            for (r, d) in domains.iter_mut().enumerate() {
                let old = d.len();
                d.retain(|&a| contact[r][a]);
                changed |= old != d.len();
                if d.is_empty() {
                    return None;
                }
            }
        }
        if !changed && early {
            for (r, room) in p.rooms.iter().enumerate() {
                if room.len() < 12 || domains[r].len() < 2 {
                    continue;
                }
                let keep: Vec<_> = domains[r]
                    .iter()
                    .copied()
                    .filter(|&a| {
                        let placement = &placements[r][a];
                        let mut seen = vec![false; p.len()];
                        let mut visited_rooms = vec![false; p.rooms.len()];
                        let start = placement.cells[0];
                        seen[start] = true;
                        let mut stack = vec![start];
                        while let Some(i) = stack.pop() {
                            visited_rooms[p.room_ids[i]] = true;
                            for &j in &p.adj[i] {
                                if !seen[j]
                                    && possible[j]
                                    && (p.room_ids[j] != r || placement.cells.contains(&j))
                                {
                                    seen[j] = true;
                                    stack.push(j);
                                }
                            }
                        }
                        visited_rooms.iter().all(|&b| b)
                            && forced.iter().zip(&seen).all(|(&a, &b)| !a || b)
                    })
                    .collect();
                changed |= keep.len() != domains[r].len();
                domains[r] = keep;
                if domains[r].is_empty() {
                    return None;
                }
            }
        }
        if !changed {
            // Test only articulation candidates whose possible neighbors have no
            // local bypass. If deleting one separates all-room coverage or a
            // forced black, it is required in its own room.
            let Some(start) = forced.iter().position(|&b| b) else {
                break;
            };
            for i in 0..p.len() {
                if !possible[i] || forced[i] {
                    continue;
                }
                let neighbors: Vec<_> = p.adj[i].iter().copied().filter(|&j| possible[j]).collect();
                if neighbors.len() < 2 {
                    continue;
                }
                let (x, y) = (i % p.w(), i / p.w());
                let mut local = vec![neighbors[0]];
                let mut k = 0;
                while k < local.len() {
                    let j = local[k];
                    k += 1;
                    for &a in &p.adj[j] {
                        if a != i
                            && possible[a]
                            && (a % p.w()).abs_diff(x) <= 1
                            && (a / p.w()).abs_diff(y) <= 1
                            && !local.contains(&a)
                        {
                            local.push(a);
                        }
                    }
                }
                if neighbors.iter().all(|j| local.contains(j)) {
                    continue;
                }
                let mut reached = vec![false; p.len()];
                let mut room_seen = vec![false; p.rooms.len()];
                let mut stack = vec![start];
                reached[start] = true;
                while let Some(j) = stack.pop() {
                    room_seen[p.room_ids[j]] = true;
                    for &a in &p.adj[j] {
                        if a != i && possible[a] && !reached[a] {
                            reached[a] = true;
                            stack.push(a);
                        }
                    }
                }
                if room_seen.contains(&false) || forced.iter().zip(&reached).any(|(&a, &b)| a && !b)
                {
                    let r = p.room_ids[i];
                    let old = domains[r].len();
                    domains[r].retain(|&a| placements[r][a].cells.contains(&i));
                    changed |= old != domains[r].len();
                }
            }
        }
        if !changed {
            break;
        }
    }
    if domains.iter().any(Vec::is_empty) {
        None
    } else {
        Some(domains)
    }
}
fn dfs(
    p: &Puzzle,
    placements: &[Vec<Placement>],
    links: &[Link],
    domains: Vec<Vec<usize>>,
    max: usize,
    limit: u64,
    c: &mut Count,
) {
    if c.solutions >= max || c.exhausted {
        return;
    }
    if c.nodes >= limit {
        c.exhausted = true;
        return;
    }
    c.nodes += 1;
    let initial = c.nodes == 1;
    let Some(mut domains) = reduce(p, placements, links, domains, initial) else {
        return;
    };
    // Probe candidate assignments before branching on difficult large boards.
    // Each probe is charged as a visited node; only contradictions remove a candidate.
    if initial && p.len() > 225 {
        let mut remaining = 3000;
        loop {
            let mut changed = false;
            let mut rooms: Vec<_> = (0..domains.len())
                .filter(|&r| domains[r].len() > 1 && domains[r].len() <= 40)
                .collect();
            rooms.sort_by_key(|&r| domains[r].len());
            for r in rooms {
                let mut kept = vec![];
                for &a in &domains[r] {
                    if remaining == 0 {
                        kept.push(a);
                        continue;
                    }
                    if c.nodes >= limit {
                        c.exhausted = true;
                        return;
                    }
                    c.nodes += 1;
                    remaining -= 1;
                    let mut next = domains.clone();
                    next[r] = vec![a];
                    if reduce(p, placements, links, next, false).is_some() {
                        kept.push(a);
                    }
                }
                if kept.len() != domains[r].len() {
                    changed = true;
                    domains[r] = kept;
                    let Some(next) = reduce(p, placements, links, domains, true) else {
                        return;
                    };
                    domains = next;
                }
            }
            if !changed || remaining == 0 {
                break;
            }
        }
    }
    if let Some(r) = (0..domains.len())
        .filter(|&r| domains[r].len() > 1)
        .min_by_key(|&r| {
            let degree = links
                .iter()
                .filter(|l| {
                    (l.r == r && domains[l.s].len() > 1) || (l.s == r && domains[l.r].len() > 1)
                })
                .count();
            (domains[r].len(), std::cmp::Reverse(degree), r)
        })
    {
        for &a in &domains[r] {
            let mut next = domains.clone();
            next[r] = vec![a];
            dfs(p, placements, links, next, max, limit, c);
            if c.exhausted || c.solutions >= max {
                break;
            }
        }
    } else if domains.iter().all(|d| d.len() == 1) {
        let mut black = vec![false; p.len()];
        for (r, d) in domains.iter().enumerate() {
            for &i in &placements[r][d[0]].cells {
                black[i] = true;
            }
        }
        if check_solution(p, &black).is_ok() {
            c.solutions += 1;
            if c.first.is_none() {
                c.first = Some(black);
            }
        }
    }
}
