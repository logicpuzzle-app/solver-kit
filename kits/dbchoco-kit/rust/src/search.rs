//! Independent exact-cover search: select one whole block, then recurse
//! on the remaining squares. Every possible same-color connected set is
//! extended up to its clue and the available size of the opposite color.
use crate::{check_solution, Puzzle};
use std::collections::BTreeSet;
#[derive(Debug, Clone)]
pub struct Count {
    pub solutions: usize,
    pub first: Option<Vec<bool>>,
    pub exhausted: bool,
    pub nodes: u64,
    pub depth: u32,
}

// An independent, deliberately simple propagation before enumerating
// blocks. Only canonical edge constraints are used.
struct Constraints {
    walls: Vec<Option<bool>>,
    groups: Vec<Vec<usize>>,
    ids: Vec<usize>,
    numbers: Vec<Option<usize>>,
    regions: Vec<usize>,
    slack: Vec<usize>,
    clues_by_size: Vec<std::collections::BTreeMap<usize, Vec<usize>>>,
}
impl Constraints {
    fn finish(
        p: &Puzzle,
        walls: Vec<Option<bool>>,
        groups: Vec<Vec<usize>>,
        ids: Vec<usize>,
        numbers: Vec<Option<usize>>,
    ) -> Option<Self> {
        let (regions, cells) = p.groups(|_, _, e| walls[e] != Some(true));
        let mut slack = Vec::new();
        let mut clues_by_size = Vec::new();
        for component in cells {
            let mut sizes = std::collections::BTreeMap::<usize, Vec<usize>>::new();
            let gray = component.iter().filter(|&&i| p.gray()[i]).count();
            if gray * 2 != component.len() {
                return None;
            }
            for i in component {
                if let Some(n) = numbers[i] {
                    sizes.entry(n).or_default().push(i);
                }
            }
            let reserve = sizes.keys().copied().sum::<usize>();
            if reserve > gray {
                return None;
            }
            slack.push(gray - reserve);
            clues_by_size.push(sizes);
        }
        Some(Self {
            walls,
            groups,
            ids,
            numbers,
            regions,
            slack,
            clues_by_size,
        })
    }
    fn capacity(&self, i: usize) -> usize {
        let region = self.regions[i];
        self.slack[region].max(
            self.clues_by_size[region]
                .keys()
                .next_back()
                .copied()
                .unwrap_or(0),
        )
    }
    fn build(p: &Puzzle) -> Option<Self> {
        Self::propagate(p, vec![None; p.edge_count()])
    }

    fn propagate(p: &Puzzle, mut walls: Vec<Option<bool>>) -> Option<Self> {
        let mut geometry_budget = 180_000usize;
        if p.len() > 400 {
            return Self::finish(
                p,
                walls,
                (0..p.len()).map(|i| vec![i]).collect(),
                (0..p.len()).collect(),
                p.clues().iter().map(|c| c.size()).collect(),
            );
        }
        loop {
            let (ids, groups) = p.groups(|_, _, e| walls[e] == Some(false));
            let mut numbers = vec![None; groups.len()];
            let mut counts = vec![[0usize; 2]; groups.len()];
            let mut separated = vec![BTreeSet::new(); groups.len()];
            for (k, group) in groups.iter().enumerate() {
                for &i in group {
                    counts[k][p.gray()[i] as usize] += 1;
                    if let Some(n) = p.clues()[i].size() {
                        if numbers[k].is_some_and(|m| m != n) {
                            return None;
                        }
                        numbers[k] = Some(n);
                    }
                }
                if numbers[k].is_some_and(|n| counts[k].iter().any(|&c| c > n)) {
                    return None;
                }
            }
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if walls[e] == Some(true) {
                    if ids[a] == ids[b] {
                        return None;
                    }
                    separated[ids[a]].insert(ids[b]);
                    separated[ids[b]].insert(ids[a]);
                }
            }
            let mut marks = Vec::new();
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if walls[e].is_some() {
                    continue;
                }
                let (x, y) = (ids[a], ids[b]);
                if x == y {
                    marks.push((e, false));
                    continue;
                }
                let n = numbers[x].or(numbers[y]);
                if separated[x].contains(&y)
                    || numbers[x].zip(numbers[y]).is_some_and(|(a, b)| a != b)
                    || n.is_some_and(|n| (0..2).any(|c| counts[x][c] + counts[y][c] > n))
                {
                    marks.push((e, true));
                }
            }
            for (k, group) in groups.iter().enumerate() {
                let mut exits = Vec::new();
                for &i in group {
                    for &(j, e) in &p.adjacent[i] {
                        if ids[j] != k
                            && walls[e].is_none()
                            && !separated[k].contains(&ids[j])
                            && numbers[k].zip(numbers[ids[j]]).is_none_or(|(a, b)| a == b)
                        {
                            exits.push((j, e));
                        }
                    }
                }
                let [a, b] = counts[k];
                let incomplete = a == 0 || b == 0 || a != b || numbers[k].is_some_and(|n| n != a);
                if incomplete {
                    if exits.is_empty() {
                        return None;
                    }
                    if exits.len() == 1 {
                        marks.push((exits[0].1, false));
                    }
                }
                let mut upper = numbers[k].unwrap_or(usize::MAX);
                for color in [false, true] {
                    let Some(&root) = group.iter().find(|&&i| p.gray()[i] == color) else {
                        continue;
                    };
                    let mut seen = vec![false; p.len()];
                    let mut q = vec![root];
                    seen[root] = true;
                    let mut head = 0;
                    while head < q.len() {
                        let i = q[head];
                        head += 1;
                        for &(j, e) in &p.adjacent[i] {
                            if !seen[j]
                                && p.gray()[j] == color
                                && walls[e] != Some(true)
                                && !separated[k].contains(&ids[j])
                                && numbers[k].zip(numbers[ids[j]]).is_none_or(|(a, b)| a == b)
                            {
                                seen[j] = true;
                                q.push(j);
                            }
                        }
                    }
                    if group.iter().any(|&i| p.gray()[i] == color && !seen[i])
                        || numbers[k].is_some_and(|n| n > q.len())
                    {
                        return None;
                    }
                    upper = upper.min(q.len());
                    if numbers[k] == Some(q.len()) {
                        for &i in &q {
                            for &(j, e) in &p.adjacent[i] {
                                if seen[j] && walls[e].is_none() && i < j {
                                    marks.push((e, false));
                                }
                            }
                        }
                    }
                    if counts[k][!color as usize] == 0 {
                        let mut contacts = Vec::new();
                        for &i in &q {
                            for &(j, e) in &p.adjacent[i] {
                                if p.gray()[j] != color
                                    && walls[e] != Some(true)
                                    && !separated[k].contains(&ids[j])
                                    && numbers[k].zip(numbers[ids[j]]).is_none_or(|(a, b)| a == b)
                                {
                                    contacts.push(e);
                                }
                            }
                        }
                        if contacts.is_empty() {
                            return None;
                        }
                        if contacts.len() == 1 && walls[contacts[0]].is_none() {
                            marks.push((contacts[0], false));
                        }
                    }
                }
                if a > upper || b > upper {
                    return None;
                }
                for (j, e) in exits {
                    if counts[k][p.gray()[j] as usize] == upper {
                        marks.push((e, true));
                    }
                }
            }
            let (_, color_regions) =
                p.groups(|a, b, e| p.gray()[a] == p.gray()[b] && walls[e] != Some(true));
            for region in color_regions {
                let sizes: BTreeSet<_> = region.iter().filter_map(|&i| numbers[ids[i]]).collect();
                let reserved = sizes.iter().sum::<usize>();
                if reserved > region.len() {
                    return None;
                }
                for n in sizes {
                    if n <= region.len() - reserved {
                        continue;
                    }
                    let required: Vec<_> = region
                        .iter()
                        .copied()
                        .filter(|&i| numbers[ids[i]] == Some(n))
                        .collect();
                    if required.len() > n {
                        return None;
                    }
                    for &a in &required {
                        for &(b, e) in &p.adjacent[a] {
                            if b > a && walls[e].is_none() && required.binary_search(&b).is_ok() {
                                marks.push((e, false));
                            }
                        }
                    }
                }
            }
            for v in &p.vertices {
                let n = v.iter().filter(|&&e| walls[e] == Some(true)).count();
                let unknown: Vec<_> = v.iter().copied().filter(|&e| walls[e].is_none()).collect();
                if unknown.is_empty() && n == 1 {
                    return None;
                }
                if unknown.len() == 1 && n <= 1 {
                    marks.push((unknown[0], n == 1));
                }
            }
            if marks.is_empty() {
                let numbers = ids.iter().map(|&k| numbers[k]).collect();
                let constraints = Self::finish(p, walls.clone(), groups, ids, numbers)?;
                marks = constraints.geometric_marks(p, &mut geometry_budget)?;
                if marks.is_empty() {
                    return Some(constraints);
                }
            }
            for (e, v) in marks {
                if walls[e].is_some_and(|w| w != v) {
                    return None;
                }
                walls[e] = Some(v);
            }
        }
    }

    // Independent geometric propagation. For a numbered partial block,
    // an isometry must map its required cells into one connected common
    // region of at least the required size. Every real block is contained
    // in one of these regions.
    fn geometric_marks(&self, p: &Puzzle, budget: &mut usize) -> Option<Vec<(usize, bool)>> {
        if p.len() > 225 || *budget == 0 {
            return Some(Vec::new());
        }
        let (tile_ids, tiles) =
            p.groups(|a, c, e| p.gray()[a] == p.gray()[c] && self.walls[e] != Some(true));
        let mut targets: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .filter_map(|(k, group)| self.numbers[group[0]].map(|n| (n, k)))
            .filter(|&(n, k)| n >= 3 && self.groups[k].len() < 2 * n)
            .collect();
        targets.sort_unstable_by_key(|&(n, k)| (std::cmp::Reverse(self.groups[k].len()), n, k));
        for (n, k) in targets {
            if *budget == 0 {
                break;
            }
            let group = &self.groups[k];
            if group
                .iter()
                .all(|&a| p.adjacent[a].iter().all(|&(_, e)| self.walls[e].is_some()))
            {
                continue;
            }
            let root = *group
                .iter()
                .min_by_key(|&&i| tiles[tile_ids[i]].len())
                .unwrap();
            let color = p.gray()[root];
            let source = &tiles[tile_ids[root]];
            if source.len() < n {
                return None;
            }
            let mut compatible = vec![true; self.groups.len()];
            for &a in group {
                for &(j, e) in &p.adjacent[a] {
                    if self.walls[e] == Some(true) {
                        compatible[self.ids[j]] = false;
                    }
                }
            }
            let valid =
                |i: usize| compatible[self.ids[i]] && self.numbers[i].is_none_or(|m| m == n);
            let mut partner_tiles = BTreeSet::new();
            for &a in source {
                if valid(a) {
                    for &(j, e) in &p.adjacent[a] {
                        if p.gray()[j] != color && self.walls[e] != Some(true) && valid(j) {
                            partner_tiles.insert(tile_ids[j]);
                        }
                    }
                }
            }
            let mut possible = vec![false; p.len()];
            let mut mandatory = vec![true; p.len()];
            let mut count = 0;
            let mut work = 0;
            let (rx, ry) = ((root % p.w()) as i32, (root / p.w()) as i32);
            let mut complete = true;
            'anchors: for tile in partner_tiles {
                if tiles[tile].len() < n {
                    continue;
                }
                for &anchor in &tiles[tile] {
                    if !valid(anchor) {
                        continue;
                    }
                    let (ax, ay) = ((anchor % p.w()) as i32, (anchor / p.w()) as i32);
                    for direction in 0..8 {
                        work += source.len();
                        if work > 24_000.min(*budget) {
                            complete = false;
                            break 'anchors;
                        }
                        let mut mapping = vec![None; p.len()];
                        for &i in source {
                            if !valid(i) {
                                continue;
                            }
                            let (x, y) = ((i % p.w()) as i32 - rx, (i / p.w()) as i32 - ry);
                            if x.unsigned_abs() as usize + y.unsigned_abs() as usize >= n {
                                continue;
                            }
                            let (dx, dy) = crate::polyomino::transform((x, y), direction);
                            let (x, y) = (ax + dx, ay + dy);
                            if x < 0 || y < 0 || x >= p.w() as i32 || y >= p.h() as i32 {
                                continue;
                            }
                            let j = y as usize * p.w() + x as usize;
                            if tile_ids[j] == tile && valid(j) {
                                mapping[i] = Some(j);
                            }
                        }
                        if mapping[root].is_none() {
                            continue;
                        }
                        let mut reached = vec![false; p.len()];
                        let mut q = vec![root];
                        reached[root] = true;
                        let mut head = 0;
                        while head < q.len() {
                            let a = q[head];
                            head += 1;
                            for &(j, e) in &p.adjacent[a] {
                                if let Some(c) = mapping[j] {
                                    if !reached[j]
                                        && self.walls[e] != Some(true)
                                        && p.adjacent[mapping[a].unwrap()]
                                            .iter()
                                            .any(|&(i, f)| i == c && self.walls[f] != Some(true))
                                    {
                                        reached[j] = true;
                                        q.push(j);
                                    }
                                }
                            }
                        }
                        if q.len() < n {
                            continue;
                        }
                        let mut required = Vec::new();
                        let mut viable = true;
                        for &i in group {
                            if p.gray()[i] == color {
                                if !reached[i] {
                                    viable = false;
                                    break;
                                }
                                required.push(i);
                            } else if let Some(&a) = q.iter().find(|&&a| mapping[a] == Some(i)) {
                                required.push(a);
                            } else {
                                viable = false;
                                break;
                            }
                        }
                        if !viable {
                            continue;
                        }
                        required.sort_unstable();
                        required.dedup();
                        if required.len() > n {
                            continue;
                        }
                        if required.len() == n {
                            q.retain(|i| required.binary_search(i).is_ok());
                        } else if q.len() == n {
                            required = q.clone();
                        }
                        let mut upper = vec![false; p.len()];
                        for &i in &q {
                            upper[i] = true;
                            upper[mapping[i].unwrap()] = true;
                        }
                        if !q.iter().any(|&i| {
                            p.adjacent[i].iter().any(|&(j, e)| {
                                p.gray()[j] != color && upper[j] && self.walls[e] != Some(true)
                            })
                        }) {
                            continue;
                        }
                        let mut lower = vec![false; p.len()];
                        for i in required {
                            lower[i] = true;
                            lower[mapping[i].unwrap()] = true;
                        }
                        for i in 0..p.len() {
                            possible[i] |= upper[i];
                            mandatory[i] &= lower[i];
                        }
                        count += 1;
                    }
                }
            }
            *budget = budget.saturating_sub(work);
            if !complete {
                continue;
            }
            if count == 0 {
                return None;
            }
            let mut marks = Vec::new();
            for (e, &(a, c)) in p.edges().iter().enumerate() {
                if self.walls[e].is_some() {
                    continue;
                }
                if mandatory[a] && mandatory[c] {
                    marks.push((e, false));
                } else if (mandatory[a] && !possible[c]) || (mandatory[c] && !possible[a]) {
                    marks.push((e, true));
                }
            }
            if !marks.is_empty() {
                return Some(marks);
            }
        }
        Some(Vec::new())
    }

    fn permits(&self, p: &Puzzle, cells: &[usize]) -> bool {
        let region = self.regions[cells[0]];
        let size = cells.len() / 2;
        if size > self.slack[region]
            && self.clues_by_size[region]
                .get(&size)
                .is_none_or(|required| required.iter().any(|i| cells.binary_search(i).is_err()))
        {
            return false;
        }
        cells.iter().all(|&i| {
            p.adjacent[i].iter().all(|&(j, e)| match self.walls[e] {
                Some(v) => v == cells.binary_search(&j).is_err(),
                None => true,
            })
        })
    }
}

fn connected(p: &Puzzle, cells: &[usize]) -> bool {
    let mut q = vec![cells[0]];
    let mut head = 0;
    while head < q.len() {
        let i = q[head];
        head += 1;
        for &(j, _) in &p.adjacent[i] {
            if cells.binary_search(&j).is_ok() && !q.contains(&j) {
                q.push(j);
            }
        }
    }
    q.len() == cells.len()
}

// Necessary capacity check for the remaining monochrome regions.
// Every block transfers an equal number of cells across one of these
// contacts. This relaxation ignores its geometry.
fn contact_capacity(
    p: &Puzzle,
    tiles: &[Vec<usize>],
    contacts: &[Vec<usize>],
    used: &[usize],
) -> bool {
    let active: Vec<_> = (0..tiles.len())
        .filter(|&i| used[tiles[i][0]] == usize::MAX)
        .collect();
    for &i in &active {
        if contacts[i].iter().map(|&j| tiles[j].len()).sum::<usize>() < tiles[i].len() {
            return false;
        }
    }
    // The inexpensive individual capacities suffice for isolated pairs.
    if active.len() > 64 || active.len() < 4 || active.iter().all(|&i| contacts[i].len() == 1) {
        return true;
    }
    let n = active.len();
    let source = n;
    let sink = n + 1;
    let mut index = vec![usize::MAX; tiles.len()];
    for (k, &i) in active.iter().enumerate() {
        index[i] = k;
    }
    let mut capacity = vec![vec![0usize; n + 2]; n + 2];
    let mut required = 0;
    for (k, &i) in active.iter().enumerate() {
        if p.gray()[tiles[i][0]] {
            capacity[k][sink] = tiles[i].len();
        } else {
            capacity[source][k] = tiles[i].len();
            required += tiles[i].len();
            for &j in &contacts[i] {
                capacity[k][index[j]] = tiles[i].len().min(tiles[j].len());
            }
        }
    }
    while required > 0 {
        let mut previous = vec![usize::MAX; n + 2];
        previous[source] = source;
        let mut q = vec![source];
        let mut head = 0;
        while head < q.len() && previous[sink] == usize::MAX {
            let i = q[head];
            head += 1;
            for (j, v) in previous.iter_mut().enumerate() {
                if *v == usize::MAX && capacity[i][j] > 0 {
                    *v = i;
                    q.push(j);
                }
            }
        }
        if previous[sink] == usize::MAX {
            return false;
        }
        let mut size = required;
        let mut j = sink;
        while j != source {
            let i = previous[j];
            size = size.min(capacity[i][j]);
            j = i;
        }
        j = sink;
        while j != source {
            let i = previous[j];
            capacity[i][j] -= size;
            capacity[j][i] += size;
            j = i;
        }
        required -= size;
    }
    true
}
#[derive(Clone)]
struct Cached {
    blocked: Vec<usize>,
    choices: Vec<Vec<usize>>,
}
#[derive(Clone, Copy)]
struct PairFit<'a> {
    reachable: &'a [usize],
    mapping: &'a [usize],
    required_cells: &'a [usize],
    number: Option<usize>,
    cap: usize,
    start: u64,
    allowance: u64,
    slack: [usize; 2],
}
struct Search<'a> {
    p: &'a Puzzle,
    constraints: Constraints,
    max: usize,
    limit: u64,
    result: Count,
    cache: Vec<Option<Cached>>,
    impossible: BTreeSet<Vec<u64>>,
    dependencies: Option<(Vec<usize>, Vec<Vec<usize>>)>,
    failed: Vec<Option<(u64, usize, u64)>>,
    edge_depth: u8,
    list_depth: u8,
}
struct ExactCover {
    choices: Vec<Vec<usize>>,
    by_cell: Vec<Vec<usize>>,
    known: Vec<usize>,
}
struct CoverState {
    active: Vec<bool>,
    counts: Vec<usize>,
    occupied: Vec<u64>,
}

type Stream<'a> = (&'a mut [usize], &'a mut Vec<Vec<usize>>);

struct CandidateSink<'a> {
    unique: BTreeSet<Vec<usize>>,
    stream: Option<Stream<'a>>,
}

impl CandidateSink<'_> {
    fn emit(&mut self, search: &mut Search<'_>, cells: Vec<usize>) -> Option<()> {
        if !self.unique.insert(cells.clone()) {
            return Some(());
        }
        if let Some((used, blocks)) = self.stream.as_mut() {
            if search.supported(&cells, used) {
                for &i in &cells {
                    used[i] = blocks.len();
                }
                blocks.push(cells);
                search.visit(used, blocks);
                for i in blocks.pop().unwrap() {
                    used[i] = usize::MAX;
                }
            }
            if search.stopped() {
                return None;
            }
        }
        Some(())
    }
}

impl<'a> Search<'a> {
    fn new(
        p: &'a Puzzle,
        constraints: Constraints,
        max: usize,
        node_limit: u64,
        edge_depth: u8,
    ) -> Self {
        let dependencies = if p.len() <= 400 {
            let (ids, tiles) = p
                .groups(|a, b, e| p.gray()[a] == p.gray()[b] && constraints.walls[e] != Some(true));
            let mut contacts = vec![BTreeSet::new(); tiles.len()];
            for (e, &(a, b)) in p.edges().iter().enumerate() {
                if p.gray()[a] != p.gray()[b] && constraints.walls[e] != Some(true) {
                    contacts[ids[a]].insert(ids[b]);
                    contacts[ids[b]].insert(ids[a]);
                }
            }
            let relevant = tiles
                .iter()
                .enumerate()
                .map(|(k, tile)| {
                    let mut cells = tile.clone();
                    for &j in &contacts[k] {
                        cells.extend(&tiles[j]);
                    }
                    cells.sort_unstable();
                    cells
                })
                .collect();
            Some((ids, relevant))
        } else {
            None
        };
        Self {
            p,
            constraints,
            max,
            limit: node_limit,
            result: Count {
                solutions: 0,
                first: None,
                exhausted: false,
                nodes: 0,
                depth: 0,
            },
            cache: (0..p.len()).map(|_| None).collect(),
            impossible: BTreeSet::new(),
            dependencies,
            failed: vec![None; p.len()],
            edge_depth,
            list_depth: 0,
        }
    }
    fn tick(&mut self) -> bool {
        if self.result.nodes >= self.limit {
            self.result.exhausted = true;
            false
        } else {
            self.result.nodes += 1;
            true
        }
    }
    fn stopped(&self) -> bool {
        self.result.exhausted || self.result.solutions >= self.max
    }
    // The usual puzzle has fewer than 128 cells in an overlap. Use a
    // compact set for this case, allocating cell vectors only for blocks
    // that survive the geometry and clue checks.
    fn grow_mask(&mut self, fit: PairFit<'_>, result: &mut CandidateSink<'_>) -> Option<()> {
        let p = self.p;
        let mut adjacency = vec![0u128; fit.reachable.len()];
        let mut contacts = vec![0u128; fit.reachable.len()];
        let mut clues = Vec::new();
        let mut required = 0u128;
        let mut numbered = [0u128; 2];
        for (index, &i) in fit.reachable.iter().enumerate() {
            let other = fit.mapping[i];
            clues.push(self.constraints.numbers[i].or(self.constraints.numbers[other]));
            if self.constraints.numbers[i].is_some() {
                numbered[0] |= 1u128 << index;
            }
            if self.constraints.numbers[other].is_some() {
                numbered[1] |= 1u128 << index;
            }
            if fit.required_cells.binary_search(&i).is_ok() {
                required |= 1u128 << index;
            }
            for &(j, e) in &p.adjacent[i] {
                if let Ok(k) = fit.reachable.binary_search(&j) {
                    if self.constraints.walls[e] != Some(true)
                        && p.adjacent[other].iter().any(|&(c, f)| {
                            c == fit.mapping[j] && self.constraints.walls[f] != Some(true)
                        })
                    {
                        adjacency[index] |= 1u128 << k;
                    }
                }
                if let Some(k) = fit.reachable.iter().position(|&k| fit.mapping[k] == j) {
                    if self.constraints.walls[e] != Some(true) {
                        contacts[index] |= 1u128 << k;
                    }
                }
            }
        }
        let mut allowed_by_number = std::collections::BTreeMap::new();
        for n in clues.iter().flatten() {
            allowed_by_number.entry(*n).or_insert_with(|| {
                clues.iter().enumerate().fold(0u128, |mask, (i, &v)| {
                    mask | if v.is_none_or(|v| v == *n) {
                        1u128 << i
                    } else {
                        0
                    }
                })
            });
        }
        crate::polyomino::visit_masks(
            required,
            &adjacency,
            fit.number.unwrap_or(fit.required_cells.len()),
            |mask| {
                let size = mask.count_ones() as usize;
                if self.result.nodes - fit.start >= fit.allowance || !self.tick() {
                    return None;
                }
                let mut bits = mask;
                let mut number = fit.number;
                let mut valid = true;
                let mut adjacent = 0u128;
                let mut contact = false;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if let Some(n) = clues[i] {
                        if n < size || n > fit.cap || number.is_some_and(|m| n != m) {
                            valid = false;
                            break;
                        }
                        number = Some(n);
                    }
                    adjacent |= adjacency[i];
                    contact |= contacts[i] & mask != 0;
                }
                if !valid {
                    return Some(0);
                }
                if contact
                    && number.is_none_or(|n| n == size)
                    && (0..2).all(|i| size <= fit.slack[i] || mask & numbered[i] != 0)
                {
                    let mut reached = 1u128 << mask.trailing_zeros();
                    let mut fringe = reached;
                    while fringe != 0 {
                        let i = fringe.trailing_zeros() as usize;
                        fringe &= fringe - 1;
                        let growth = adjacency[i] & mask & !reached;
                        reached |= growth;
                        fringe |= growth;
                    }
                    if reached == mask {
                        let mut cells = Vec::with_capacity(2 * size);
                        let mut bits = mask;
                        while bits != 0 {
                            let i = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let a = fit.reachable[i];
                            cells.extend([a, fit.mapping[a]]);
                        }
                        cells.sort_unstable();
                        if self.constraints.permits(p, &cells) {
                            result.emit(self, cells)?;
                        }
                    }
                }
                if size < fit.cap && number.is_none_or(|n| size < n) {
                    let mut expansion = adjacent & !mask;
                    if let Some(n) = number {
                        if let Some(&allowed) = allowed_by_number.get(&n) {
                            expansion &= allowed;
                        }
                    }
                    let mut valid = expansion;
                    while expansion != 0 {
                        let i = expansion.trailing_zeros() as usize;
                        expansion &= expansion - 1;
                        if clues[i].is_some_and(|n| n <= size || n > fit.cap) {
                            valid &= !(1u128 << i);
                        }
                    }
                    Some(valid)
                } else {
                    Some(0)
                }
            },
        )
    }
    /// Decide membership cell by cell in one overlap. The paired cell
    /// is decided simultaneously; open groups and walls become bit
    /// implications and exclusions. A complete block can be passed
    /// directly to the remaining-board search.
    fn split_mask(&mut self, fit: PairFit<'_>, sink: &mut CandidateSink<'_>) -> Option<()> {
        use crate::polyomino::{MaskConstraints, MaskRange};
        let p = self.p;
        let mut index = vec![None; p.len()];
        let mut must = 0;
        let len = fit.reachable.len();
        for (i, &a) in fit.reachable.iter().enumerate() {
            index[a] = Some(i);
            index[fit.mapping[a]] = Some(i);
            if fit.required_cells.binary_search(&a).is_ok() {
                must |= 1u128 << i;
            }
        }
        let mut graph = MaskConstraints {
            adjacency: vec![0; len],
            contacts: vec![0; len],
            requirements: vec![0; len],
            forbidden: vec![0; len],
            clues: vec![None; len],
        };
        let mut numbered = [0u128; 2];
        for (i, &a) in fit.reachable.iter().enumerate() {
            let bit = 1u128 << i;
            let partner = fit.mapping[a];
            graph.clues[i] = self.constraints.numbers[a].or(self.constraints.numbers[partner]);
            let region = self.constraints.regions[a];
            if let Some(n) = graph.clues[i].filter(|&n| n > self.constraints.slack[region]) {
                if let Some(required) = self.constraints.clues_by_size[region].get(&n) {
                    for &j in required {
                        if let Some(j) = index[j] {
                            graph.requirements[i] |= 1u128 << j;
                        } else {
                            graph.forbidden[i] |= bit;
                        }
                    }
                }
            }

            for (side, cell) in [a, partner].into_iter().enumerate() {
                if self.constraints.numbers[cell].is_some() {
                    numbered[side] |= bit;
                }
                for &j in &self.constraints.groups[self.constraints.ids[cell]] {
                    if let Some(j) = index[j] {
                        graph.requirements[i] |= 1u128 << j;
                    } else {
                        graph.forbidden[i] |= bit;
                    }
                }
                for &(j, e) in &p.adjacent[cell] {
                    let Some(j_index) = index[j] else { continue };
                    if self.constraints.walls[e] == Some(true) {
                        graph.forbidden[i] |= 1u128 << j_index;
                    } else if p.gray()[cell] != p.gray()[j] {
                        graph.contacts[i] |= 1u128 << j_index;
                    } else if side == 0
                        && p.adjacent[partner].iter().any(|&(x, f)| {
                            x == fit.mapping[j] && self.constraints.walls[f] != Some(true)
                        })
                    {
                        graph.adjacency[i] |= 1u128 << j_index;
                    }
                }
            }
        }
        let may = if len == 128 {
            u128::MAX
        } else {
            (1u128 << len) - 1
        };
        let mut stack = vec![MaskRange {
            must,
            may,
            minimum: fit.number.unwrap_or(fit.required_cells.len()),
            maximum: fit.number.unwrap_or(fit.cap),
        }];
        while let Some(range) = stack.pop() {
            if self.stopped() || self.result.nodes - fit.start >= fit.allowance || !self.tick() {
                return None;
            }
            let Some(range) = graph.restrict(range) else {
                continue;
            };
            if (0..2).any(|i| range.minimum > fit.slack[i] && range.may & numbered[i] == 0) {
                continue;
            }
            if let Some((inside, outside)) = graph.split(range) {
                stack.push(outside);
                stack.push(inside);
            } else {
                let size = range.must.count_ones() as usize;
                if (0..2).any(|i| size > fit.slack[i] && range.must & numbered[i] == 0) {
                    continue;
                }
                let mut cells = Vec::with_capacity(size * 2);
                let mut bits = range.must;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let a = fit.reachable[i];
                    cells.extend([a, fit.mapping[a]]);
                }
                cells.sort_unstable();
                if self.constraints.permits(p, &cells) {
                    sink.emit(self, cells)?;
                }
            }
        }
        Some(())
    }
    fn reserved_masks(&mut self, fit: PairFit<'_>, sink: &mut CandidateSink<'_>) -> Option<()> {
        let region = self.constraints.regions[fit.required_cells[0]];
        let slack = self.constraints.slack[region];
        if slack >= fit.required_cells.len() {
            self.grow_mask(
                PairFit {
                    cap: slack.min(fit.cap),
                    ..fit
                },
                sink,
            )?;
        }
        let sizes = self.constraints.clues_by_size[region].clone();
        for (size, cells) in sizes {
            if size <= slack || size > fit.cap || size < fit.required_cells.len() {
                continue;
            }
            let mut required = fit.required_cells.to_vec();
            let mut possible = true;
            for cell in cells {
                if let Some(&i) = fit
                    .reachable
                    .iter()
                    .find(|&&i| i == cell || fit.mapping[i] == cell)
                {
                    required.push(i);
                } else {
                    possible = false;
                    break;
                }
            }
            if possible {
                required.sort_unstable();
                required.dedup();
                if required.len() <= size {
                    let fit = PairFit {
                        required_cells: &required,
                        number: Some(size),
                        cap: size,
                        ..fit
                    };
                    self.split_mask(fit, sink)?;
                }
            }
        }
        Some(())
    }

    // Grow the two congruent halves together. A fixed isometry determines
    // the partner of every source cell, so impossible shapes never enter
    // the connected-set frontier.
    fn paired_candidates(
        &mut self,
        used: &[usize],
        pivot: usize,
        tile: &[usize],
        bound: usize,
        allowance: u64,
        stream: Option<Stream<'_>>,
    ) -> Option<Vec<Vec<usize>>> {
        let start = self.result.nodes;
        let p = self.p;
        let color = p.gray()[pivot];
        let clue = self.constraints.numbers[pivot];
        let mut result = CandidateSink {
            unique: BTreeSet::new(),
            stream,
        };
        let (px, py) = ((pivot % p.w()) as i32, (pivot / p.w()) as i32);
        let mut distance = vec![usize::MAX; p.len()];
        let mut reachable = Vec::new();
        for &i in tile {
            for &(j, _) in &p.adjacent[i] {
                if used[j] == usize::MAX && p.gray()[j] != color && distance[j] == usize::MAX {
                    distance[j] = 0;
                    reachable.push(j);
                }
            }
        }
        let mut head = 0;
        while head < reachable.len() {
            let i = reachable[head];
            head += 1;
            if distance[i] + 1 >= bound {
                continue;
            }
            for &(j, _) in &p.adjacent[i] {
                if used[j] == usize::MAX && p.gray()[j] != color && distance[j] == usize::MAX {
                    distance[j] = distance[i] + 1;
                    reachable.push(j);
                }
            }
        }
        let (ids, components) = p.groups(|a, b, e| {
            used[a] == usize::MAX
                && used[b] == usize::MAX
                && p.gray()[a] == p.gray()[b]
                && self.constraints.walls[e] != Some(true)
        });
        let slack: Vec<_> = components
            .iter()
            .map(|cells| {
                let sizes: BTreeSet<_> = cells
                    .iter()
                    .filter_map(|&i| self.constraints.numbers[i])
                    .collect();
                cells.len().saturating_sub(sizes.iter().sum::<usize>())
            })
            .collect();
        for anchor in reachable {
            if used[anchor] != usize::MAX || p.gray()[anchor] == color {
                continue;
            }
            let other_clue = self.constraints.numbers[anchor];
            let slack = [slack[ids[pivot]], slack[ids[anchor]]];
            if clue.zip(other_clue).is_some_and(|(a, b)| a != b) {
                continue;
            }
            let required = clue.or(other_clue);
            if required.is_some_and(|n| n > bound) {
                continue;
            }
            let (ax, ay) = ((anchor % p.w()) as i32, (anchor / p.w()) as i32);
            let mut seen_maps = BTreeSet::new();
            for direction in 0..8 {
                if self.result.nodes - start >= allowance || !self.tick() {
                    return None;
                }
                let mut mapping = vec![usize::MAX; p.len()];
                for &i in tile {
                    let (x, y) = ((i % p.w()) as i32 - px, (i / p.w()) as i32 - py);
                    if x.unsigned_abs() as usize + y.unsigned_abs() as usize >= bound {
                        continue;
                    }
                    let (dx, dy) = crate::polyomino::transform((x, y), direction);
                    let (x, y) = (ax + dx, ay + dy);
                    if x < 0 || y < 0 || x >= p.w() as i32 || y >= p.h() as i32 {
                        continue;
                    }
                    let j = y as usize * p.w() + x as usize;
                    if used[j] != usize::MAX || p.gray()[j] == color {
                        continue;
                    }
                    let a = self.constraints.numbers[i];
                    let b = self.constraints.numbers[j];
                    if a.zip(b).is_some_and(|(a, b)| a != b)
                        || required.is_some_and(|n| a.or(b).is_some_and(|m| m != n))
                        || a.or(b).is_some_and(|n| n > bound)
                    {
                        continue;
                    }
                    mapping[i] = j;
                }
                let mut reachable = vec![pivot];
                let mut present = vec![false; p.len()];
                present[pivot] = true;
                let mut head = 0;
                while head < reachable.len() {
                    let i = reachable[head];
                    head += 1;
                    for &(j, e) in &p.adjacent[i] {
                        if mapping[j] != usize::MAX
                            && !present[j]
                            && self.constraints.walls[e] != Some(true)
                            && p.adjacent[mapping[i]].iter().any(|&(c, f)| {
                                c == mapping[j] && self.constraints.walls[f] != Some(true)
                            })
                        {
                            present[j] = true;
                            reachable.push(j);
                        }
                    }
                }
                let allowed_source = reachable
                    .iter()
                    .filter_map(|&i| self.constraints.numbers[i])
                    .max()
                    .unwrap_or(0)
                    .max(slack[0]);
                let allowed_partner = reachable
                    .iter()
                    .filter_map(|&i| self.constraints.numbers[mapping[i]])
                    .max()
                    .unwrap_or(0)
                    .max(slack[1]);
                let cap = bound
                    .min(reachable.len())
                    .min(allowed_source)
                    .min(allowed_partner);
                if required.is_some_and(|n| n > cap) {
                    continue;
                }
                // The two halves must touch even before restricting their size.
                let partner: BTreeSet<_> = reachable.iter().map(|&i| mapping[i]).collect();
                if !reachable
                    .iter()
                    .any(|&i| p.adjacent[i].iter().any(|&(j, _)| partner.contains(&j)))
                {
                    continue;
                }
                reachable.sort_unstable();
                if !seen_maps.insert(
                    reachable
                        .iter()
                        .map(|&i| (i, mapping[i]))
                        .collect::<Vec<_>>(),
                ) {
                    continue;
                }
                let mut required_cells = Vec::new();
                let mut valid = true;
                for &i in &self.constraints.groups[self.constraints.ids[pivot]] {
                    if p.gray()[i] == color {
                        if !present[i] {
                            valid = false;
                            break;
                        }
                        required_cells.push(i);
                    } else if let Some(&j) = reachable.iter().find(|&&j| mapping[j] == i) {
                        required_cells.push(j);
                    } else {
                        valid = false;
                        break;
                    }
                }
                if !valid {
                    continue;
                }
                if let Some(n) = required {
                    for (side, component) in [ids[pivot], ids[anchor]].into_iter().enumerate() {
                        if slack[side] >= n {
                            continue;
                        }
                        let local: Vec<_> = components[component]
                            .iter()
                            .copied()
                            .filter(|&i| self.constraints.numbers[i] == Some(n))
                            .collect();
                        if local.is_empty() {
                            valid = false;
                            break;
                        }
                        for cell in local {
                            if side == 0 {
                                if !present[cell] {
                                    valid = false;
                                    break;
                                }
                                required_cells.push(cell);
                            } else if let Some(&i) = reachable.iter().find(|&&i| mapping[i] == cell)
                            {
                                required_cells.push(i);
                            } else {
                                valid = false;
                                break;
                            }
                        }
                        if !valid {
                            break;
                        }
                    }
                }
                if !valid {
                    continue;
                }
                if let Some(n) = required
                    .filter(|&n| n > self.constraints.slack[self.constraints.regions[pivot]])
                {
                    let Some(cells) =
                        self.constraints.clues_by_size[self.constraints.regions[pivot]].get(&n)
                    else {
                        continue;
                    };
                    for &cell in cells {
                        if p.gray()[cell] == color {
                            if !present[cell] {
                                valid = false;
                                break;
                            }
                            required_cells.push(cell);
                        } else if let Some(&i) = reachable.iter().find(|&&i| mapping[i] == cell) {
                            required_cells.push(i);
                        } else {
                            valid = false;
                            break;
                        }
                    }
                    if !valid {
                        continue;
                    }
                }
                required_cells.sort_unstable();
                required_cells.dedup();
                let start_size = required_cells.len();
                if start_size > cap || required.is_some_and(|n| n < start_size) {
                    continue;
                }
                if let Some(n) = required {
                    let missing = reachable.len() - n;
                    let options: Vec<_> = reachable
                        .iter()
                        .copied()
                        .filter(|i| required_cells.binary_search(i).is_err())
                        .collect();
                    let combinations = (0..missing.min(6)).fold(1u64, |count, i| {
                        count.saturating_mul((options.len() - i) as u64) / (i as u64 + 1)
                    });
                    if missing <= 5
                        && missing < n.saturating_sub(start_size)
                        && combinations <= allowance.saturating_sub(self.result.nodes - start)
                    {
                        let mut indices: Vec<_> = (0..missing).collect();
                        loop {
                            if self.result.nodes - start >= allowance || !self.tick() {
                                return None;
                            }
                            let cells: Vec<_> = reachable
                                .iter()
                                .copied()
                                .filter(|i| !indices.iter().any(|&j| options[j] == *i))
                                .collect();
                            if !cells.iter().any(|&i| {
                                [i, mapping[i]]
                                    .iter()
                                    .any(|&j| self.constraints.numbers[j].is_some_and(|m| m != n))
                            }) && connected(p, &cells)
                                && cells.iter().any(|&i| {
                                    p.adjacent[i]
                                        .iter()
                                        .any(|&(j, _)| cells.iter().any(|&k| mapping[k] == j))
                                })
                            {
                                let mut block = cells.clone();
                                block.extend(cells.iter().map(|&i| mapping[i]));
                                block.sort_unstable();
                                if self.constraints.permits(p, &block) {
                                    result.emit(self, block)?;
                                }
                            }
                            let Some(last) = (0..missing)
                                .rev()
                                .find(|&i| indices[i] < options.len() - missing + i)
                            else {
                                break;
                            };
                            indices[last] += 1;
                            for i in last + 1..missing {
                                indices[i] = indices[i - 1] + 1;
                            }
                        }
                        continue;
                    }
                }
                if reachable.len() <= 128 {
                    let fit = PairFit {
                        reachable: &reachable,
                        mapping: &mapping,
                        required_cells: &required_cells,
                        number: required,
                        cap,
                        start,
                        allowance,
                        slack,
                    };
                    let global_slack = self.constraints.slack[self.constraints.regions[pivot]];
                    if required.is_none() && global_slack <= 8 && global_slack < cap {
                        self.reserved_masks(fit, &mut result)?;
                    } else if result.stream.is_some() || required.is_some_and(|n| n >= 7) {
                        self.split_mask(fit, &mut result)?;
                    } else {
                        self.grow_mask(fit, &mut result)?;
                    }
                    continue;
                }
                let mut frontier = BTreeSet::from([required_cells]);
                for size in start_size..=cap {
                    let mut next = BTreeSet::new();
                    for cells in frontier {
                        if self.result.nodes - start >= allowance || !self.tick() {
                            return None;
                        }
                        let number = required.or_else(|| {
                            cells.iter().find_map(|&i| {
                                self.constraints.numbers[i].or(p.clues()[mapping[i]].size())
                            })
                        });
                        if cells.iter().any(|&i| {
                            [i, mapping[i]].iter().any(|&j| {
                                p.clues()[j]
                                    .size()
                                    .is_some_and(|n| n < size || Some(n) != number)
                            })
                        }) {
                            continue;
                        }
                        if number.is_none_or(|n| n == size)
                            && cells.iter().any(|&i| {
                                p.adjacent[i]
                                    .iter()
                                    .any(|&(j, _)| cells.iter().any(|&k| mapping[k] == j))
                            })
                        {
                            let mut block = cells.clone();
                            block.extend(cells.iter().map(|&i| mapping[i]));
                            block.sort_unstable();
                            if self.constraints.permits(p, &block) && connected(p, &cells) {
                                result.emit(self, block)?;
                            }
                        }
                        if size < cap && number.is_none_or(|n| n > size) {
                            for &i in &cells {
                                for &(j, _) in &p.adjacent[i] {
                                    if !present[j]
                                        || cells.contains(&j)
                                        || [j, mapping[j]].iter().any(|&k| {
                                            self.constraints.numbers[k].is_some_and(|n| {
                                                n <= size || number.is_some_and(|m| m != n)
                                            })
                                        })
                                    {
                                        continue;
                                    }
                                    let mut expanded = cells.clone();
                                    expanded.push(j);
                                    expanded.sort_unstable();
                                    next.insert(expanded);
                                }
                            }
                        }
                    }
                    frontier = next;
                    if frontier.is_empty() {
                        break;
                    }
                }
            }
        }
        Some(result.unique.into_iter().collect())
    }
    fn candidates(
        &mut self,
        used: &[usize],
        pivot: usize,
        tile: &[usize],
        bound: usize,
        allowance: u64,
    ) -> Option<Vec<Vec<usize>>> {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        if let Some((ids, relevant)) = &self.dependencies {
            for &i in &relevant[ids[pivot]] {
                (used[i] != usize::MAX).hash(&mut hash);
            }
        } else {
            for &i in used {
                (i != usize::MAX).hash(&mut hash);
            }
        }
        let signature = hash.finish();
        if self.failed[pivot]
            .is_some_and(|(key, cap, work)| key == signature && cap == bound && work >= allowance)
        {
            return None;
        }
        let result = self.enumerate_candidates(used, pivot, tile, bound, allowance);
        if result.is_none() && !self.stopped() {
            self.failed[pivot] = Some((signature, bound, allowance));
        }
        result
    }
    fn enumerate_candidates(
        &mut self,
        used: &[usize],
        pivot: usize,
        tile: &[usize],
        bound: usize,
        allowance: u64,
    ) -> Option<Vec<Vec<usize>>> {
        let start = self.result.nodes;
        let p = self.p;
        let constraints = &self.constraints;
        let color = p.gray()[pivot];
        let fixed: Vec<_> = constraints.groups[constraints.ids[pivot]]
            .iter()
            .copied()
            .filter(|&i| p.gray()[i] == color)
            .collect();
        let other_fixed: Vec<_> = constraints.groups[constraints.ids[pivot]]
            .iter()
            .copied()
            .filter(|&i| p.gray()[i] != color)
            .collect();
        let known = constraints.numbers[pivot].is_some_and(|n| tile.len().saturating_sub(n) <= 3)
            || fixed.len() == bound
            || other_fixed.len() == bound;
        if bound > 5 && !known {
            if let Some(&root) = other_fixed.first() {
                // The two colors already belong to the same open group.
                // Enumerating from the smaller side gives an equivalent list.
                let mut seen = vec![false; p.len()];
                let mut other_tile = vec![root];
                seen[root] = true;
                let mut head = 0;
                while head < other_tile.len() && other_tile.len() < tile.len() {
                    let i = other_tile[head];
                    head += 1;
                    for &(j, e) in &p.adjacent[i] {
                        if !seen[j]
                            && used[j] == usize::MAX
                            && p.gray()[j] != color
                            && constraints.walls[e] != Some(true)
                        {
                            seen[j] = true;
                            other_tile.push(j);
                        }
                    }
                }
                if other_tile.len() < tile.len() {
                    other_tile.sort_unstable();
                    return self.paired_candidates(
                        used,
                        root,
                        &other_tile,
                        bound.min(other_tile.len()),
                        allowance,
                        None,
                    );
                }
            }
            return self.paired_candidates(used, pivot, tile, bound, allowance, None);
        }
        let mut result = BTreeSet::new();
        let nodes = &mut self.result.nodes;
        let exhausted = &mut self.result.exhausted;
        let mut spend = |_: usize| {
            if *nodes >= self.limit {
                *exhausted = true;
                return false;
            }
            if *nodes - start >= allowance {
                return false;
            }
            *nodes += 1;
            true
        };
        let min = fixed.len().max(other_fixed.len()).max(1);
        for size in min..=bound {
            if constraints.numbers[pivot].is_some_and(|n| n != size) {
                continue;
            }
            let allowed: Vec<_> = tile
                .iter()
                .copied()
                .filter(|&i| constraints.numbers[i].is_none_or(|n| n == size))
                .collect();
            let opposite: Vec<_> = (0..p.len())
                .filter(|&i| {
                    used[i] == usize::MAX
                        && p.gray()[i] != color
                        && constraints.numbers[i].is_none_or(|n| n == size)
                })
                .collect();
            let source = (allowed.as_slice(), fixed.as_slice());
            let partner = (opposite.as_slice(), other_fixed.as_slice());
            let (source, partner) = if other_fixed.len() == size && fixed.len() < size {
                (partner, source)
            } else {
                (source, partner)
            };
            result.extend(crate::polyomino::paired(
                p.w(),
                source,
                partner,
                size,
                &mut spend,
                |cells| constraints.permits(p, cells),
            )?);
        }
        Some(result.into_iter().collect())
    }
    fn visit(&mut self, used: &mut [usize], blocks: &mut Vec<Vec<usize>>) {
        self.result.depth = self
            .result
            .depth
            .max(blocks.len() as u32 + self.edge_depth as u32);
        let key: Vec<_> = used
            .chunks(64)
            .map(|chunk| {
                chunk.iter().enumerate().fold(0u64, |mask, (i, &v)| {
                    mask | (u64::from(v != usize::MAX) << i)
                })
            })
            .collect();
        if self.impossible.contains(&key) {
            return;
        }
        let before = self.result.solutions;
        self.visit_remaining(used, blocks);
        if !self.result.exhausted
            && self.result.solutions == before
            && self.impossible.len() < 100_000
        {
            self.impossible.insert(key);
        }
    }
    fn cached(&self, i: usize, used: &[usize]) -> Option<&Cached> {
        self.cache[i]
            .as_ref()
            .filter(|c| c.blocked.iter().all(|&j| used[j] != usize::MAX))
    }
    fn supported(&self, candidate: &Vec<usize>, used: &[usize]) -> bool {
        candidate.iter().all(|&i| {
            used[i] == usize::MAX
                && self
                    .cached(i, used)
                    .is_none_or(|c| c.choices.binary_search(candidate).is_ok())
        })
    }
    fn remember(&mut self, pivot: usize, used: &[usize], choices: &[Vec<usize>], local: bool) {
        // A directly enumerated block can only use its original
        // monochrome region and the opposite regions touching it.
        // Occupied cells elsewhere do not invalidate that enumeration.
        let blocked: Vec<_> =
            if let Some((ids, regions)) = self.dependencies.as_ref().filter(|_| local) {
                regions[ids[pivot]]
                    .iter()
                    .copied()
                    .filter(|&i| used[i] != usize::MAX)
                    .collect()
            } else {
                (0..used.len()).filter(|&i| used[i] != usize::MAX).collect()
            };
        if self.cache[pivot]
            .as_ref()
            .is_none_or(|c| c.blocked.len() >= blocked.len())
        {
            self.cache[pivot] = Some(Cached {
                blocked,
                choices: choices.to_vec(),
            });
        }
    }
    // Once all remaining cells have complete lists, their exact cover
    // can be searched without rebuilding the monochrome regions at each
    // recursion. The lists may be supersets, so the final verifier is
    // still used for every complete partition.
    fn cached_cover(
        &mut self,
        used: &mut [usize],
        blocks: &mut Vec<Vec<usize>>,
        available: &[usize],
    ) -> bool {
        if available.len() < 6 || available.iter().any(|&i| self.cached(i, used).is_none()) {
            return false;
        }
        let mut unique = BTreeSet::new();
        for &i in available {
            for candidate in &self.cached(i, used).unwrap().choices {
                unique.insert(candidate);
            }
        }
        let choices: Vec<_> = unique
            .into_iter()
            .filter(|c| self.supported(c, used))
            .cloned()
            .collect();
        let mut by_cell = vec![Vec::new(); self.p.len()];
        for (idx, cells) in choices.iter().enumerate() {
            for &i in cells {
                by_cell[i].push(idx);
            }
        }
        let mut state = CoverState {
            active: vec![true; choices.len()],
            counts: by_cell.iter().map(Vec::len).collect(),
            occupied: vec![0u64; self.p.len().div_ceil(64)],
        };
        for (i, &owner) in used.iter().enumerate() {
            if owner != usize::MAX {
                state.occupied[i / 64] |= 1u64 << (i % 64);
            }
        }
        let cover = ExactCover {
            choices,
            by_cell,
            known: available.to_vec(),
        };
        self.cover_visit(&cover, &mut state, used, blocks);
        true
    }

    fn cover_visit(
        &mut self,
        cover: &ExactCover,
        state: &mut CoverState,
        used: &mut [usize],
        blocks: &mut Vec<Vec<usize>>,
    ) {
        self.result.depth = self
            .result
            .depth
            .max(blocks.len() as u32 + self.edge_depth as u32);
        if self.stopped() || !self.tick() || self.impossible.contains(&state.occupied) {
            return;
        }
        let pivot = cover
            .known
            .iter()
            .copied()
            .filter(|&i| used[i] == usize::MAX)
            .min_by_key(|&i| state.counts[i]);
        let before = self.result.solutions;
        if let Some(pivot) = pivot {
            if state.counts[pivot] == 0 {
                return;
            }
            let mut disabled = Vec::new();
            for &idx in &cover.by_cell[pivot] {
                if self.stopped() {
                    break;
                }
                if !state.active[idx] {
                    continue;
                }
                let cells = &cover.choices[idx];
                // Removing overlapping placements updates every column
                // count once, and restoration exactly reverses the changes.
                for &i in cells {
                    used[i] = blocks.len();
                    state.occupied[i / 64] |= 1u64 << (i % 64);
                    for &other in &cover.by_cell[i] {
                        if state.active[other] {
                            state.active[other] = false;
                            disabled.push(other);
                            for &j in &cover.choices[other] {
                                state.counts[j] -= 1;
                            }
                        }
                    }
                }
                blocks.push(cells.clone());
                self.cover_visit(cover, state, used, blocks);
                blocks.pop();
                for &i in cells {
                    used[i] = usize::MAX;
                    state.occupied[i / 64] &= !(1u64 << (i % 64));
                }
                for other in disabled.drain(..) {
                    state.active[other] = true;
                    for &j in &cover.choices[other] {
                        state.counts[j] += 1;
                    }
                }
            }
        } else {
            let walls: Vec<_> = self
                .p
                .edges()
                .iter()
                .map(|&(a, c)| used[a] != used[c])
                .collect();
            if check_solution(self.p, &walls).is_ok() {
                self.result.solutions += 1;
                if self.result.first.is_none() {
                    self.result.first = Some(walls);
                }
            }
        }
        if !self.result.exhausted
            && self.result.solutions == before
            && self.impossible.len() < 100_000
        {
            self.impossible.insert(state.occupied.clone());
        }
    }
    // Complete placement lists also imply independent edge constraints:
    // cells common to every choice are in the block, and cells absent
    // from every choice cannot be in it. Propagate these constraints
    // before searching through a large list of similar placements.
    fn propagate_lists(
        &mut self,
        used: &mut [usize],
        blocks: &mut Vec<Vec<usize>>,
        available: &[usize],
    ) -> bool {
        if self.list_depth >= 2 || self.p.len() > 225 || self.result.nodes < 20_000 {
            return false;
        }
        let p = self.p;
        let mut walls = self.constraints.walls.clone();
        for (e, &(a, c)) in p.edges().iter().enumerate() {
            if used[a] != usize::MAX || used[c] != usize::MAX {
                walls[e] = Some(used[a] != used[c]);
            }
        }
        let mut changed = false;
        for &i in available {
            let Some(cache) = self.cached(i, used) else {
                continue;
            };
            if cache.choices.len() > 512 {
                continue;
            }
            let mut possible = vec![false; p.len()];
            let mut required = vec![true; p.len()];
            let mut any = false;
            for candidate in &cache.choices {
                if !self.supported(candidate, used) {
                    continue;
                }
                any = true;
                for &j in candidate {
                    possible[j] = true;
                }
                for (j, value) in required.iter_mut().enumerate() {
                    *value &= candidate.binary_search(&j).is_ok();
                }
            }
            if !any {
                return true;
            }
            for (e, &(a, c)) in p.edges().iter().enumerate() {
                let value = if required[a] && required[c] {
                    Some(false)
                } else if (required[a] && !possible[c]) || (required[c] && !possible[a]) {
                    Some(true)
                } else {
                    None
                };
                if let Some(v) = value {
                    if walls[e].is_some_and(|w| w != v) {
                        return true;
                    }
                    if walls[e].is_none() {
                        changed = true;
                        walls[e] = Some(v);
                    }
                }
            }
        }
        if !changed {
            return false;
        }
        if self.result.nodes + p.len() as u64 >= self.limit {
            self.result.nodes = self.limit;
            self.result.exhausted = true;
            return true;
        }
        self.result.nodes += p.len() as u64;
        let Some(constraints) = Constraints::propagate(p, walls) else {
            return true;
        };
        let mut child = Search::new(
            p,
            constraints,
            self.max - self.result.solutions,
            self.limit - self.result.nodes,
            self.edge_depth,
        );
        child.list_depth = self.list_depth + 1;
        child.cache = self.cache.clone();
        for cache in child.cache.iter_mut().flatten() {
            cache
                .choices
                .retain(|cells| child.constraints.permits(p, cells));
        }
        child.visit(used, blocks);
        self.result.nodes += child.result.nodes;
        self.result.depth = self.result.depth.max(child.result.depth);
        self.result.solutions += child.result.solutions;
        if self.result.first.is_none() {
            self.result.first = child.result.first;
        }
        self.result.exhausted |= child.result.exhausted;
        true
    }
    fn split_edge(
        &mut self,
        used: &mut [usize],
        blocks: &mut Vec<Vec<usize>>,
        pivot: usize,
    ) -> bool {
        if self.p.len() > 400 || self.edge_depth >= 2 {
            return false;
        }
        let p = self.p;
        let mut walls = self.constraints.walls.clone();
        // Already selected blocks have canonical internal and boundary edges.
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            if used[a] != usize::MAX || used[b] != usize::MAX {
                walls[e] = Some(used[a] != used[b]);
            }
        }
        let group = &self.constraints.groups[self.constraints.ids[pivot]];
        let edge = group
            .iter()
            .flat_map(|&i| p.adjacent[i].iter())
            .filter(|&&(j, e)| used[j] == usize::MAX && walls[e].is_none())
            .min_by_key(|&&(j, e)| {
                (
                    p.gray()[j] != p.gray()[pivot],
                    self.constraints.numbers[j].is_none(),
                    e,
                )
            })
            .map(|&(_, e)| e);
        let Some(edge) = edge else { return false };
        for value in [true, false] {
            if self.stopped() {
                break;
            }
            if self.result.nodes + p.len() as u64 >= self.limit {
                self.result.nodes = self.limit;
                self.result.exhausted = true;
                break;
            }
            self.result.nodes += p.len() as u64;
            let mut branch = walls.clone();
            branch[edge] = Some(value);
            let Some(constraints) = Constraints::propagate(p, branch) else {
                continue;
            };
            let mut child = Search::new(
                p,
                constraints,
                self.max - self.result.solutions,
                self.limit - self.result.nodes,
                self.edge_depth + 1,
            );
            child.list_depth = self.list_depth;
            child.visit(used, blocks);
            self.result.nodes += child.result.nodes;
            self.result.depth = self.result.depth.max(child.result.depth);
            self.result.solutions += child.result.solutions;
            if self.result.first.is_none() {
                self.result.first = child.result.first;
            }
            self.result.exhausted |= child.result.exhausted;
        }
        true
    }
    fn visit_remaining(&mut self, used: &mut [usize], blocks: &mut Vec<Vec<usize>>) {
        if self.stopped() || !self.tick() {
            return;
        }
        let p = self.p;
        let (_, regions) = p.groups(|a, b, e| {
            used[a] == usize::MAX
                && used[b] == usize::MAX
                && self.constraints.walls[e] != Some(true)
        });
        for region in &regions {
            if used[region[0]] == usize::MAX {
                let gray = region.iter().filter(|&&i| p.gray()[i]).count();
                if gray * 2 != region.len() {
                    return;
                }
                let sizes: BTreeSet<_> = region
                    .iter()
                    .filter_map(|&i| self.constraints.numbers[i])
                    .collect();
                if sizes.iter().sum::<usize>() > gray {
                    return;
                }
            }
        }
        let available: Vec<_> = (0..p.len()).filter(|&i| used[i] == usize::MAX).collect();
        if available.is_empty() {
            let walls: Vec<_> = p.edges().iter().map(|&(a, b)| used[a] != used[b]).collect();
            if check_solution(p, &walls).is_ok() {
                self.result.solutions += 1;
                if self.result.first.is_none() {
                    self.result.first = Some(walls);
                }
            }
            return;
        }
        if self.cached_cover(used, blocks, &available) {
            return;
        }
        let (ids, tiles) = p.groups(|a, b, e| {
            used[a] == usize::MAX
                && used[b] == usize::MAX
                && p.gray()[a] == p.gray()[b]
                && self.constraints.walls[e] != Some(true)
        });
        let mut tile_bounds = vec![0; tiles.len()];
        let mut tile_slack = vec![0; tiles.len()];
        let mut tile_clues = vec![Vec::new(); tiles.len()];
        for (k, tile) in tiles.iter().enumerate() {
            if used[tile[0]] != usize::MAX {
                continue;
            }
            let sizes: BTreeSet<_> = tile
                .iter()
                .filter_map(|&i| self.constraints.numbers[i])
                .collect();
            let total = sizes.iter().sum::<usize>();
            if total > tile.len() {
                return;
            }
            // A half with no clue can only use the unreserved cells.
            tile_slack[k] = tile.len() - total;
            tile_bounds[k] = tile_slack[k].max(sizes.iter().next_back().copied().unwrap_or(0));
            tile_clues[k] = tile
                .iter()
                .filter_map(|&i| self.constraints.numbers[i].map(|n| (i, n)))
                .collect();
        }
        let mut bounds = vec![0; tiles.len()];
        let mut contacts = vec![Vec::new(); tiles.len()];
        for &i in &available {
            for &(j, e) in &p.adjacent[i] {
                if used[j] == usize::MAX
                    && p.gray()[i] != p.gray()[j]
                    && self.constraints.walls[e] != Some(true)
                {
                    bounds[ids[i]] = bounds[ids[i]].max(tile_bounds[ids[j]]);
                    contacts[ids[i]].push(ids[j]);
                }
            }
        }
        for list in &mut contacts {
            list.sort_unstable();
            list.dedup();
        }
        if !contact_capacity(p, &tiles, &contacts, used) {
            return;
        }
        let mut pivots = Vec::new();
        let mut best: Option<Vec<Vec<usize>>> = None;
        for &i in &available {
            // An unnumbered half can exceed the unreserved capacity only
            // if it contains a local clue reachable within that clue's size.
            let tile = ids[i];
            let local_bound =
                if self.constraints.numbers[i].is_some() || tile_slack[tile] == tile_bounds[tile] {
                    tile_bounds[tile]
                } else {
                    tile_clues[tile]
                        .iter()
                        .filter_map(|&(j, n)| {
                            let distance =
                                (i % p.w()).abs_diff(j % p.w()) + (i / p.w()).abs_diff(j / p.w());
                            (distance < n).then_some(n)
                        })
                        .max()
                        .unwrap_or(0)
                        .max(tile_slack[tile])
                };
            let bound = local_bound
                .min(self.constraints.capacity(i))
                .min(bounds[ids[i]])
                .min(self.constraints.numbers[i].unwrap_or(usize::MAX));
            if bound == 0 || self.constraints.numbers[i].is_some_and(|n| n > bound) {
                return;
            }
            if let Some(cache) = self.cached(i, used) {
                let limit = best.as_ref().map_or(usize::MAX, |v| v.len());
                let possible: Vec<_> = cache
                    .choices
                    .iter()
                    .filter(|c| self.supported(c, used))
                    .take(limit)
                    .collect();
                if possible.is_empty() {
                    return;
                }
                if best.as_ref().is_none_or(|v| possible.len() < v.len()) {
                    best = Some(possible.into_iter().cloned().collect())
                }
                continue;
            }
            let degree = p.adjacent[i]
                .iter()
                .filter(|&&(j, _)| used[j] == usize::MAX && p.gray()[j] == p.gray()[i])
                .count();
            pivots.push((self.constraints.numbers[i].is_none(), bound, degree, i));
        }
        for &(_, _, _, pivot) in &pivots {
            if best.as_ref().is_some_and(|v| v.len() == 1) {
                break;
            }
            let region = self.constraints.regions[pivot];
            if self.constraints.slack[region] == 0 {
                let roots: BTreeSet<_> = self.constraints.clues_by_size[region]
                    .values()
                    .flatten()
                    .copied()
                    .filter(|&i| used[i] == usize::MAX)
                    .map(|i| self.constraints.groups[self.constraints.ids[i]][0])
                    .collect();
                if roots.iter().all(|&i| self.cached(i, used).is_some()) {
                    let choices: BTreeSet<_> = roots
                        .iter()
                        .flat_map(|&i| self.cached(i, used).unwrap().choices.iter())
                        .filter(|c| c.binary_search(&pivot).is_ok() && self.supported(c, used))
                        .cloned()
                        .collect();
                    if choices.is_empty() {
                        return;
                    }
                    let choices: Vec<_> = choices.into_iter().collect();
                    self.remember(pivot, used, &choices, false);
                    if best.as_ref().is_none_or(|v| choices.len() < v.len()) {
                        best = Some(choices);
                    }
                    continue;
                }
            }
            let contacts: BTreeSet<_> = tiles[ids[pivot]]
                .iter()
                .flat_map(|&i| {
                    p.adjacent[i].iter().filter_map(|&(j, _)| {
                        (used[j] == usize::MAX && p.gray()[j] != p.gray()[pivot]).then_some(j)
                    })
                })
                .collect();
            if contacts.iter().all(|&j| self.cached(j, used).is_some()) {
                let choices: BTreeSet<_> = contacts
                    .iter()
                    .flat_map(|&j| self.cached(j, used).unwrap().choices.iter())
                    .filter(|c| c.binary_search(&pivot).is_ok() && self.supported(c, used))
                    .cloned()
                    .collect();
                if choices.is_empty() {
                    return;
                }
                let choices: Vec<_> = choices.into_iter().collect();
                self.remember(pivot, used, &choices, false);
                if best.as_ref().is_none_or(|v| choices.len() < v.len()) {
                    best = Some(choices);
                }
                if best.as_ref().is_some_and(|v| v.len() == 1) {
                    break;
                }
            }
        }
        pivots.retain(|&(_, _, _, i)| self.cached(i, used).is_none());
        pivots.sort_unstable();
        if best.as_ref().is_none_or(|v| v.len() > 1) {
            // Prefer numbered pivots, then the smallest physical bounds.
            for (attempts, &(unknown, bound, _, pivot)) in pivots.iter().enumerate() {
                if attempts >= 8 || (unknown && best.is_some()) {
                    break;
                }
                let Some(choices) = self.candidates(used, pivot, &tiles[ids[pivot]], bound, 20_000)
                else {
                    continue;
                };
                if choices.is_empty() {
                    return;
                }
                self.remember(pivot, used, &choices, true);
                if best.as_ref().is_none_or(|v| choices.len() < v.len()) {
                    best = Some(choices)
                }
                if best.as_ref().is_some_and(|v| v.len() <= 2) {
                    break;
                }
            }
            if best.is_none() {
                pivots.sort_unstable_by_key(|&(unknown, bound, degree, i)| {
                    (bound, unknown, degree, i)
                });
                for &(_, bound, _, pivot) in pivots.iter().take(6) {
                    let allowance = if pivots.len() == 1 {
                        self.limit
                    } else {
                        100_000
                    };
                    if let Some(choices) =
                        self.candidates(used, pivot, &tiles[ids[pivot]], bound, allowance)
                    {
                        if choices.is_empty() {
                            return;
                        }
                        self.remember(pivot, used, &choices, true);
                        best = Some(choices);
                        break;
                    }
                    if self.stopped() {
                        return;
                    }
                }
                if best.is_none() {
                    let Some(&(_, bound, _, pivot)) = pivots.first() else {
                        return;
                    };
                    if bound > 8 {
                        if self.split_edge(used, blocks, pivot) {
                            return;
                        }
                        let available = used.to_vec();
                        self.paired_candidates(
                            &available,
                            pivot,
                            &tiles[ids[pivot]],
                            bound,
                            self.limit,
                            Some((used, blocks)),
                        );
                        return;
                    }
                    best = self.candidates(used, pivot, &tiles[ids[pivot]], bound, self.limit);
                }
            }
        }
        if self.cached_cover(used, blocks, &available) {
            return;
        }
        let Some(choices) = best else { return };
        if choices.len() > 1 && blocks.len() <= 3 && self.propagate_lists(used, blocks, &available)
        {
            return;
        }
        for cells in choices {
            if self.stopped() {
                break;
            }
            if !self.supported(&cells, used) {
                continue;
            }
            for &i in &cells {
                used[i] = blocks.len()
            }
            blocks.push(cells);
            self.visit(used, blocks);
            for i in blocks.pop().unwrap() {
                used[i] = usize::MAX
            }
        }
    }
}
pub(crate) fn legacy_count(
    p: &Puzzle,
    walls: &[Option<bool>],
    max: usize,
    node_limit: u64,
) -> Count {
    let constraints = if walls.iter().all(Option::is_none) {
        Constraints::build(p)
    } else {
        Constraints::propagate(p, walls.to_vec())
    };
    let Some(constraints) = constraints else {
        return Count {
            solutions: 0,
            first: None,
            exhausted: false,
            nodes: 0,
            depth: 0,
        };
    };
    let mut search = Search::new(p, constraints, max, node_limit, 0);
    if max > 0 {
        search.visit(&mut vec![usize::MAX; p.len()], &mut Vec::new());
    }
    search.result
}

/// Use the inexpensive existing enumerator for easy puzzles, and enumerate
/// the complete isometry overlaps when the local enumerator stalls.
pub fn count_solutions(p: &Puzzle, max: usize, node_limit: u64) -> Count {
    let walls = vec![None; p.edge_count()];
    if p.len() > 400 || node_limit <= 1_000_000 || max == 0 {
        return legacy_count(p, &walls, max, node_limit);
    }
    if p.len() >= 200 && p.clues().iter().filter(|c| c.size().is_some()).count() * 20 >= p.len() {
        // On a large, numbered board the independent edge propagation
        // is useful before building the overlap constraints. Retain the
        // full node allowance for that search rather than revisiting
        // the unpropagated board with several separate enumerators.
        let Some(constraints) = Constraints::build(p) else {
            return Count {
                solutions: 0,
                first: None,
                exhausted: false,
                nodes: 0,
                depth: 0,
            };
        };
        let walls = constraints.walls;
        let reading = crate::moves::cover_search(p, &walls, max, node_limit, 60_000_000_000);
        let remaining = node_limit.saturating_sub(reading.nodes);
        let mut best = Count {
            solutions: reading.answers.len(),
            first: reading.answers.into_iter().next(),
            exhausted: reading.exhausted,
            nodes: reading.nodes,
            depth: reading.depth,
        };
        if best.exhausted && remaining > 0 && best.solutions < max {
            let last = legacy_count(p, &walls, max, remaining);
            let nodes = best.nodes + last.nodes;
            let depth = best.depth.max(last.depth);
            if !last.exhausted || last.solutions >= best.solutions {
                best = last;
            }
            best.nodes = nodes;
            best.depth = depth;
        }
        return best;
    }
    let mut best = legacy_count(p, &walls, max, 1_000_000);
    if !best.exhausted {
        return best;
    }
    // Try branching on a particular isometry before building the full
    // overlap catalog. Symmetric isometries use one canonical branch.
    let reading = crate::moves::search(
        p,
        &walls,
        max,
        5_000.min(node_limit - best.nodes),
        30_000_000,
    );
    let mut nodes = best.nodes + reading.nodes;
    let mut depth = best.depth.max(reading.depth);
    if !reading.exhausted || reading.answers.len() >= max {
        return Count {
            solutions: reading.answers.len(),
            first: reading.answers.into_iter().next(),
            exhausted: reading.exhausted,
            nodes,
            depth,
        };
    }
    if reading.answers.len() > best.solutions {
        best.solutions = reading.answers.len();
        best.first = reading.answers.into_iter().next();
    }
    let result = crate::moves::cover_search(
        p,
        &walls,
        max,
        node_limit.saturating_sub(nodes),
        5_000_000_000,
    );
    nodes += result.nodes;
    depth = depth.max(result.depth);
    if !result.exhausted || result.answers.len() >= max {
        return Count {
            solutions: result.answers.len(),
            first: result.answers.into_iter().next(),
            exhausted: result.exhausted,
            nodes,
            depth,
        };
    }
    if result.answers.len() > best.solutions {
        best.solutions = result.answers.len();
        best.first = result.answers.into_iter().next();
    }
    let remaining = node_limit.saturating_sub(nodes);
    if remaining > 0 {
        let last = legacy_count(p, &walls, max, remaining);
        nodes += last.nodes;
        depth = depth.max(last.depth);
        if !last.exhausted || last.solutions >= best.solutions {
            best = last;
        }
    }
    best.nodes = nodes;
    best.depth = depth;
    best
}

#[cfg(test)]
#[test]
fn contact_capacity_checks_joint_demand() {
    let p = Puzzle::new(
        16,
        1,
        (0..16).map(|i| i >= 8).collect(),
        vec![crate::Clue::None; 16],
    )
    .unwrap();
    let tiles = vec![
        vec![0, 1],
        vec![2, 3],
        vec![4, 5],
        vec![6, 7],
        vec![8, 9, 10],
        vec![11, 12],
        vec![13, 14, 15],
    ];
    let mut contacts = vec![
        vec![4],
        vec![4],
        vec![4, 5, 6],
        vec![5, 6],
        vec![0, 1, 2],
        vec![2, 3],
        vec![2, 3],
    ];
    let used = vec![usize::MAX; 16];
    assert!(!contact_capacity(&p, &tiles, &contacts, &used));
    contacts[1].push(5);
    contacts[5].push(1);
    assert!(contact_capacity(&p, &tiles, &contacts, &used));
}
