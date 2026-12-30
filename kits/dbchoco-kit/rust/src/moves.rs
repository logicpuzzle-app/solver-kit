//! Necessary conditions on the isometry of each block. A pair represents
//! two cells and one shared white-to-gray isometry.
use crate::{check_solution, polyomino::transform, Puzzle};
use std::collections::{BTreeMap, BTreeSet};

const NONE: usize = usize::MAX;

#[derive(Clone)]
struct Pair {
    cells: [usize; 2],
    motion: (u8, i32, i32),
    // For each incident edge: the pair containing the neighboring cell under
    // this isometry, and the corresponding edge (for same-color neighbors).
    edges: Vec<(usize, usize, usize)>,
    links: Vec<(usize, usize, usize)>,
}

pub(crate) struct Geometry {
    pairs: Vec<Pair>,
}

#[derive(Clone)]
pub(crate) struct Domains {
    active: Vec<usize>,
}

pub(crate) struct Witness {
    pub edge: usize,
    pub wall: bool,
    pub cell: usize,
    pub candidates: usize,
    pub partners: Vec<usize>,
}

pub(crate) struct Inference {
    #[cfg(test)]
    pub marks: Vec<(usize, bool)>,
    pub counts: Vec<usize>,
    pub supports: Vec<usize>,
    #[cfg(test)]
    pub partners: Vec<Vec<usize>>,
    pub witness: Option<Witness>,
}

// A half lies in one same-color region. If two opposite regions have
// only one contact, at most one block can use that contact. Cells that
// cannot be allocated to other neighboring regions give a lower bound
// on that block's half size.
type OverlapCapacities<'a> = (&'a BTreeMap<(usize, usize), usize>, &'a [usize]);

struct RegionFlows {
    ids: Vec<usize>,
    sizes: Vec<usize>,
    colors: Vec<bool>,
    capacities: BTreeMap<(usize, usize), usize>,
    contacts: BTreeMap<(usize, usize), (usize, Vec<usize>)>,
    lower: BTreeMap<(usize, usize), usize>,
    forced: Vec<usize>,
}

fn contact_blocks(p: &Puzzle, edges: &[usize]) -> usize {
    if edges.len() == 1 {
        return 1;
    }
    fn augment(a: usize, links: &[Vec<usize>], seen: &mut [bool], matched: &mut [usize]) -> bool {
        for &b in &links[a] {
            if seen[b] {
                continue;
            }
            seen[b] = true;
            if matched[b] == NONE || augment(matched[b], links, seen, matched) {
                matched[b] = a;
                return true;
            }
        }
        false
    }
    let mut links = vec![Vec::new(); p.len()];
    for &e in edges {
        let (a, b) = p.edges()[e];
        let (a, b) = if p.gray()[a] { (b, a) } else { (a, b) };
        links[a].push(b);
    }
    let mut matched = vec![NONE; p.len()];
    (0..p.len())
        .filter(|&a| !links[a].is_empty())
        .filter(|&a| augment(a, &links, &mut vec![false; p.len()], &mut matched))
        .count()
}

impl RegionFlows {
    fn new(p: &Puzzle, walls: &[Option<bool>]) -> Self {
        let (ids, regions) =
            p.groups(|a, b, e| p.gray()[a] == p.gray()[b] && walls[e] != Some(true));
        let mut edges = BTreeMap::<(usize, usize), Vec<usize>>::new();
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            if p.gray()[a] != p.gray()[b] && walls[e] != Some(true) {
                let (a, b) = (ids[a], ids[b]);
                edges.entry((a.min(b), a.max(b))).or_default().push(e);
            }
        }
        let contacts = edges
            .into_iter()
            .map(|(key, list)| {
                let blocks = contact_blocks(p, &list);
                (key, (blocks, list))
            })
            .collect();
        let mut result = Self {
            ids,
            sizes: regions.iter().map(Vec::len).collect(),
            colors: regions.iter().map(|r| p.gray()[r[0]]).collect(),
            capacities: BTreeMap::new(),
            contacts,
            lower: BTreeMap::new(),
            forced: Vec::new(),
        };
        result.update(None);
        result
    }

    fn key(&self, a: usize, b: usize) -> (usize, usize) {
        let (a, b) = (self.ids[a], self.ids[b]);
        (a.min(b), a.max(b))
    }

    fn minimum(&self, a: usize, b: usize) -> usize {
        self.lower.get(&self.key(a, b)).copied().unwrap_or(0)
    }

    // Each contact can serve at most one block, and a block cannot
    // exceed the largest connected overlap of the two regions.
    fn update(&mut self, overlaps: Option<OverlapCapacities<'_>>) -> bool {
        let mut supply = vec![0usize; self.sizes.len()];
        let capacities: BTreeMap<_, _> = self
            .contacts
            .iter()
            .map(|(&(a, b), (blocks, edges))| {
                let mut cap = self.sizes[a].min(self.sizes[b]);
                if let Some((overlaps, contact_caps)) = overlaps {
                    cap = cap.min(edges.iter().map(|&e| contact_caps[e]).sum::<usize>());
                    cap = cap.min(
                        overlaps
                            .get(&(a, b))
                            .copied()
                            .unwrap_or(0)
                            .saturating_mul(*blocks),
                    );
                }
                supply[a] += cap;
                supply[b] += cap;
                ((a, b), cap)
            })
            .collect();
        self.lower.clear();
        self.forced.clear();
        if supply.iter().zip(&self.sizes).any(|(&a, &b)| a < b) {
            return false;
        }
        for (&(a, b), &(blocks, ref edges)) in &self.contacts {
            let cap = capacities[&(a, b)];
            let n = self.sizes[a]
                .saturating_sub(supply[a] - cap)
                .max(self.sizes[b].saturating_sub(supply[b] - cap));
            let others = if blocks == 1 {
                0
            } else {
                overlaps
                    .map_or(self.sizes[a].min(self.sizes[b]), |(maxima, _)| {
                        maxima.get(&(a, b)).copied().unwrap_or(0)
                    })
                    .saturating_mul(blocks - 1)
            };
            let minimum = n.saturating_sub(others);
            if minimum > 0 {
                self.lower.insert((a, b), minimum);
            }
            if n > 0 && edges.len() == 1 {
                self.forced.push(edges[0]);
            }
        }
        self.capacities = capacities;
        true
    }

    fn max_flow(&self, skip: Option<(usize, usize)>) -> usize {
        self.max_flow_measured(skip, &mut 0)
    }

    fn max_flow_measured(&self, skip: Option<(usize, usize)>, work: &mut u64) -> usize {
        let n = self.sizes.len();
        let source = n;
        let sink = n + 1;
        *work += ((n + 2) * (n + 2)) as u64;
        let mut residual = vec![vec![0usize; n + 2]; n + 2];
        for (i, &size) in self.sizes.iter().enumerate() {
            if self.colors[i] {
                residual[i][sink] = size;
            } else {
                residual[source][i] = size;
            }
        }
        for (&key, &cap) in &self.capacities {
            if skip == Some(key) {
                continue;
            }
            let (a, b) = key;
            let (a, b) = if self.colors[a] { (b, a) } else { (a, b) };
            residual[a][b] = cap;
        }
        let mut flow = 0;
        loop {
            let mut prev = vec![NONE; n + 2];
            prev[source] = source;
            let mut queue = vec![source];
            let mut h = 0;
            while h < queue.len() && prev[sink] == NONE {
                let i = queue[h];
                h += 1;
                *work += (n + 2) as u64;
                for (j, v) in prev.iter_mut().enumerate() {
                    if *v == NONE && residual[i][j] > 0 {
                        *v = i;
                        queue.push(j);
                    }
                }
            }
            if prev[sink] == NONE {
                return flow;
            }
            let mut cap = usize::MAX;
            let mut j = sink;
            while j != source {
                let i = prev[j];
                cap = cap.min(residual[i][j]);
                j = i;
            }
            j = sink;
            while j != source {
                let i = prev[j];
                residual[i][j] -= cap;
                residual[j][i] += cap;
                j = i;
            }
            flow += cap;
        }
    }

    // Removing a contact from a feasible regional allocation gives a
    // lower bound equal to the deficit of the maximum flow. Restrict the
    // more expensive check to large half-regions in the catalog builder.
    fn strengthen(&mut self) -> bool {
        if self.sizes.len() > 80 {
            return true;
        }
        let need: usize = self
            .sizes
            .iter()
            .zip(&self.colors)
            .filter(|&(_, gray)| !*gray)
            .map(|(&n, _)| n)
            .sum();
        if self.max_flow(None) != need {
            return false;
        }
        for (&key, (blocks, _)) in &self.contacts {
            let (a, b) = key;
            if *blocks != 1 || self.sizes[a].min(self.sizes[b]) < 8 {
                continue;
            }
            let deficit = need - self.max_flow(Some(key));
            if deficit > 0 {
                let old = self.lower.entry(key).or_default();
                *old = (*old).max(deficit);
            }
        }
        true
    }

    fn from_domains(p: &Puzzle, walls: &[Option<bool>], g: &Geometry, d: &Domains) -> Option<Self> {
        let mut result = Self::new(p, walls);
        let mut active = vec![false; g.pairs.len()];
        for &k in &d.active {
            active[k] = true;
        }
        let mut seen = vec![false; g.pairs.len()];
        let mut caps = BTreeMap::<_, usize>::new();
        let mut contact_caps = vec![0usize; p.edge_count()];
        let mut component = vec![NONE; g.pairs.len()];
        let mut queue = Vec::new();
        for &root in &d.active {
            if seen[root] {
                continue;
            }
            seen[root] = true;
            component[root] = root;
            queue.clear();
            queue.push(root);
            let mut h = 0;
            while h < queue.len() {
                let k = queue[h];
                h += 1;
                for &(j, e, f) in &g.pairs[k].links {
                    if active[j] && !seen[j] && walls[e] != Some(true) && walls[f] != Some(true) {
                        seen[j] = true;
                        component[j] = root;
                        queue.push(j);
                    }
                }
            }
            let [a, b] = g.pairs[root].cells;
            let cap = caps.entry(result.key(a, b)).or_default();
            *cap = (*cap).max(queue.len());
            for &k in &queue {
                for &(e, j, f) in &g.pairs[k].edges {
                    if f == NONE && j != NONE && component[j] == root && walls[e] != Some(true) {
                        let mut cap = queue.len();
                        for i in g.pairs[k].cells.into_iter().chain(g.pairs[j].cells) {
                            if let Some(n) = p.clues()[i].size() {
                                cap = cap.min(n);
                            }
                        }
                        contact_caps[e] = contact_caps[e].max(cap);
                    }
                }
            }
        }
        (result.update(Some((&caps, &contact_caps))) && result.strengthen()).then_some(result)
    }
}

impl Geometry {
    pub fn new(p: &Puzzle) -> Self {
        let coords = |i: usize| ((i % p.w()) as i32, (i / p.w()) as i32);
        let mut moves = BTreeMap::<_, Vec<[usize; 2]>>::new();
        for a in 0..p.len() {
            if p.gray()[a] {
                continue;
            }
            for b in 0..p.len() {
                if !p.gray()[b]
                    || p.clues()[a]
                        .size()
                        .zip(p.clues()[b].size())
                        .is_some_and(|(a, b)| a != b)
                {
                    continue;
                }
                let (bx, by) = coords(b);
                for r in 0..8 {
                    let (ax, ay) = transform(coords(a), r);
                    moves.entry((r, bx - ax, by - ay)).or_default().push([a, b]);
                }
            }
        }
        let mut pairs = Vec::new();
        let mut at = vec![NONE; p.len()];
        for (motion, cells) in moves {
            let start = pairs.len();
            for (k, &[a, b]) in cells.iter().enumerate() {
                at[a] = start + k;
                at[b] = start + k;
            }
            for (k, &[a, b]) in cells.iter().enumerate() {
                let mut edges = Vec::new();
                let mut links = Vec::new();
                for (i, j) in [(a, b), (b, a)] {
                    for &(c, e) in &p.adjacent[i] {
                        let next = at[c];
                        let mut mirror = NONE;
                        if next != NONE && p.gray()[i] == p.gray()[c] {
                            let d = cells[next - start][usize::from(!p.gray()[i])];
                            mirror = p.adjacent[j]
                                .iter()
                                .find(|&&(x, _)| x == d)
                                .map_or(NONE, |&(_, f)| f);
                            debug_assert_ne!(mirror, NONE);
                            if i == a {
                                links.push((next, e, mirror));
                            }
                        }
                        edges.push((e, next, mirror));
                    }
                }
                debug_assert_eq!(pairs.len(), start + k);
                pairs.push(Pair {
                    cells: [a, b],
                    motion,
                    edges,
                    links,
                });
            }
            for [a, b] in cells {
                at[a] = NONE;
                at[b] = NONE;
            }
        }
        Self { pairs }
    }
    pub fn setup_work(&self) -> u64 {
        self.pairs.len() as u64 * 16
    }

    pub fn domains(&self) -> Domains {
        Domains {
            active: (0..self.pairs.len()).collect(),
        }
    }

    pub fn rank_assumptions(
        &self,
        p: &Puzzle,
        walls: &[Option<bool>],
        work: &mut u64,
        limit: u64,
    ) -> Vec<(usize, bool)> {
        let mut d = self.domains();
        let mut state = walls.to_vec();
        let Ok(Some(info)) = self.propagate(p, &mut d, &mut state, work, limit) else {
            return Vec::new();
        };
        let mut order = Vec::new();
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            if walls[e].is_some() {
                continue;
            }
            let total = info.counts[a] + info.counts[b];
            let open = info.supports[e];
            for value in [false, true] {
                let support = if value {
                    total.saturating_sub(open)
                } else {
                    open
                };
                // Prefer assumptions with little remaining support, then
                // cells with few isometries and cross-color contact.
                order.push((
                    1000 * support / total.max(1),
                    info.counts[a].min(info.counts[b]),
                    p.gray()[a] == p.gray()[b],
                    e,
                    value,
                ));
            }
        }
        order.sort_unstable();
        order.into_iter().map(|(_, _, _, e, v)| (e, v)).collect()
    }

    // Exhausting the allowance is distinct from discovering a contradiction.
    pub fn propagate(
        &self,
        p: &Puzzle,
        d: &mut Domains,
        walls: &mut [Option<bool>],
        work: &mut u64,
        limit: u64,
    ) -> Result<Option<Inference>, ()> {
        let mut marks = Vec::new();
        let mut witness = None;
        loop {
            let cost = (d.active.len() * 8 + p.len() * 4 + p.edge_count() * 4) as u64;
            if cost > limit.saturating_sub(*work) {
                *work = limit;
                return Ok(None);
            }
            *work += cost;
            let (ids, groups) = p.groups(|_, _, e| walls[e] == Some(false));
            let mut numbers = vec![None; groups.len()];
            let mut sizes = vec![[0usize; 2]; groups.len()];
            for (k, group) in groups.iter().enumerate() {
                for &i in group {
                    sizes[k][p.gray()[i] as usize] += 1;
                    if let Some(n) = p.clues()[i].size() {
                        if numbers[k].is_some_and(|m| m != n) {
                            return Err(());
                        }
                        numbers[k] = Some(n);
                    }
                }
                if numbers[k].is_some_and(|n| sizes[k].iter().any(|&m| m > n)) {
                    return Err(());
                }
            }
            let mut separated = vec![Vec::new(); groups.len()];
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if walls[e] == Some(true) {
                    if ids[a] == ids[b] {
                        return Err(());
                    }
                    separated[ids[a]].push(ids[b]);
                    separated[ids[b]].push(ids[a]);
                }
            }
            let mut changed = false;
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if walls[e].is_some() {
                    continue;
                }
                let (x, y) = (ids[a], ids[b]);
                let value = if x == y {
                    Some(false)
                } else if separated[x].contains(&y)
                    || numbers[x].zip(numbers[y]).is_some_and(|(n, m)| n != m)
                    || numbers[x]
                        .or(numbers[y])
                        .is_some_and(|n| (0..2).any(|c| sizes[x][c] + sizes[y][c] > n))
                {
                    Some(true)
                } else {
                    None
                };
                if let Some(v) = value {
                    walls[e] = Some(v);
                    marks.push((e, v));
                    changed = true;
                }
            }
            let mut flows = RegionFlows::new(p, walls);
            for &e in &flows.forced {
                if walls[e].is_none() {
                    walls[e] = Some(false);
                    marks.push((e, false));
                    changed = true;
                }
            }
            let before = d.active.len();
            let mut active = vec![false; self.pairs.len()];
            let mut pair_number = vec![None; self.pairs.len()];
            for &k in &d.active {
                active[k] = true;
            }
            for &k in &d.active {
                let pair = &self.pairs[k];
                let [a, b] = pair.cells.map(|i| ids[i]);
                let n = numbers[a].or(numbers[b]);
                pair_number[k] = n;
                if separated[a].contains(&b)
                    || numbers[a].zip(numbers[b]).is_some_and(|(n, m)| n != m)
                    || (a != b && n.is_some_and(|n| (0..2).any(|c| sizes[a][c] + sizes[b][c] > n)))
                    || (n == Some(1)
                        && !pair
                            .edges
                            .iter()
                            .any(|&(e, j, _)| j == k && walls[e] != Some(true)))
                    || pair.edges.iter().any(|&(e, j, f)| {
                        (walls[e] == Some(false)
                            && (j == NONE || !active[j] || (f != NONE && walls[f] == Some(true))))
                            || (j == k && walls[e] == Some(true))
                            || (f != NONE && walls[e] == Some(true) && walls[f] == Some(false))
                    })
                {
                    active[k] = false;
                }
            }
            // Connected components of the overlap. Any valid half is a
            // connected subset of one such component, with a cross-color
            // contact somewhere in that subset.
            let mut component = vec![NONE; self.pairs.len()];
            let mut queue = Vec::new();
            let mut group_hits = vec![0usize; groups.len()];
            let mut local = vec![NONE; self.pairs.len()];
            let mut restricted = Vec::new();
            let mut sizes_by_component = vec![0usize; self.pairs.len()];
            let mut overlap_caps = BTreeMap::<_, usize>::new();
            let mut contact_caps = vec![0usize; p.edge_count()];
            for &root in &d.active {
                if !active[root] || component[root] != NONE {
                    continue;
                }
                queue.clear();
                queue.push(root);
                component[root] = root;
                let mut h = 0;
                while h < queue.len() {
                    let k = queue[h];
                    h += 1;
                    for &(j, e, f) in &self.pairs[k].links {
                        if active[j]
                            && component[j] == NONE
                            && walls[e] != Some(true)
                            && walls[f] != Some(true)
                        {
                            component[j] = root;
                            queue.push(j);
                        }
                    }
                }
                let [a, b] = self.pairs[root].cells;
                let minimum = flows.minimum(a, b);
                sizes_by_component[root] = queue.len();
                let cap = overlap_caps.entry(flows.key(a, b)).or_default();
                *cap = (*cap).max(queue.len());
                for &k in &queue {
                    for &(e, j, f) in &self.pairs[k].edges {
                        if f == NONE && j != NONE && component[j] == root && walls[e] != Some(true)
                        {
                            let cap = queue
                                .len()
                                .min(pair_number[k].unwrap_or(usize::MAX))
                                .min(pair_number[j].unwrap_or(usize::MAX));
                            contact_caps[e] = contact_caps[e].max(cap);
                        }
                    }
                }
                let contact = queue.iter().any(|&k| {
                    self.pairs[k].edges.iter().any(|&(e, j, f)| {
                        f == NONE && j != NONE && component[j] == root && walls[e] != Some(true)
                    })
                });
                for &k in &queue {
                    for i in self.pairs[k].cells {
                        group_hits[ids[i]] += 1;
                    }
                }
                for &k in &queue {
                    let pair = &self.pairs[k];
                    if !contact
                        || queue.len() < minimum
                        || pair.cells.iter().any(|&i| {
                            let g = ids[i];
                            group_hits[g] != groups[g].len()
                                || numbers[g].unwrap_or(sizes[g][0].max(sizes[g][1])) > queue.len()
                        })
                        || pair.edges.iter().any(|&(e, j, _)| {
                            walls[e] == Some(false) && (j == NONE || component[j] != root)
                        })
                    {
                        active[k] = false;
                    }
                }
                for &k in &queue {
                    for i in self.pairs[k].cells {
                        group_hits[ids[i]] = 0;
                    }
                }
                // For a numbered pair, a connected half cannot travel
                // through a pair carrying a different number. Check the
                // capacity and contact of these restricted components.
                let required_numbers: BTreeSet<_> = queue
                    .iter()
                    .filter_map(|&k| pair_number[k])
                    .filter(|&n| n > 1)
                    .collect();
                for n in required_numbers {
                    if queue.len() as u64 > limit.saturating_sub(*work) {
                        *work = limit;
                        return Ok(None);
                    }
                    *work += queue.len() as u64;
                    for &k in &queue {
                        local[k] = NONE;
                    }
                    for &start in &queue {
                        if !active[start]
                            || local[start] != NONE
                            || pair_number[start].is_some_and(|m| m != n)
                        {
                            continue;
                        }
                        restricted.clear();
                        restricted.push(start);
                        local[start] = start;
                        let mut h = 0;
                        while h < restricted.len() {
                            let k = restricted[h];
                            h += 1;
                            for &(j, e, f) in &self.pairs[k].links {
                                if active[j]
                                    && component[j] == root
                                    && local[j] == NONE
                                    && pair_number[j].is_none_or(|m| m == n)
                                    && walls[e] != Some(true)
                                    && walls[f] != Some(true)
                                {
                                    local[j] = start;
                                    restricted.push(j);
                                }
                            }
                        }
                        let contact = restricted.iter().any(|&k| {
                            self.pairs[k].edges.iter().any(|&(e, j, f)| {
                                f == NONE
                                    && j != NONE
                                    && local[j] == start
                                    && walls[e] != Some(true)
                            })
                        });
                        if restricted.len() < n || n < minimum || !contact {
                            for &k in &restricted {
                                if pair_number[k] == Some(n) {
                                    active[k] = false;
                                }
                            }
                        }
                    }
                }
            }
            if !flows.update(Some((&overlap_caps, &contact_caps))) {
                return Err(());
            }
            for &k in &d.active {
                if !active[k] {
                    continue;
                }
                let [a, b] = self.pairs[k].cells;
                if sizes_by_component[component[k]] < flows.minimum(a, b) {
                    active[k] = false;
                }
            }
            for &e in &flows.forced {
                if walls[e].is_none() {
                    walls[e] = Some(false);
                    marks.push((e, false));
                    changed = true;
                }
            }
            d.active.retain(|&k| active[k]);
            if d.active.len() != before || changed {
                continue;
            }
            let mut counts = vec![0usize; p.len()];
            let mut partners = vec![Vec::new(); p.len()];
            let mut supports = vec![0usize; p.edge_count()];
            let mut required = vec![[0usize; 2]; p.edge_count()];
            for &k in &d.active {
                let pair = &self.pairs[k];
                let [a, b] = pair.cells;
                counts[a] += 1;
                counts[b] += 1;
                partners[a].push(b);
                partners[b].push(a);
                if let Some(&(_, e)) = p.adjacent[a].iter().find(|&&(i, _)| i == b) {
                    required[e][0] += 1;
                    required[e][1] += 1;
                }
                for &(e, j, f) in &pair.edges {
                    if j == NONE
                        || component[j] != component[k]
                        || walls[e] == Some(true)
                        || (f != NONE && walls[f] == Some(true))
                    {
                        continue;
                    }
                    supports[e] += 1;
                    if f != NONE && walls[f] == Some(false) {
                        let side = usize::from(!pair.cells.contains(&p.edges()[e].0));
                        required[e][side] += 1;
                    }
                }
            }
            if counts.contains(&0) {
                return Err(());
            }
            for list in &mut partners {
                list.sort_unstable();
                list.dedup();
            }
            let Some(matching) = matching_components(p, &partners, work, limit)? else {
                return Ok(None);
            };
            d.active.retain(|&k| {
                let [a, b] = self.pairs[k].cells;
                matching[a] == matching[b]
            });
            if d.active.len() != before {
                continue;
            }
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if walls[e].is_some() {
                    continue;
                }
                let candidate = if supports[e] == 0 {
                    Some((true, if counts[a] <= counts[b] { a } else { b }))
                } else if required[e][0] == counts[a] {
                    Some((false, a))
                } else if required[e][1] == counts[b] {
                    Some((false, b))
                } else {
                    None
                };
                if let Some((v, cell)) = candidate {
                    if witness.is_none() {
                        witness = Some(Witness {
                            edge: e,
                            wall: v,
                            cell,
                            candidates: counts[cell],
                            partners: partners[cell].clone(),
                        });
                    }
                    walls[e] = Some(v);
                    marks.push((e, v));
                    changed = true;
                }
            }
            if !changed {
                return Ok(Some(Inference {
                    #[cfg(test)]
                    marks,
                    counts,
                    supports,
                    #[cfg(test)]
                    partners,
                    witness,
                }));
            }
        }
    }
}

// Every allowed pair belongs to a perfect matching exactly when it
// occurs on an alternating cycle relative to one perfect matching.
fn matching_components(
    p: &Puzzle,
    partners: &[Vec<usize>],
    work: &mut u64,
    limit: u64,
) -> Result<Option<Vec<usize>>, ()> {
    fn augment(
        a: usize,
        partners: &[Vec<usize>],
        seen: &mut [bool],
        matched: &mut [usize],
        work: &mut u64,
        limit: u64,
    ) -> Option<bool> {
        for &b in &partners[a] {
            if *work >= limit {
                return None;
            }
            *work += 1;
            if seen[b] {
                continue;
            }
            seen[b] = true;
            if matched[b] == NONE || augment(matched[b], partners, seen, matched, work, limit)? {
                matched[b] = a;
                return Some(true);
            }
        }
        Some(false)
    }
    fn finish(i: usize, graph: &[Vec<usize>], seen: &mut [bool], order: &mut Vec<usize>) {
        if seen[i] {
            return;
        }
        seen[i] = true;
        for &j in &graph[i] {
            finish(j, graph, seen, order);
        }
        order.push(i);
    }
    fn label(i: usize, graph: &[Vec<usize>], ids: &mut [usize], id: usize) {
        if ids[i] != NONE {
            return;
        }
        ids[i] = id;
        for &j in &graph[i] {
            label(j, graph, ids, id);
        }
    }
    let mut white: Vec<_> = (0..p.len()).filter(|&i| !p.gray()[i]).collect();
    if white.len() * 2 != p.len() {
        return Err(());
    }
    white.sort_by_key(|&i| (partners[i].len(), i));
    let mut matched = vec![NONE; p.len()];
    for &a in &white {
        match augment(
            a,
            partners,
            &mut vec![false; p.len()],
            &mut matched,
            work,
            limit,
        ) {
            None => return Ok(None),
            Some(false) => return Err(()),
            Some(true) => {}
        }
    }
    let mut graph = vec![Vec::new(); p.len()];
    let mut reverse = vec![Vec::new(); p.len()];
    for &a in &white {
        for &b in &partners[a] {
            let c = matched[b];
            graph[a].push(c);
            reverse[c].push(a);
        }
    }
    let mut seen = vec![false; p.len()];
    let mut order = Vec::new();
    for &a in &white {
        finish(a, &graph, &mut seen, &mut order);
    }
    let mut ids = vec![NONE; p.len()];
    for i in order.into_iter().rev() {
        label(i, &reverse, &mut ids, i);
    }
    for b in 0..p.len() {
        if p.gray()[b] {
            ids[b] = ids[matched[b]];
        }
    }
    Ok(Some(ids))
}

#[derive(Default)]
pub(crate) struct Reading {
    pub answers: Vec<Vec<bool>>,
    pub nodes: u64,
    pub catalog_units: u64,
    pub catalog_checks: u64,
    pub work: u64,
    pub depth: u32,
    pub exhausted: bool,
}

pub(crate) fn search(
    p: &Puzzle,
    walls: &[Option<bool>],
    max: usize,
    limit: u64,
    work_limit: u64,
) -> Reading {
    let mut result = Reading::default();
    if p.len() > 400 || limit == 0 || work_limit == 0 {
        result.exhausted = true;
        return result;
    }
    let geometry = Geometry::new(p);
    result.work += geometry.setup_work();
    visit(
        p,
        &geometry,
        geometry.domains(),
        walls.to_vec(),
        max,
        limit,
        work_limit,
        0,
        &mut result,
    );
    result
}

#[allow(clippy::too_many_arguments)]
fn visit(
    p: &Puzzle,
    g: &Geometry,
    mut d: Domains,
    mut walls: Vec<Option<bool>>,
    max: usize,
    limit: u64,
    work_limit: u64,
    depth: u32,
    result: &mut Reading,
) {
    if result.answers.len() >= max || result.exhausted {
        return;
    }
    if result.nodes >= limit {
        result.exhausted = true;
        return;
    }
    result.nodes += 1;
    result.depth = result.depth.max(depth);
    let info = match g.propagate(p, &mut d, &mut walls, &mut result.work, work_limit) {
        Err(()) => return,
        Ok(None) => {
            result.exhausted = true;
            return;
        }
        Ok(Some(info)) => info,
    };
    // A completed block has a canonical isometry. Restricting search
    // branches to that representative removes symmetric duplicates.
    let (ids, groups) = p.groups(|_, _, e| walls[e] == Some(false));
    let mut closed = vec![true; groups.len()];
    for (e, &(a, b)) in p.edges().iter().enumerate() {
        if walls[e].is_none() {
            closed[ids[a]] = false;
            closed[ids[b]] = false;
        }
    }
    let mut canonical = vec![None; groups.len()];
    for (k, group) in groups.iter().enumerate() {
        if closed[k] {
            let Some(motion) = canonical_motion(p, group) else {
                return;
            };
            canonical[k] = Some(motion);
        }
    }
    d.active.retain(|&k| {
        let pair = &g.pairs[k];
        pair.cells
            .iter()
            .all(|&i| canonical[ids[i]].is_none_or(|m| m == pair.motion))
    });
    let mut counts = vec![0usize; p.len()];
    for &k in &d.active {
        for i in g.pairs[k].cells {
            counts[i] += 1;
        }
    }
    if counts.contains(&0) {
        return;
    }
    let pivot = (0..p.len())
        .filter(|&i| !closed[ids[i]] && counts[i] > 1 && counts[i] <= 12)
        .min_by_key(|&i| (counts[i], i));
    if let Some(pivot) = pivot {
        let options: Vec<_> = d
            .active
            .iter()
            .copied()
            .filter(|&k| g.pairs[k].cells.contains(&pivot))
            .collect();
        for k in options {
            let mut child = d.clone();
            child
                .active
                .retain(|&j| j == k || !g.pairs[j].cells.contains(&pivot));
            visit(
                p,
                g,
                child,
                walls.clone(),
                max,
                limit,
                work_limit,
                depth + 1,
                result,
            );
            if result.exhausted || result.answers.len() >= max {
                return;
            }
        }
        return;
    }
    let edge = p
        .edges()
        .iter()
        .enumerate()
        .filter(|(e, _)| walls[*e].is_none())
        .min_by_key(|&(e, &(a, b))| {
            (
                info.counts[a].min(info.counts[b]),
                p.gray()[a] == p.gray()[b],
                info.supports[e],
                e,
            )
        });
    let Some((e, _)) = edge else {
        let answer: Vec<_> = walls.iter().map(|v| v.unwrap()).collect();
        if check_solution(p, &answer).is_ok() && !result.answers.contains(&answer) {
            result.answers.push(answer);
        }
        return;
    };
    for v in [false, true] {
        walls[e] = Some(v);
        visit(
            p,
            g,
            d.clone(),
            walls.clone(),
            max,
            limit,
            work_limit,
            depth + 1,
            result,
        );
    }
}

fn canonical_motion(p: &Puzzle, cells: &[usize]) -> Option<(u8, i32, i32)> {
    let coord = |i: usize| ((i % p.w()) as i32, (i / p.w()) as i32);
    let white: Vec<_> = cells
        .iter()
        .copied()
        .filter(|&i| !p.gray()[i])
        .map(coord)
        .collect();
    let gray: BTreeSet<_> = cells
        .iter()
        .copied()
        .filter(|&i| p.gray()[i])
        .map(coord)
        .collect();
    if white.len() != gray.len() || white.is_empty() {
        return None;
    }
    let mut best = None;
    for r in 0..8 {
        let (ax, ay) = transform(white[0], r);
        for &(bx, by) in &gray {
            let t = (r, bx - ax, by - ay);
            if white.iter().all(|&v| {
                let (x, y) = transform(v, r);
                gray.contains(&(x + t.1, y + t.2))
            }) && best.is_none_or(|b| t < b)
            {
                best = Some(t);
            }
        }
    }
    best
}

mod cover;
pub(crate) use cover::{catalog_deduction, cover_search, cover_search_with_mode, CatalogCache};
#[cfg(test)]
mod tests;

mod sat;

// A large region that contains most of one color is costly to
// enumerate as complete shapes. Numbered instances give the
// membership formulation useful fixed cardinalities.
pub(crate) fn prefers_symbolic(p: &Puzzle) -> bool {
    if p.len() < 200
        || p.len() > 400
        || p.clues().iter().filter(|c| c.size().is_some()).count() * 20 < p.len()
    {
        return false;
    }
    let (_, regions) = p.groups(|a, b, _| p.gray()[a] == p.gray()[b]);
    regions.iter().any(|cells| cells.len() * 5 >= p.len() * 2)
}
