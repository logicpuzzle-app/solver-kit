//! Complete and anchored catalogs of blocks and their exact covers.
use super::*;

// Enumerate connected subsets of each surviving overlap. This produces
// whole blocks, so different isometries of a symmetric block collapse to
// the same sorted list of cells before exact cover branches on them.
struct Catalog<'a> {
    p: &'a Puzzle,
    walls: &'a [Option<bool>],
    g: &'a Geometry,
    choices: BTreeSet<Vec<usize>>,
    nodes: u64,
    checks: u64,
    work: u64,
    work_limit: u64,
    limit: u64,
    exhausted: bool,
    pivot: Option<usize>,
    flow_cache: Option<&'a RegionFlows>,
    check_remainder: bool,
    remainder: RemainderScratch,
    used: Vec<usize>,
}

struct Overlap {
    pairs: Vec<usize>,
    links: Vec<u128>,
    required: Vec<u128>,
    forbidden: Vec<u128>,
    contacts: Vec<u128>,
    numbers: Vec<Option<usize>>,
    clue_masks: [u128; 2],
    slack: [usize; 2],
    upper: usize,
    lower: usize,
    forced: BTreeMap<usize, Option<u128>>,
    allowed: BTreeMap<usize, u128>,
    valid: u128,
}

impl Catalog<'_> {
    fn admit(&mut self, cells: Vec<usize>) {
        if !self.check_remainder {
            self.choices.insert(cells);
            return;
        }
        if self.choices.contains(&cells) {
            return;
        }
        // Count the additional scan in the enumeration allowance. A
        // cut-off never yields a complete catalog, even on the last leaf.
        let charge = self.p.len().div_ceil(32) as u64;
        if charge > self.limit.saturating_sub(self.nodes) {
            self.exhausted = true;
            return;
        }
        self.nodes += charge;
        self.checks += 1;
        self.used.resize(self.p.len(), NONE);
        for &i in &cells {
            self.used[i] = 0;
        }
        let feasible = self.remainder.check(self.p, &self.used, &mut self.work);
        for &i in &cells {
            self.used[i] = NONE;
        }
        if self.work >= self.work_limit {
            self.exhausted = true;
            return;
        }
        if feasible {
            self.choices.insert(cells);
        }
    }

    fn build(&mut self, d: &Domains) {
        self.build_inner(d, None);
    }

    fn build_inner(&mut self, d: &Domains, mut symbolic: Option<&mut Symbolic>) {
        self.work += d.active.len() as u64 * 8 + self.p.len() as u64;
        if self.work >= self.work_limit {
            self.exhausted = true;
            return;
        }
        let owned;
        let flows = if let Some(cached) = self.flow_cache {
            cached
        } else {
            let Some(value) = RegionFlows::from_domains(self.p, self.walls, self.g, d) else {
                return;
            };
            owned = value;
            &owned
        };
        let (tiles, regions) = self
            .p
            .groups(|a, b, e| self.p.gray()[a] == self.p.gray()[b] && self.walls[e] != Some(true));
        let (groups, blocks) = self.p.groups(|_, _, e| self.walls[e] == Some(false));
        let mut block_numbers = vec![None; blocks.len()];
        for (k, block) in blocks.iter().enumerate() {
            for &i in block {
                if let Some(n) = self.p.clues()[i].size() {
                    if block_numbers[k].is_some_and(|m| n != m) {
                        return;
                    }
                    block_numbers[k] = Some(n);
                }
            }
        }
        let numbers: Vec<_> = groups.iter().map(|&k| block_numbers[k]).collect();
        let mut reserved = Vec::new();
        let mut reps = vec![false; self.p.len()];
        let mut rep_counts = Vec::new();
        let mut slack = Vec::new();
        for region in &regions {
            let mut clues = BTreeMap::<usize, Vec<usize>>::new();
            for &i in region {
                if let Some(n) = numbers[i] {
                    clues.entry(n).or_default().push(i);
                }
            }
            let mut total = 0usize;
            let mut counts = BTreeMap::new();
            for (&n, cells) in &clues {
                let far = |a: usize, b: usize| {
                    (a % self.p.w()).abs_diff(b % self.p.w())
                        + (a / self.p.w()).abs_diff(b / self.p.w())
                        >= n
                };
                // Select mutually incompatible clues: no connected
                // n-cell half can contain two of these representatives.
                let mut order = cells.clone();
                order.sort_by_key(|&i| (cells.iter().filter(|&&j| !far(i, j)).count(), i));
                let mut chosen = Vec::new();
                for i in order {
                    if chosen.iter().all(|&j| far(i, j)) {
                        chosen.push(i);
                    }
                }
                total = total.saturating_add(n.saturating_mul(chosen.len()));
                counts.insert(n, chosen.len());
                for i in chosen {
                    reps[i] = true;
                }
            }
            if total > region.len() {
                return;
            }
            slack.push(region.len() - total);
            reserved.push(clues);
            rep_counts.push(counts);
        }
        let mut active = vec![false; self.g.pairs.len()];
        for &k in &d.active {
            active[k] = true;
        }
        let mut seen = vec![false; active.len()];
        let mut index = vec![NONE; active.len()];
        // For an anchored catalog, only components containing a pair
        // of the anchor can contribute a block. Visit those directly.
        let roots: Vec<_> = d
            .active
            .iter()
            .copied()
            .filter(|&k| {
                self.pivot
                    .is_none_or(|i| self.g.pairs[k].cells.contains(&i))
            })
            .collect();
        for root in roots {
            if seen[root] {
                continue;
            }
            let mut pairs = vec![root];
            seen[root] = true;
            let mut h = 0;
            while h < pairs.len() {
                let k = pairs[h];
                h += 1;
                for &(j, e, f) in &self.g.pairs[k].links {
                    if active[j]
                        && !seen[j]
                        && self.walls[e] != Some(true)
                        && self.walls[f] != Some(true)
                    {
                        seen[j] = true;
                        pairs.push(j);
                    }
                }
            }
            let mut anchor = self.pivot.and_then(|cell| {
                pairs
                    .iter()
                    .position(|&k| self.g.pairs[k].cells.contains(&cell))
            });
            if self.pivot.is_some() && anchor.is_none() {
                continue;
            }
            let [a, b] = self.g.pairs[root].cells;
            let lower = flows.minimum(a, b).max(1);
            let tile = self.g.pairs[root].cells.map(|i| tiles[i]);
            let mut upper = tile
                .iter()
                .map(|&t| slack[t].max(reserved[t].keys().next_back().copied().unwrap_or(0)))
                .min()
                .unwrap();
            if let Some(i) = anchor {
                let k = pairs[i];
                for cell in self.g.pairs[k].cells {
                    if let Some(n) = numbers[cell] {
                        upper = upper.min(n);
                    }
                }
                // An anchored connected half of at most upper cells cannot
                // reach farther than upper-1 paired edges from the anchor.
                if upper < pairs.len() {
                    let mut distance = BTreeMap::new();
                    distance.insert(k, 0usize);
                    let mut reachable = vec![k];
                    let mut head = 0;
                    while head < reachable.len() {
                        let i = reachable[head];
                        head += 1;
                        let dist = distance[&i];
                        if dist + 1 >= upper {
                            continue;
                        }
                        for &(j, e, f) in &self.g.pairs[i].links {
                            if active[j]
                                && self.walls[e] != Some(true)
                                && self.walls[f] != Some(true)
                                && !distance.contains_key(&j)
                            {
                                distance.insert(j, dist + 1);
                                reachable.push(j);
                            }
                        }
                    }
                    pairs = reachable;
                    anchor = Some(0);
                }
            }
            if upper < lower || pairs.len() < lower {
                continue;
            }
            if pairs.len() > 128 {
                self.exhausted = true;
                return;
            }
            let n = pairs.len();
            for (i, &k) in pairs.iter().enumerate() {
                index[k] = i;
            }
            let mut forced = BTreeMap::new();
            for (color, &t) in tile.iter().enumerate() {
                for (&size, clues) in &reserved[t] {
                    if size <= slack[t] || rep_counts[t][&size] != 1 {
                        continue;
                    }
                    let mut needed = 0u128;
                    for &i in clues {
                        if let Some(k) = pairs
                            .iter()
                            .position(|&k| self.g.pairs[k].cells[color] == i)
                        {
                            needed |= 1 << k;
                        }
                    }
                    let entry = forced.entry(size).or_insert(Some(0u128));
                    if needed.count_ones() as usize != clues.len() {
                        *entry = None;
                    } else if let Some(bits) = entry {
                        *bits |= needed;
                    }
                }
            }
            let mut overlap = Overlap {
                pairs,
                links: vec![0; n],
                required: vec![0; n],
                forbidden: vec![0; n],
                contacts: vec![0; n],
                numbers: vec![None; n],
                clue_masks: [0; 2],
                slack: tile.map(|t| slack[t]),
                upper,
                lower,
                forced,
                allowed: BTreeMap::new(),
                valid: u128::MAX >> (128 - n),
            };
            for (i, &k) in overlap.pairs.iter().enumerate() {
                let pair = &self.g.pairs[k];
                for (color, &cell) in pair.cells.iter().enumerate() {
                    if reps[cell] {
                        overlap.clue_masks[color] |= 1 << i;
                    }
                }
                overlap.numbers[i] = numbers[pair.cells[0]].or(numbers[pair.cells[1]]);
                for &(j, e, f) in &pair.links {
                    if index[j] != NONE
                        && self.walls[e] != Some(true)
                        && self.walls[f] != Some(true)
                    {
                        overlap.links[i] |= 1 << index[j];
                    }
                }
                for &(e, j, f) in &pair.edges {
                    if j == NONE || index[j] == NONE {
                        if self.walls[e] == Some(false) {
                            overlap.valid &= !(1 << i);
                        }
                    } else {
                        let bit = 1 << index[j];
                        match self.walls[e] {
                            Some(false) => overlap.required[i] |= bit,
                            Some(true) => overlap.forbidden[i] |= bit,
                            None => {}
                        }
                        if f == NONE && self.walls[e] != Some(true) {
                            overlap.contacts[i] |= bit;
                        }
                    }
                }
            }
            for &n in overlap.numbers.iter().flatten() {
                overlap.allowed.entry(n).or_insert_with(|| {
                    overlap
                        .numbers
                        .iter()
                        .enumerate()
                        .fold(0u128, |mask, (i, &v)| {
                            mask | if v.is_none_or(|v| v == n) { 1 << i } else { 0 }
                        })
                });
            }
            if let Some(builder) = symbolic.as_deref_mut() {
                let upper = overlap.upper;
                if overlap.lower <= builder.whole_max {
                    overlap.upper = upper.min(builder.whole_max);
                    self.enumerate_by_size(&mut overlap, None);
                    overlap.upper = upper;
                    overlap.lower = overlap.lower.max(builder.whole_max + 1);
                }
                if overlap.lower <= overlap.upper && !self.exhausted {
                    builder.overlap(self.g, &overlap);
                }
                if builder.exhausted || self.exhausted {
                    self.exhausted = true;
                    return;
                }
                for k in overlap.pairs {
                    index[k] = NONE;
                }
                continue;
            }
            if lower > 8 && (overlap.valid.count_ones() as usize).saturating_sub(lower) <= 12 {
                self.omit(&overlap, overlap.valid, 0, anchor);
                if self.exhausted {
                    return;
                }
                for k in overlap.pairs {
                    index[k] = NONE;
                }
                continue;
            }
            if overlap.upper >= 8 {
                self.enumerate_by_size(&mut overlap, anchor);
            } else {
                self.enumerate_roots(&overlap, anchor);
            }
            if self.exhausted {
                return;
            }
            for k in overlap.pairs {
                index[k] = NONE;
            }
        }
    }

    fn enumerate_roots(&mut self, o: &Overlap, anchor: Option<usize>) {
        for i in 0..o.pairs.len() {
            if anchor.is_some_and(|a| a != i) || o.valid & (1 << i) == 0 {
                continue;
            }
            self.grow(
                o,
                1 << i,
                o.links[i],
                if anchor.is_some() { 0 } else { (1 << i) - 1 },
                o.numbers[i],
            );
            if self.exhausted {
                return;
            }
        }
    }

    // A numbered block can be grown from its first numbered pair.
    // This avoids exploring arbitrary small subsets before reaching
    // a large clue. Unnumbered blocks only use the unreserved supply.
    fn enumerate_by_size(&mut self, o: &mut Overlap, anchor: Option<usize>) {
        let original_valid = o.valid;
        let original_upper = o.upper;
        let original_lower = o.lower;
        let numbered = o.numbers.iter().enumerate().fold(0u128, |mask, (i, n)| {
            mask | if n.is_some() { 1 << i } else { 0 }
        });
        o.valid &= !numbered;
        o.upper = original_upper.min(o.slack[0]).min(o.slack[1]);
        if o.upper >= o.lower {
            self.enumerate_roots(o, anchor);
        }
        let sizes: Vec<_> = o.allowed.keys().copied().collect();
        for size in sizes {
            if self.exhausted {
                return;
            }
            if size < original_lower || size > original_upper {
                continue;
            }
            o.valid = original_valid & o.allowed[&size];
            o.lower = size;
            o.upper = size;
            if (o.valid.count_ones() as usize) < size {
                continue;
            }
            let clues = o.valid & numbered;
            // Even for a pivot catalog, start at a numbered pair; the
            // designated pivot must occur in the completed placement.
            let mut excluded = 0;
            for i in bits(clues) {
                let bit = 1 << i;
                if anchor.is_none_or(|a| o.valid & (1 << a) != 0) {
                    self.grow(o, bit, o.links[i], excluded, Some(size));
                }
                excluded |= bit;
                if self.exhausted {
                    return;
                }
            }
        }
        o.valid = original_valid;
        o.upper = original_upper;
        o.lower = original_lower;
    }

    // Large compulsory halves are much cheaper to enumerate by
    // the cells omitted from a nearly full overlap.
    fn omit(&mut self, o: &Overlap, chosen: u128, start: usize, anchor: Option<usize>) {
        if self.nodes >= self.limit || self.work >= self.work_limit {
            self.exhausted = true;
            return;
        }
        self.nodes += 1;
        self.work += 16;
        let size = chosen.count_ones() as usize;
        if size < o.lower {
            return;
        }
        if size <= o.upper && self.valid_set(o, chosen, size) {
            let mut cells = Vec::with_capacity(size * 2);
            for i in bits(chosen) {
                cells.extend(self.g.pairs[o.pairs[i]].cells);
            }
            cells.sort_unstable();
            if self.pivot.is_none_or(|i| cells.binary_search(&i).is_ok()) {
                self.admit(cells);
            }
            if self.exhausted || self.choices.len() > 500_000 {
                self.exhausted = true;
                return;
            }
        }
        if size == o.lower {
            return;
        }
        for i in bits(chosen).filter(|&i| i >= start && anchor != Some(i)) {
            self.omit(o, chosen & !(1 << i), i + 1, anchor);
            if self.exhausted {
                return;
            }
        }
    }

    fn valid_set(&self, o: &Overlap, chosen: u128, size: usize) -> bool {
        let mut contact = false;
        let mut number = None;
        for i in bits(chosen) {
            if o.required[i] & !chosen != 0 || o.forbidden[i] & chosen != 0 {
                return false;
            }
            contact |= o.contacts[i] & chosen != 0;
            if let Some(n) = o.numbers[i] {
                if n != size {
                    return false;
                }
                number = Some(n);
            }
        }
        if !contact || (0..2).any(|c| size > o.slack[c] && chosen & o.clue_masks[c] == 0) {
            return false;
        }
        if let Some(n) = number {
            if o.forced
                .get(&n)
                .is_some_and(|v| v.is_none_or(|v| v & !chosen != 0))
            {
                return false;
            }
        }
        let mut reached = 0;
        let mut wave = 1u128 << chosen.trailing_zeros();
        while wave != 0 {
            reached |= wave;
            let mut next = 0;
            for i in bits(wave) {
                next |= o.links[i];
            }
            wave = next & chosen & !reached;
        }
        reached == chosen
    }

    fn grow(
        &mut self,
        o: &Overlap,
        chosen: u128,
        mut frontier: u128,
        mut excluded: u128,
        number: Option<usize>,
    ) {
        if self.nodes >= self.limit || self.work >= self.work_limit {
            self.exhausted = true;
            return;
        }
        self.nodes += 1;
        self.work += 16;
        let size = chosen.count_ones() as usize;
        if size > o.upper || number.is_some_and(|n| n < o.lower) {
            return;
        }
        let mut required = 0;
        if let Some(n) = number {
            if let Some(needed) = o.forced.get(&n) {
                let Some(needed) = needed else {
                    return;
                };
                required |= needed;
            }
        }
        let mut forbidden = 0;
        let mut contact = false;
        for i in bits(chosen) {
            required |= o.required[i];
            forbidden |= o.forbidden[i];
            contact |= o.contacts[i] & chosen != 0;
        }
        if chosen & forbidden != 0
            || required & (excluded | forbidden | !o.valid) != 0
            || number.is_some_and(|n| (chosen | required).count_ones() as usize > n)
        {
            return;
        }
        if contact
            && size >= o.lower
            && required & !chosen == 0
            && number.is_none_or(|n| n == size)
            && (0..2).all(|c| size <= o.slack[c] || chosen & o.clue_masks[c] != 0)
        {
            let mut cells = Vec::with_capacity(size * 2);
            for i in bits(chosen) {
                cells.extend(self.g.pairs[o.pairs[i]].cells);
            }
            cells.sort_unstable();
            if self.pivot.is_none_or(|i| cells.binary_search(&i).is_ok()) {
                self.admit(cells);
            }
            // Bound memory as well as enumeration work.
            if self.exhausted || self.choices.len() > 500_000 {
                self.exhausted = true;
                return;
            }
        }
        if number == Some(size) || size == o.upper {
            return;
        }
        let allowed = o.valid
            & !(excluded | forbidden)
            & number
                .and_then(|n| o.allowed.get(&n).copied())
                .unwrap_or(u128::MAX);
        frontier &= allowed & !chosen;
        // A required clue or open neighbor must remain reachable through
        // the overlap without crossing an excluded pair. The count of
        // reachable compatible pairs is also an upper bound on the half.
        if number.is_some() || required & !chosen != 0 || !contact {
            let mut reachable = chosen;
            let mut wave = frontier;
            let mut distance = 0;
            let limit = number.unwrap_or(o.upper);
            while wave != 0 && size + distance < limit {
                reachable |= wave;
                let mut next = 0;
                for i in bits(wave) {
                    next |= o.links[i];
                }
                wave = next & allowed & !reachable;
                distance += 1;
            }
            if required & !reachable != 0
                || (reachable.count_ones() as usize) < o.lower
                || number.is_some_and(|n| (reachable.count_ones() as usize) < n)
            {
                return;
            }
            if !contact && !bits(reachable).any(|i| o.contacts[i] & reachable != 0) {
                return;
            }
        }
        while frontier != 0 {
            let i = frontier.trailing_zeros() as usize;
            let bit = 1u128 << i;
            frontier ^= bit;
            if number.zip(o.numbers[i]).is_none_or(|(a, b)| a == b) {
                self.grow(
                    o,
                    chosen | bit,
                    frontier | o.links[i],
                    excluded,
                    number.or(o.numbers[i]),
                );
                if self.exhausted {
                    return;
                }
            }
            excluded |= bit;
            if required & bit != 0 {
                return;
            }
        }
    }
}

fn bits(mut mask: u128) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let i = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(i)
    })
}

type Mask = [u64; 7];

fn mask(cells: &[usize]) -> Mask {
    let mut result = [0; 7];
    for &i in cells {
        result[i / 64] |= 1 << (i % 64);
    }
    result
}

fn overlaps(a: &Mask, b: &Mask, words: usize) -> bool {
    (0..words).any(|i| a[i] & b[i] != 0)
}

fn depth_mask(depth: usize) -> Mask {
    let mut mask = [0; 7];
    for i in 0..depth {
        mask[i / 64] |= 1 << (i % 64);
    }
    mask
}

struct Cover<'a> {
    remainder: RemainderScratch,
    p: &'a Puzzle,
    choices: Vec<Vec<usize>>,
    masks: Vec<Mask>,
    by_cell: Vec<Vec<usize>>,
    order: Vec<usize>,
    max: usize,
    limit: u64,
    work_limit: u64,
    failed: BTreeSet<Mask>,
    words: usize,
}

impl Cover<'_> {
    fn visit(
        &mut self,
        occupied: Mask,
        used: &mut [usize],
        blocks: usize,
        result: &mut Reading,
    ) -> Option<Mask> {
        if result.exhausted || result.answers.len() >= self.max {
            return None;
        }
        if result.nodes >= self.limit || result.work >= self.work_limit {
            result.exhausted = true;
            return None;
        }
        result.nodes += 1;
        result.depth = result.depth.max(blocks as u32);
        if self.failed.contains(&occupied) {
            return Some(depth_mask(blocks));
        }
        let before = result.answers.len();
        let mut best = Vec::new();
        let mut best_count = usize::MAX;
        let mut pivot = NONE;
        for &i in &self.order {
            if used[i] != NONE {
                continue;
            }
            let mut choices = Vec::new();
            for &k in &self.by_cell[i] {
                result.work += 1;
                if !overlaps(&occupied, &self.masks[k], self.words) {
                    choices.push(k);
                }
                if choices.len() >= best_count {
                    break;
                }
            }
            if choices.len() < best_count {
                best_count = choices.len();
                best = choices;
                pivot = i;
                if best_count <= 1 {
                    break;
                }
            }
        }
        if pivot == NONE {
            let answer: Vec<_> = self
                .p
                .edges()
                .iter()
                .map(|&(a, b)| used[a] != used[b])
                .collect();
            if check_solution(self.p, &answer).is_ok() {
                result.answers.push(answer);
                return None;
            }
            return Some(depth_mask(blocks));
        }
        // Each unavailable placement has a witness among the selected
        // blocks. A conflict independent of the newest block can be
        // returned immediately, skipping its remaining alternatives.
        let mut conflict = [0u64; 7];
        for &k in &self.by_cell[pivot] {
            if overlaps(&occupied, &self.masks[k], self.words) {
                if let Some(d) = self.choices[k]
                    .iter()
                    .map(|&i| used[i])
                    .filter(|&d| d != NONE)
                    .min()
                {
                    conflict[d / 64] |= 1 << (d % 64);
                }
            }
        }
        for k in best {
            let mut next = occupied;
            for (i, word) in next.iter_mut().enumerate().take(self.words) {
                *word |= self.masks[k][i];
            }
            for &i in &self.choices[k] {
                used[i] = blocks;
            }
            let failure = if self.remainder.check(self.p, used, &mut result.work) {
                self.visit(next, used, blocks + 1, result)
            } else {
                Some(depth_mask(blocks + 1))
            };
            for &i in &self.choices[k] {
                used[i] = NONE;
            }
            if result.exhausted || result.answers.len() >= self.max {
                return None;
            }
            if let Some(mut reasons) = failure {
                if reasons[blocks / 64] & (1 << (blocks % 64)) == 0
                    && result.answers.len() == before
                {
                    return Some(reasons);
                }
                reasons[blocks / 64] &= !(1 << (blocks % 64));
                for (word, reason) in conflict.iter_mut().zip(reasons) {
                    *word |= reason;
                }
            }
        }
        if result.answers.len() == before {
            if self.failed.len() < 500_000 {
                self.failed.insert(occupied);
            }
            Some(conflict)
        } else {
            None
        }
    }
}

// A block uses one connected remaining region of each color. Counts
// and the sizes reserved by clues cannot exceed the remaining supply.
#[cfg(test)]
fn remaining_feasible(p: &Puzzle, used: &[usize], work: &mut u64) -> bool {
    RemainderScratch::default().check(p, used, work)
}

#[derive(Default)]
struct RemainderScratch {
    ids: Vec<usize>,
    regions: Vec<(usize, usize, bool)>,
    queue: Vec<usize>,
    clues: Vec<(usize, usize)>,
    reps: Vec<usize>,
    links: Vec<Vec<usize>>,
    seen: Vec<bool>,
}

impl RemainderScratch {
    fn check(&mut self, p: &Puzzle, used: &[usize], work: &mut u64) -> bool {
        // The region construction, clue groups and contact scans cost more
        // than a bit-set intersection. Charge the whole scan even on a rejection.
        *work += (p.len() + p.edge_count()) as u64 * 2;
        self.ids.resize(p.len(), NONE);
        self.ids.fill(NONE);
        self.regions.clear();
        let ids = &mut self.ids;
        let regions = &mut self.regions;
        let queue = &mut self.queue;
        let clues = &mut self.clues;
        let reps = &mut self.reps;
        for root in 0..used.len() {
            if used[root] != NONE || ids[root] != NONE {
                continue;
            }
            let id = regions.len();
            ids[root] = id;
            queue.clear();
            queue.push(root);
            let mut h = 0;
            clues.clear();
            while h < queue.len() {
                let i = queue[h];
                h += 1;
                if let Some(n) = p.clues()[i].size() {
                    clues.push((n, i));
                }
                for &(j, _) in &p.adjacent[i] {
                    if used[j] == NONE && ids[j] == NONE && p.gray()[j] == p.gray()[i] {
                        ids[j] = id;
                        queue.push(j);
                    }
                }
            }
            // Stable ordering by clue value retains the breadth-first
            // order within a group of equal clues used for representatives.
            clues.sort_by_key(|&(n, _)| n);
            let mut required = 0usize;
            for group in clues.chunk_by(|a, b| a.0 == b.0) {
                let n = group[0].0;
                reps.clear();
                for &(_, i) in group {
                    *work += reps.len() as u64;
                    if reps.iter().all(|&j| {
                        (i % p.w()).abs_diff(j % p.w()) + (i / p.w()).abs_diff(j / p.w()) >= n
                    }) {
                        reps.push(i);
                    }
                }
                required = required
                    .saturating_add(n.saturating_mul(reps.len().max(group.len().div_ceil(n))));
            }
            if required > queue.len() {
                return false;
            }
            regions.push((
                queue.len(),
                clues.last().map_or(0, |&(n, _)| n),
                p.gray()[root],
            ));
        }
        if self.links.len() < regions.len() {
            self.links.resize_with(regions.len(), Vec::new);
        }
        let links = &mut self.links[..regions.len()];
        for list in links.iter_mut() {
            list.clear();
        }
        for &(a, b) in p.edges() {
            if used[a] == NONE && used[b] == NONE && ids[a] != ids[b] {
                links[ids[a]].push(ids[b]);
                links[ids[b]].push(ids[a]);
            }
        }
        for (i, list) in links.iter_mut().enumerate() {
            list.sort_unstable();
            list.dedup();
            if list.iter().map(|&j| regions[j].0).sum::<usize>() < regions[i].0
                || list.iter().map(|&j| regions[j].0).max().unwrap_or(0) < regions[i].1
            {
                return false;
            }
        }
        self.seen.resize(regions.len(), false);
        self.seen.fill(false);
        let seen = &mut self.seen;
        for root in 0..regions.len() {
            if seen[root] {
                continue;
            }
            queue.clear();
            queue.push(root);
            seen[root] = true;
            let mut h = 0;
            let mut counts = [0usize; 2];
            while h < queue.len() {
                let i = queue[h];
                h += 1;
                counts[regions[i].2 as usize] += regions[i].0;
                for &j in &links[i] {
                    if !seen[j] {
                        seen[j] = true;
                        queue.push(j);
                    }
                }
            }
            if counts[0] != counts[1] {
                return false;
            }
        }
        if (4..=64).contains(&regions.len()) && links.iter().any(|l| l.len() > 1) && p.len() > 100 {
            let mut capacities = BTreeMap::new();
            for (a, list) in links.iter().enumerate() {
                for &b in list {
                    if a < b {
                        capacities.insert((a, b), regions[a].0.min(regions[b].0));
                    }
                }
            }
            let flow = RegionFlows {
                ids: Vec::new(),
                sizes: regions.iter().map(|r| r.0).collect(),
                colors: regions.iter().map(|r| r.2).collect(),
                capacities,
                contacts: BTreeMap::new(),
                lower: BTreeMap::new(),
                forced: Vec::new(),
            };
            let need: usize = regions.iter().filter(|r| !r.2).map(|r| r.0).sum();
            if flow.max_flow_measured(None, work) != need {
                return false;
            }
        }
        true
    }
}

// Propagate small sets of whole-block alternatives before branching. If
// a cell has only a few placements, every other block must coexist with
// at least one of those placements, or be one of them itself.
fn filter_catalog(p: &Puzzle, choices: &mut Vec<Vec<usize>>, work: &mut u64, limit: u64) {
    *work += choices.iter().map(|cells| cells.len() as u64).sum::<u64>();
    let words = p.len().div_ceil(64);
    let masks: Vec<_> = choices.iter().map(|c| mask(c)).collect();
    let mut by_cell = vec![Vec::new(); p.len()];
    for (k, cells) in choices.iter().enumerate() {
        for &i in cells {
            by_cell[i].push(k);
        }
    }
    let mut active = vec![true; choices.len()];
    let mut changed = true;
    while changed && *work < limit {
        changed = false;
        for alternatives in &by_cell {
            let mut options = Vec::new();
            for &k in alternatives {
                *work += 1;
                if active[k] {
                    options.push(k);
                    if options.len() == 9 {
                        break;
                    }
                }
            }
            if *work >= limit {
                break;
            }
            if options.is_empty() {
                choices.clear();
                return;
            }
            if options.len() > 8 {
                continue;
            }
            for (k, flag) in active.iter_mut().enumerate() {
                if !*flag {
                    continue;
                }
                *work += options.len() as u64;
                if options
                    .iter()
                    .all(|&j| j != k && overlaps(&masks[k], &masks[j], words))
                {
                    *flag = false;
                    changed = true;
                }
                if *work >= limit {
                    break;
                }
            }
            if *work >= limit {
                break;
            }
        }
    }
    let mut i = 0;
    choices.retain(|_| {
        let keep = active[i];
        i += 1;
        keep
    });
}

// Removing a whole block leaves a union of complete blocks. Any
// necessary condition on that remainder can therefore reject the placement.
// A budget interruption retains all untested placements.
#[cfg(test)]
fn filter_remainders(p: &Puzzle, choices: &mut Vec<Vec<usize>>, work: &mut u64, limit: u64) {
    let mut used = vec![NONE; p.len()];
    let charge = remainder_work(p);
    choices.retain(|cells| {
        if charge > limit.saturating_sub(*work) {
            return true;
        }
        for &i in cells {
            used[i] = 0;
        }
        let feasible = remaining_feasible(p, &used, work);
        for &i in cells {
            used[i] = NONE;
        }
        feasible
    });
}

#[cfg(test)]
fn remainder_work(p: &Puzzle) -> u64 {
    // Charge the region and adjacency scans, including rejected placements.
    (p.len() + p.edge_count()) as u64 * 2
}

/// A complete catalog from an earlier state of the same solve. The
/// solver only adds walls/open edges, so filtering it preserves completeness.
#[derive(Default)]
pub(crate) struct CatalogCache {
    choices: Option<Vec<Vec<usize>>>,
}

impl CatalogCache {
    pub fn has_complete(&self) -> bool {
        self.choices.is_some()
    }

    fn refine(&mut self, p: &Puzzle, walls: &[Option<bool>], work: &mut u64, limit: u64) -> bool {
        let Some(choices) = self.choices.as_mut() else {
            return false;
        };
        let charge: u64 = choices.iter().map(|cells| 1 + 4 * cells.len() as u64).sum();
        if charge > limit.saturating_sub(*work) {
            *work = limit;
            return false;
        }
        *work += charge;
        let mut inside = vec![false; p.len()];
        choices.retain(|cells| {
            for &i in cells {
                inside[i] = true;
            }
            let valid = cells.iter().all(|&i| {
                p.adjacent[i]
                    .iter()
                    .all(|&(j, e)| walls[e].is_none_or(|wall| wall != inside[j]))
            });
            for &i in cells {
                inside[i] = false;
            }
            valid
        });
        true
    }
}

pub(crate) fn cover_search(
    p: &Puzzle,
    walls: &[Option<bool>],
    max: usize,
    limit: u64,
    work_limit: u64,
) -> Reading {
    cover_search_with_mode(p, walls, max, limit, work_limit, true, None)
}

pub(crate) fn cover_search_with_mode(
    p: &Puzzle,
    walls: &[Option<bool>],
    max: usize,
    limit: u64,
    work_limit: u64,
    allow_symbolic: bool,
    mut cache: Option<&mut CatalogCache>,
) -> Reading {
    let mut result = Reading::default();
    if p.len() > 400 || limit == 0 || work_limit == 0 {
        result.exhausted = true;
        return result;
    }
    if let Some(cache) = cache.as_deref_mut() {
        if cache.refine(p, walls, &mut result.work, work_limit) {
            let choices = cache.choices.as_ref().unwrap().clone();
            return search_choices(p, choices, max, limit, work_limit, result);
        }
    }
    if result.work >= work_limit {
        result.exhausted = true;
        return result;
    }
    let g = Geometry::new(p);
    result.work += g.setup_work();
    let mut d = g.domains();
    let mut walls = walls.to_vec();
    match g.propagate(p, &mut d, &mut walls, &mut result.work, work_limit) {
        Err(()) => return result,
        Ok(None) => {
            result.exhausted = true;
            return result;
        }
        Ok(Some(_)) => {}
    }
    let prefer_symbolic = allow_symbolic && super::prefers_symbolic(p);
    let mut catalog = Catalog {
        p,
        walls: &walls,
        g: &g,
        choices: BTreeSet::new(),
        nodes: 0,
        checks: 0,
        work: 0,
        work_limit: work_limit.saturating_sub(result.work),
        limit: limit
            .min(if prefer_symbolic {
                200_000
            } else {
                (limit / 3).max(2_000_000)
            })
            .min(work_limit.saturating_sub(result.work) / 16),
        exhausted: false,
        pivot: None,
        flow_cache: None,
        check_remainder: true,
        remainder: RemainderScratch::default(),
        used: Vec::new(),
    };
    catalog.build(&d);
    result.nodes = catalog.nodes;
    result.catalog_units = catalog.nodes;
    result.catalog_checks = catalog.checks;
    result.work = result.work.saturating_add(catalog.work);
    if catalog.exhausted {
        if prefer_symbolic {
            let mut symbolic = Symbolic::new(p, work_limit.saturating_sub(result.work));
            symbolic.whole_max = 6;
            let mut builder = Catalog {
                p,
                walls: &walls,
                g: &g,
                choices: BTreeSet::new(),
                nodes: 0,
                checks: 0,
                work: 0,
                work_limit: work_limit.saturating_sub(result.work),
                limit: limit
                    .saturating_sub(result.nodes)
                    .min(work_limit.saturating_sub(result.work) / 16),
                exhausted: false,
                pivot: None,
                flow_cache: None,
                check_remainder: true,
                remainder: RemainderScratch::default(),
                used: Vec::new(),
            };
            builder.build_inner(&d, Some(&mut symbolic));
            result.nodes += builder.nodes;
            result.catalog_units += builder.nodes;
            result.catalog_checks += builder.checks;
            result.work += builder.work;
            if !builder.exhausted {
                symbolic.whole_blocks(p, builder.choices);
            }
            result.work += symbolic.work;
            if !builder.exhausted && !symbolic.exhausted {
                let mut attempt = Reading::default();
                // The symbolic clauses touch scattered incidence lists
                // and are more expensive than a compact overlap scan.
                const SYMBOLIC_WORK_FACTOR: u64 = 8;
                symbolic.solve(
                    p,
                    &walls,
                    max,
                    limit.saturating_sub(result.nodes),
                    work_limit.saturating_sub(result.work) / SYMBOLIC_WORK_FACTOR,
                    &mut attempt,
                );
                result.work += attempt.work.saturating_mul(SYMBOLIC_WORK_FACTOR);
                result.nodes += attempt.nodes;
                result.depth = result.depth.max(attempt.depth);
                if !attempt.exhausted || attempt.answers.len() >= max {
                    result.answers = attempt.answers;
                    return bounded(result, work_limit);
                }
                if result.work >= work_limit || result.nodes >= limit {
                    result.exhausted = true;
                    result.answers = attempt.answers;
                    return bounded(result, work_limit);
                }
            }
        }
        let sparse = p.clues().iter().filter(|c| c.size().is_some()).count() * 20 <= p.len();
        let Some(flows) = RegionFlows::from_domains(p, &walls, &g, &d) else {
            return result;
        };
        let before_lazy = result.work;
        let lazy_factor = if p.len() > 160 { 3 } else { 1 };
        let lazy_limit =
            before_lazy.saturating_add(work_limit.saturating_sub(before_lazy) / lazy_factor);
        let mut lazy = LazyCover {
            remainder: RemainderScratch::default(),
            p,
            g: &g,
            base: &walls,
            domains: &d,
            flows,
            cache: (0..p.len()).map(|_| None).collect(),
            attempted: vec![false; p.len()],
            order: (0..p.len()).collect(),
            max,
            limit,
            work_limit: lazy_limit,
            failed: BTreeSet::new(),
            dynamic: !sparse,
        };
        let mut counts = vec![0usize; p.len()];
        for &k in &d.active {
            for i in g.pairs[k].cells {
                counts[i] += 1;
            }
        }
        let (tile, regions) =
            p.groups(|a, b, e| p.gray()[a] == p.gray()[b] && walls[e] != Some(true));
        lazy.order.sort_by_key(|&i| {
            let upper = p.clues()[i].size().unwrap_or(regions[tile[i]].len());
            (
                if sparse {
                    counts[i]
                } else {
                    counts[i].saturating_mul(upper).saturating_mul(upper)
                },
                i,
            )
        });
        lazy.visit([0; 7], &mut vec![NONE; p.len()], 0, &mut result);
        result.work = before_lazy.saturating_add(
            result
                .work
                .saturating_sub(before_lazy)
                .saturating_mul(lazy_factor),
        );
        return bounded(result, work_limit);
    }
    let mut choices: Vec<_> = catalog.choices.into_iter().collect();
    let filter_limit = result.work.saturating_add(20_000_000).min(work_limit);
    filter_catalog(p, &mut choices, &mut result.work, filter_limit);

    if let Some(cache) = cache {
        cache.choices = Some(choices.clone());
    }
    search_choices(p, choices, max, limit, work_limit, result)
}

fn search_choices(
    p: &Puzzle,
    choices: Vec<Vec<usize>>,
    max: usize,
    limit: u64,
    work_limit: u64,
    mut result: Reading,
) -> Reading {
    if result.work >= work_limit {
        result.exhausted = true;
        return bounded(result, work_limit);
    }
    let mut by_cell = vec![Vec::new(); p.len()];
    for (k, cells) in choices.iter().enumerate() {
        for &i in cells {
            by_cell[i].push(k);
        }
    }
    if p.len() >= 200 && choices.len() > 10_000 {
        sat_cover(p, &choices, by_cell, max, limit, work_limit, &mut result);
        return bounded(result, work_limit);
    }
    if choices.len() > 500 {
        arc_cover(p, choices, &by_cell, max, limit, work_limit, &mut result);
        return bounded(result, work_limit);
    }
    let mut order: Vec<_> = (0..p.len()).collect();
    order.sort_by_key(|&i| (by_cell[i].len(), i));
    let masks = choices.iter().map(|c| mask(c)).collect();
    let mut cover = Cover {
        remainder: RemainderScratch::default(),
        p,
        choices,
        masks,
        by_cell,
        order,
        max,
        limit,
        work_limit,
        failed: BTreeSet::new(),
        words: p.len().div_ceil(64),
    };
    cover.visit([0; 7], &mut vec![NONE; p.len()], 0, &mut result);
    bounded(result, work_limit)
}

// An overlap with too many connected subsets can be represented by
// membership variables instead. Each instance has a fixed numbered
// root or an unnumbered contact, and a size interval.
struct Instance {
    vars: Vec<usize>,
    links: Vec<u128>,
    root: usize,
}

struct Symbolic {
    variables: usize,
    groups: Vec<Vec<usize>>,
    clauses: Vec<Vec<usize>>,
    cards: Vec<super::sat::Cardinality>,
    instances: Vec<Instance>,
    whole_max: usize,
    work: u64,
    limit: u64,
    exhausted: bool,
}

impl Symbolic {
    fn new(p: &Puzzle, limit: u64) -> Self {
        Self {
            variables: p.edge_count(),
            groups: vec![Vec::new(); p.len()],
            clauses: Vec::new(),
            cards: Vec::new(),
            instances: Vec::new(),
            whole_max: 0,
            work: 0,
            limit,
            exhausted: false,
        }
    }

    fn variable(&mut self) -> usize {
        let v = self.variables;
        self.variables += 1;
        self.work += 8;
        v
    }

    fn clause(&mut self, clause: Vec<usize>) {
        self.work += 4 + clause.len() as u64;
        self.clauses.push(clause);
    }

    fn whole_blocks(&mut self, p: &Puzzle, choices: BTreeSet<Vec<usize>>) {
        for cells in choices {
            if self.work >= self.limit
                || self.variables >= 500_000
                || self.clauses.len() >= 4_000_000
            {
                self.exhausted = true;
                return;
            }
            let v = self.variable();
            for &i in &cells {
                self.groups[i].push(v);
                for &(j, e) in &p.adjacent[i] {
                    let open = cells.binary_search(&j).is_ok();
                    if !open || i < j {
                        self.clause(vec![v * 2 + 1, e * 2 + usize::from(!open)]);
                    }
                }
            }
        }
    }

    fn overlap(&mut self, g: &Geometry, o: &Overlap) {
        use crate::polyomino::{MaskConstraints, MaskRange};
        let graph = MaskConstraints {
            adjacency: o.links.clone(),
            contacts: o.contacts.clone(),
            requirements: o.required.clone(),
            forbidden: o.forbidden.clone(),
            clues: o.numbers.clone(),
        };
        let numbered = o.numbers.iter().enumerate().fold(0u128, |mask, (i, n)| {
            mask | if n.is_some() { 1 << i } else { 0 }
        });
        for (&n, &allowed) in &o.allowed {
            if n < o.lower || n > o.upper {
                continue;
            }
            let Some(required) = o.forced.get(&n).copied().unwrap_or(Some(0)) else {
                continue;
            };
            let mut may = o.valid & allowed;
            for i in bits(may & numbered) {
                let bit = 1 << i;
                if let Some(range) = graph.restrict(MaskRange {
                    must: bit | required,
                    may,
                    minimum: n,
                    maximum: n,
                }) {
                    if (0..2).all(|c| n <= o.slack[c] || range.may & o.clue_masks[c] != 0) {
                        self.instance(g, o, range, i);
                    }
                }
                may &= !bit;
                if self.exhausted {
                    return;
                }
            }
        }
        let upper = o.upper.min(o.slack[0]).min(o.slack[1]);
        if upper < o.lower {
            return;
        }
        let may = o.valid & !numbered;
        for i in bits(may) {
            for j in bits(o.contacts[i] & may).filter(|&j| j >= i) {
                if let Some(range) = graph.restrict(MaskRange {
                    must: (1 << i) | (1 << j),
                    may,
                    minimum: o.lower,
                    maximum: upper,
                }) {
                    self.instance(g, o, range, i);
                }
                if self.exhausted {
                    return;
                }
            }
        }
    }

    fn instance(
        &mut self,
        g: &Geometry,
        o: &Overlap,
        range: crate::polyomino::MaskRange,
        anchor: usize,
    ) {
        if self.work >= self.limit || self.variables >= 500_000 || self.clauses.len() >= 4_000_000 {
            self.exhausted = true;
            return;
        }
        let mut map = vec![NONE; o.pairs.len()];
        let mut pairs = Vec::new();
        let mut vars = Vec::new();
        let mut slots = vec![NONE; o.pairs.len()];
        for i in bits(range.may) {
            let v = self.variable();
            map[i] = v;
            slots[i] = pairs.len();
            pairs.push(o.pairs[i]);
            vars.push(v);
            for cell in g.pairs[o.pairs[i]].cells {
                self.groups[cell].push(v);
            }
        }
        let root = map[anchor];
        let mut links = Vec::new();
        let mut contacts = vec![root * 2 + 1];
        for i in bits(range.may) {
            let v = map[i];
            let neg = v * 2 + 1;
            if v != root {
                self.clause(vec![neg, root * 2]);
                if range.must & (1 << i) != 0 {
                    self.clause(vec![root * 2 + 1, v * 2]);
                }
            }
            for j in bits(o.required[i] & range.may) {
                self.clause(vec![neg, map[j] * 2]);
            }
            for j in bits(o.forbidden[i] & range.may).filter(|&j| j >= i) {
                if i == j {
                    self.clause(vec![neg]);
                } else {
                    self.clause(vec![neg, map[j] * 2 + 1]);
                }
            }
            for &(e, k, _) in &g.pairs[o.pairs[i]].edges {
                let target = o
                    .pairs
                    .iter()
                    .position(|&j| j == k)
                    .map_or(NONE, |j| map[j]);
                if target == NONE {
                    self.clause(vec![neg, e * 2 + 1]);
                } else if target == v {
                    self.clause(vec![neg, e * 2]);
                } else {
                    self.clause(vec![neg, target * 2 + 1, e * 2]);
                    self.clause(vec![neg, target * 2, e * 2 + 1]);
                }
            }
            links.push(bits(o.links[i] & range.may).fold(0, |mask, j| mask | (1 << slots[j])));
            for j in bits(o.contacts[i] & range.may).filter(|&j| j >= i) {
                if i == j {
                    contacts.push(v * 2);
                } else {
                    let witness = self.variable();
                    self.clause(vec![witness * 2 + 1, v * 2]);
                    self.clause(vec![witness * 2 + 1, map[j] * 2]);
                    contacts.push(witness * 2);
                }
            }
        }
        for color in 0..2 {
            if range.minimum > o.slack[color] {
                let mut clause = vec![root * 2 + 1];
                clause.extend(bits(range.may & o.clue_masks[color]).map(|j| map[j] * 2));
                self.clause(clause);
            }
        }
        self.clause(contacts);
        self.cards.push(super::sat::Cardinality {
            vars: vars.clone(),
            root,
            min: range.minimum,
            max: range.maximum,
            links: links.clone(),
        });
        self.instances.push(Instance { vars, links, root });
    }

    fn solve(
        self,
        p: &Puzzle,
        walls: &[Option<bool>],
        max: usize,
        limit: u64,
        work_limit: u64,
        result: &mut Reading,
    ) {
        use super::sat::{Outcome, Sat};
        let mut sat = Sat::new(self.variables, self.groups);
        sat.cardinalities(self.cards);
        sat.prefer_edges(p.edge_count());
        let mut possible = sat.initialize();
        for clause in self.clauses {
            if !sat.add(clause) {
                possible = false;
            }
        }
        for (e, value) in walls.iter().enumerate() {
            if let Some(wall) = value {
                possible &= sat.add(vec![e * 2 + usize::from(*wall)]);
            }
        }
        while possible && result.answers.len() < max {
            match sat.solve(limit, work_limit) {
                Outcome::Unknown => {
                    result.exhausted = true;
                    break;
                }
                Outcome::Unsat => break,
                Outcome::Model(selected) => {
                    let mut active = vec![false; self.variables];
                    for v in selected {
                        active[v] = true;
                    }
                    let mut cuts = Vec::new();
                    for instance in &self.instances {
                        if !active[instance.root] {
                            continue;
                        }
                        let chosen = instance
                            .vars
                            .iter()
                            .enumerate()
                            .fold(0u128, |mask, (i, &v)| {
                                mask | if active[v] { 1 << i } else { 0 }
                            });
                        let root = instance
                            .vars
                            .iter()
                            .position(|&v| v == instance.root)
                            .unwrap();
                        let mut reached = 1 << root;
                        let mut wave = reached;
                        while wave != 0 {
                            let next = bits(wave).fold(0, |mask, i| mask | instance.links[i]);
                            wave = next & chosen & !reached;
                            reached |= wave;
                        }
                        let mut rest = chosen & !reached;
                        while rest != 0 {
                            let i = rest.trailing_zeros() as usize;
                            let mut component = 1 << i;
                            let mut wave = component;
                            while wave != 0 {
                                let next = bits(wave).fold(0, |mask, j| mask | instance.links[j]);
                                wave = next & rest & !component;
                                component |= wave;
                            }
                            let frontier = bits(component)
                                .fold(0, |mask, j| mask | instance.links[j])
                                & !component;
                            let mut cut = vec![instance.vars[i] * 2 + 1];
                            cut.extend(bits(frontier).map(|j| instance.vars[j] * 2));
                            cuts.push(cut);
                            rest &= !component;
                        }
                    }
                    if cuts.is_empty() {
                        let answer: Vec<_> = active[..p.edge_count()].iter().map(|v| !v).collect();
                        if check_solution(p, &answer).is_ok() {
                            result.answers.push(answer);
                        }
                        cuts.push(
                            active[..p.edge_count()]
                                .iter()
                                .enumerate()
                                .map(|(e, &open)| e * 2 + usize::from(open))
                                .collect(),
                        );
                    }
                    for cut in cuts {
                        possible &= sat.add_at_root(cut);
                    }
                }
            }
        }
        result.nodes += sat.nodes;
        result.work += sat.work;
        result.depth = result.depth.max(sat.depth);
    }
}

fn sat_cover(
    p: &Puzzle,
    choices: &[Vec<usize>],
    by_cell: Vec<Vec<usize>>,
    max: usize,
    limit: u64,
    work_limit: u64,
    result: &mut Reading,
) {
    use super::sat::{Outcome, Sat};
    // A complete block is connected. If no candidate joins two
    // regions, their exact covers are independent, and the solution
    // sets combine by Cartesian product.
    if by_cell.iter().any(Vec::is_empty) {
        return;
    }
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<_> = (0..p.len()).collect();
    for cells in choices {
        let a = root(&mut parent, cells[0]);
        for &i in &cells[1..] {
            let b = root(&mut parent, i);
            parent[b] = a;
            result.work += 1;
        }
    }
    let mut components = BTreeMap::<usize, Vec<usize>>::new();
    for i in 0..p.len() {
        components.entry(root(&mut parent, i)).or_default().push(i);
    }
    let mut component_cells: Vec<_> = components.into_values().collect();
    component_cells.sort_by_key(|cells| (cells.len(), cells[0]));
    let mut combined: Vec<Vec<usize>> = vec![Vec::new()];
    let mut exhausted = false;
    let mut local = vec![NONE; choices.len()];
    for cells in component_cells {
        let mut ids: Vec<_> = cells
            .iter()
            .flat_map(|&i| by_cell[i].iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        for (k, &id) in ids.iter().enumerate() {
            local[id] = k;
        }
        let groups = cells
            .iter()
            .map(|&i| by_cell[i].iter().map(|&k| local[k]).collect())
            .collect();
        let mut sat = Sat::new(ids.len(), groups);
        if !sat.initialize() {
            return;
        }
        let node_cap = limit.saturating_sub(result.nodes);
        let work_cap = work_limit.saturating_sub(result.work);
        let mut models = Vec::new();
        let mut component_exhausted = false;
        while models.len() < max {
            match sat.solve(node_cap, work_cap) {
                Outcome::Unknown => {
                    component_exhausted = true;
                    break;
                }
                Outcome::Unsat => break,
                Outcome::Model(selected) => {
                    models.push(selected.iter().map(|&k| ids[k]).collect::<Vec<_>>());
                    if !sat.exclude_model(&selected) {
                        break;
                    }
                }
            }
        }
        result.nodes += sat.nodes;
        result.work += sat.work;
        result.depth = result.depth.max(sat.depth);
        if models.is_empty() {
            result.exhausted = component_exhausted;
            return;
        }
        exhausted |= component_exhausted;
        let mut next = Vec::new();
        'combine: for old in &combined {
            for model in &models {
                let mut choices = old.clone();
                choices.extend(model);
                next.push(choices);
                if next.len() >= max {
                    break 'combine;
                }
            }
        }
        combined = next;
    }
    for selected in combined {
        let mut used = vec![NONE; p.len()];
        for k in selected {
            for &i in &choices[k] {
                used[i] = k;
            }
        }
        let answer: Vec<_> = p.edges().iter().map(|&(a, b)| used[a] != used[b]).collect();
        debug_assert!(check_solution(p, &answer).is_ok());
        if check_solution(p, &answer).is_ok() {
            result.answers.push(answer);
        }
    }
    result.exhausted = exhausted && result.answers.len() < max;
}

fn bounded(mut result: Reading, limit: u64) -> Reading {
    if result.work > limit {
        result.work = limit;
        result.exhausted = true;
    }
    result
}

// Exact-cover propagation on bit sets of placements. When a square has a
// small domain, placements incompatible with every alternative can be
// removed without making an assumption.
struct ArcCover<'a> {
    remainder: RemainderScratch,
    p: &'a Puzzle,
    choices: Vec<Vec<usize>>,
    by_cell: Vec<Vec<(usize, u64)>>,
    order: Vec<usize>,
    active: Vec<u64>,
    reasons: Vec<usize>,
    reason_pool: Vec<(usize, Mask)>,
    buffers: Vec<(Vec<u64>, Vec<u64>)>,
    trail: Vec<usize>,
    selected: Vec<usize>,
    selected_depth: Vec<usize>,
    nogoods: Vec<Vec<Vec<usize>>>,
    learned: usize,
    failed: BTreeSet<Mask>,
    max: usize,
    limit: u64,
    work_limit: u64,
}

impl ArcCover<'_> {
    fn conflicts(&self, k: usize, scratch: &mut [u64], work: &mut u64) {
        scratch.fill(0);
        for &i in &self.choices[k] {
            for &(word, bits) in &self.by_cell[i] {
                scratch[word] |= bits & self.active[word];
                *work += 1;
            }
        }
    }

    fn disable(&mut self, mask: &[u64], reason: Mask, work: &mut u64) -> bool {
        let checkpoint = self.trail.len();
        for (word, &remove) in mask.iter().enumerate() {
            let mut bits = self.active[word] & remove;
            self.active[word] &= !bits;
            while bits != 0 {
                let k = word * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                self.reasons[k] = self.reason_pool.len();
                self.trail.push(k);
                *work += 1;
            }
        }
        if self.trail.len() == checkpoint {
            return false;
        }
        self.reason_pool.push((checkpoint, reason));
        true
    }

    fn restore(&mut self, checkpoint: usize) {
        while self.trail.len() > checkpoint {
            let k = self.trail.pop().unwrap();
            self.active[k / 64] |= 1 << (k % 64);
        }
        while self
            .reason_pool
            .last()
            .is_some_and(|(start, _)| *start >= checkpoint)
        {
            self.reason_pool.pop();
        }
    }

    // Union the explanations of all unavailable placements of this cell.
    // A placement disabled by arc consistency inherits the explanations
    // of the alternatives that had already disappeared.
    fn cell_conflict(&self, i: usize, work: &mut u64) -> Mask {
        let mut reason = [0; 7];
        for &(word, bits) in &self.by_cell[i] {
            let mut absent = bits & !self.active[word];
            while absent != 0 {
                let k = word * 64 + absent.trailing_zeros() as usize;
                absent &= absent - 1;
                for (a, b) in reason.iter_mut().zip(self.reason_pool[self.reasons[k]].1) {
                    *a |= b;
                }
                *work += 1;
            }
        }
        reason
    }

    fn learned_conflict(&self, k: usize, depth: usize) -> Option<Mask> {
        for others in &self.nogoods[k] {
            if others.iter().all(|&i| self.selected_depth[i] != NONE) {
                let mut reason = [0; 7];
                reason[depth / 64] |= 1 << (depth % 64);
                for &i in others {
                    let d = self.selected_depth[i];
                    reason[d / 64] |= 1 << (d % 64);
                }
                return Some(reason);
            }
        }
        None
    }

    fn learn(&mut self, reason: Mask) {
        let count: usize = reason.iter().map(|v| v.count_ones() as usize).sum();
        if count == 0 || count > 8 || self.learned >= 100_000 {
            return;
        }
        let mut chosen: Vec<_> = self
            .selected
            .iter()
            .enumerate()
            .filter_map(|(d, &k)| (reason[d / 64] & (1 << (d % 64)) != 0).then_some(k))
            .collect();
        chosen.sort_unstable();
        if chosen.len() != count {
            return;
        }
        let pivot = chosen[0];
        let rest = chosen[1..].to_vec();
        if self.nogoods[pivot].contains(&rest) {
            return;
        }
        self.learned += 1;
        for &k in &chosen {
            self.nogoods[k].push(chosen.iter().copied().filter(|&j| k != j).collect());
        }
    }

    fn visit(
        &mut self,
        occupied: Mask,
        used: &mut [usize],
        depth: usize,
        result: &mut Reading,
    ) -> Option<Mask> {
        if depth == self.buffers.len() {
            self.buffers
                .push((vec![0; self.active.len()], vec![0; self.active.len()]));
        }
        let (mut scratch, mut bad) = std::mem::take(&mut self.buffers[depth]);
        let reason = self.visit_inner(occupied, used, depth, result, &mut scratch, &mut bad);
        self.buffers[depth] = (scratch, bad);
        reason
    }

    fn visit_inner(
        &mut self,
        occupied: Mask,
        used: &mut [usize],
        depth: usize,
        result: &mut Reading,
        scratch: &mut [u64],
        bad: &mut [u64],
    ) -> Option<Mask> {
        if result.exhausted || result.answers.len() >= self.max {
            return None;
        }
        if result.nodes >= self.limit || result.work >= self.work_limit {
            result.exhausted = true;
            return None;
        }
        result.nodes += 1;
        result.depth = result.depth.max(depth as u32);
        if self.failed.contains(&occupied) {
            return Some(depth_mask(depth));
        }
        let before = result.answers.len();
        let mut best = Vec::new();
        let mut pivot = NONE;
        'propagate: loop {
            let mut best_count = usize::MAX;
            for pos in 0..self.order.len() {
                let i = self.order[pos];
                if used[i] != NONE {
                    continue;
                }
                let cap = best_count.max(5);
                let mut options = Vec::new();
                for &(word, bits) in &self.by_cell[i] {
                    result.work += 1;
                    let mut bits = bits & self.active[word];
                    while bits != 0 {
                        options.push(word * 64 + bits.trailing_zeros() as usize);
                        bits &= bits - 1;
                    }
                    if options.len() >= cap {
                        break;
                    }
                }
                if options.len() < best_count {
                    best_count = options.len();
                    best = options.clone();
                    pivot = i;
                }
                if best_count <= 1 {
                    break;
                }
                if options.len() <= 4 {
                    bad.fill(u64::MAX);
                    for &k in &options {
                        self.conflicts(k, scratch, &mut result.work);
                        for (a, b) in bad.iter_mut().zip(scratch.iter()) {
                            *a &= *b;
                        }
                        result.work += bad.len() as u64;
                    }
                    for &k in &options {
                        bad[k / 64] &= !(1 << (k % 64));
                    }
                    if bad.iter().zip(&self.active).any(|(&a, &b)| a & b != 0) {
                        let reason = self.cell_conflict(i, &mut result.work);
                        self.disable(bad, reason, &mut result.work);
                        if result.work >= self.work_limit {
                            result.exhausted = true;
                            return None;
                        }
                        continue 'propagate;
                    }
                }
            }
            if result.work >= self.work_limit {
                result.exhausted = true;
                return None;
            }
            if best_count == usize::MAX {
                let answer: Vec<_> = self
                    .p
                    .edges()
                    .iter()
                    .map(|&(a, b)| used[a] != used[b])
                    .collect();
                if check_solution(self.p, &answer).is_ok() {
                    result.answers.push(answer);
                    return None;
                }
                return Some(depth_mask(depth));
            }
            break;
        }
        let mut conflict = self.cell_conflict(pivot, &mut result.work);
        for k in best {
            if let Some(mut reason) = self.learned_conflict(k, depth) {
                reason[depth / 64] &= !(1 << (depth % 64));
                for (a, b) in conflict.iter_mut().zip(reason) {
                    *a |= b;
                }
                continue;
            }
            self.selected.push(k);
            self.selected_depth[k] = depth;
            let mut next = occupied;
            for &i in &self.choices[k] {
                used[i] = depth;
                next[i / 64] |= 1 << (i % 64);
            }
            let checkpoint = self.trail.len();
            self.conflicts(k, scratch, &mut result.work);
            let mut reason = [0; 7];
            reason[depth / 64] |= 1 << (depth % 64);
            self.disable(scratch, reason, &mut result.work);
            let failure = if self.remainder.check(self.p, used, &mut result.work) {
                self.visit(next, used, depth + 1, result)
            } else {
                Some(depth_mask(depth + 1))
            };
            if let Some(reason) = failure {
                self.learn(reason);
            }
            self.selected.pop();
            self.selected_depth[k] = NONE;
            self.restore(checkpoint);
            for &i in &self.choices[k] {
                used[i] = NONE;
            }
            if result.exhausted || result.answers.len() >= self.max {
                return None;
            }
            if let Some(mut reason) = failure {
                if reason[depth / 64] & (1 << (depth % 64)) == 0 && result.answers.len() == before {
                    return Some(reason);
                }
                reason[depth / 64] &= !(1 << (depth % 64));
                for (a, b) in conflict.iter_mut().zip(reason) {
                    *a |= b;
                }
            }
        }
        if result.answers.len() == before {
            if self.failed.len() < 500_000 {
                self.failed.insert(occupied);
            }
            Some(conflict)
        } else {
            None
        }
    }
}

fn arc_cover(
    p: &Puzzle,
    choices: Vec<Vec<usize>>,
    by_cell: &[Vec<usize>],
    max: usize,
    limit: u64,
    work_limit: u64,
    result: &mut Reading,
) {
    let mut sparse = vec![Vec::<(usize, u64)>::new(); p.len()];
    for (i, list) in by_cell.iter().enumerate() {
        for &k in list {
            let word = k / 64;
            if sparse[i].last().is_none_or(|&(w, _)| w != word) {
                sparse[i].push((word, 0));
            }
            sparse[i].last_mut().unwrap().1 |= 1 << (k % 64);
        }
    }
    let mut order: Vec<_> = (0..p.len()).collect();
    order.sort_by_key(|&i| (by_cell[i].len(), i));
    let active = vec![u64::MAX; choices.len().div_ceil(64)];
    let total = choices.len();
    let mut cover = ArcCover {
        remainder: RemainderScratch::default(),
        p,
        choices,
        by_cell: sparse,
        order,
        active,
        reasons: vec![NONE; total],
        reason_pool: Vec::new(),
        buffers: Vec::new(),
        trail: Vec::new(),
        selected: Vec::new(),
        selected_depth: vec![NONE; total],
        nogoods: vec![Vec::new(); total],
        learned: 0,
        failed: BTreeSet::new(),
        max,
        limit,
        work_limit,
    };
    cover.visit([0; 7], &mut vec![NONE; p.len()], 0, result);
}

pub(crate) struct CatalogProof {
    pub marks: Vec<(usize, bool)>,
    pub focus: Vec<usize>,
    pub candidates: usize,
    pub complete: bool,
    pub state: Option<Vec<Option<bool>>>,
}

fn common_edge(
    p: &Puzzle,
    walls: &[Option<bool>],
    pivot: usize,
    choices: &[&[usize]],
    work: &mut u64,
    limit: u64,
) -> Option<CatalogProof> {
    let first = choices.first()?;
    if *work >= limit {
        return None;
    }
    if choices.len() == 1 {
        if p.edge_count() as u64 > limit.saturating_sub(*work) {
            return None;
        }
        let marks: Vec<_> = p
            .edges()
            .iter()
            .enumerate()
            .filter_map(|(e, &(a, b))| {
                let a = first.binary_search(&a).is_ok();
                let b = first.binary_search(&b).is_ok();
                (walls[e].is_none() && (a || b)).then_some((e, a != b))
            })
            .collect();
        *work = work.saturating_add(p.edge_count() as u64).min(limit);
        return (!marks.is_empty()).then_some(CatalogProof {
            marks,
            focus: first.to_vec(),
            candidates: 1,
            complete: true,
            state: None,
        });
    }
    // Cells shared by every placement belong to this same block.
    let mut focus = Vec::new();
    for &i in *first {
        if choices.len() as u64 > limit.saturating_sub(*work) {
            return None;
        }
        *work += choices.len() as u64;
        if choices.iter().all(|cells| cells.binary_search(&i).is_ok()) {
            focus.push(i);
        }
    }
    let mut edges: Vec<_> = focus
        .iter()
        .flat_map(|&i| p.adjacent[i].iter().map(|&(_, e)| e))
        .collect();
    if choices.len() <= 1_000 {
        edges.extend(0..p.edge_count());
    }
    edges.sort_unstable();
    edges.dedup();
    let mut marks = Vec::new();
    'edges: for e in edges {
        if walls[e].is_some() {
            continue;
        }
        let (a, b) = p.edges()[e];
        let mut values = 0u8;
        for cells in choices {
            if *work >= limit {
                break 'edges;
            }
            *work += 1;
            let a = cells.binary_search(&a).is_ok();
            let b = cells.binary_search(&b).is_ok();
            values |= match (a, b) {
                (true, true) => 1,
                (true, false) | (false, true) => 2,
                (false, false) => 3,
            };
            if values == 3 {
                break;
            }
        }
        if values == 1 || values == 2 {
            marks.push((e, values == 2));
        }
    }
    debug_assert!(focus.contains(&pivot));
    (!marks.is_empty()).then_some(CatalogProof {
        marks,
        focus,
        candidates: choices.len(),
        complete: false,
        state: None,
    })
}

fn complete_catalog_proof(
    p: &Puzzle,
    walls: &[Option<bool>],
    choices: &[Vec<usize>],
    work: &mut u64,
    limit: u64,
) -> Option<CatalogProof> {
    let mut by_cell = vec![Vec::new(); p.len()];
    for (k, cells) in choices.iter().enumerate() {
        for &i in cells {
            by_cell[i].push(k);
        }
    }
    let mut order: Vec<_> = (0..p.len())
        .filter(|&i| p.adjacent[i].iter().any(|&(_, e)| walls[e].is_none()))
        .collect();
    order.sort_by_key(|&i| (by_cell[i].len(), i));
    for i in order {
        let list: Vec<_> = by_cell[i].iter().map(|&k| choices[k].as_slice()).collect();
        if let Some(proof) = common_edge(p, walls, i, &list, work, limit) {
            return Some(proof);
        }
    }
    None
}

pub(crate) fn catalog_deduction(
    p: &Puzzle,
    walls: &[Option<bool>],
    nodes: u64,
    work_limit: u64,
    cache: &mut CatalogCache,
) -> (Option<CatalogProof>, u64, u64, u64) {
    if p.len() > 400 || nodes == 0 || work_limit == 0 {
        return (None, 0, 0, 0);
    }
    let mut work = 0;
    if cache.refine(p, walls, &mut work, work_limit) {
        let choices = cache.choices.as_mut().unwrap();
        let cap = work.saturating_add(20_000_000).min(work_limit);
        filter_catalog(p, choices, &mut work, cap);
        return (
            complete_catalog_proof(p, walls, choices, &mut work, work_limit),
            0,
            work,
            0,
        );
    }
    if work >= work_limit {
        return (None, 0, work, 0);
    }
    let g = Geometry::new(p);
    work += g.setup_work();
    let mut domains = g.domains();
    let mut state = walls.to_vec();
    let Ok(Some(info)) = g.propagate(p, &mut domains, &mut state, &mut work, work_limit) else {
        return (None, 0, work, 0);
    };
    if let Some(w) = info.witness {
        return (
            Some(CatalogProof {
                marks: vec![(w.edge, w.wall)],
                focus: vec![w.cell],
                candidates: w.candidates,
                complete: false,
                state: Some(state),
            }),
            0,
            work,
            0,
        );
    }
    let Some(flows) = RegionFlows::from_domains(p, &state, &g, &domains) else {
        return (None, 0, work, 0);
    };
    let mut catalog = Catalog {
        p,
        walls: &state,
        g: &g,
        choices: BTreeSet::new(),
        nodes: 0,
        checks: 0,
        work: 0,
        work_limit: work_limit.saturating_sub(work),
        limit: nodes.min(500_000).min(work_limit.saturating_sub(work) / 16),
        exhausted: false,
        pivot: None,
        flow_cache: Some(&flows),
        check_remainder: true,
        remainder: RemainderScratch::default(),
        used: Vec::new(),
    };
    catalog.build(&domains);
    let mut used = catalog.nodes;
    let mut checks = catalog.checks;
    work += catalog.work;
    let mut order: Vec<_> = (0..p.len())
        .filter(|&i| p.adjacent[i].iter().any(|&(_, e)| walls[e].is_none()))
        .collect();
    order.sort_by_key(|&i| (info.counts[i], i));
    if !catalog.exhausted {
        let mut choices: Vec<_> = catalog.choices.into_iter().collect();
        let cap = work.saturating_add(20_000_000).min(work_limit);
        filter_catalog(p, &mut choices, &mut work, cap);
        let proof = complete_catalog_proof(p, walls, &choices, &mut work, work_limit);
        cache.choices = Some(choices);
        return (proof, used, work, checks);
    } else {
        let mut lists = Vec::new();
        for i in order.into_iter().take(64) {
            let cap = nodes
                .saturating_sub(used)
                .min(100_000)
                .min(work_limit.saturating_sub(work) / 16);
            if cap == 0 {
                break;
            }
            let mut local = Catalog {
                p,
                walls: &state,
                g: &g,
                choices: BTreeSet::new(),
                nodes: 0,
                checks: 0,
                work: 0,
                work_limit: work_limit.saturating_sub(work),
                limit: cap,
                exhausted: false,
                pivot: Some(i),
                flow_cache: Some(&flows),
                check_remainder: true,
                remainder: RemainderScratch::default(),
                used: Vec::new(),
            };
            local.build(&domains);
            used += local.nodes;
            checks += local.checks;
            work += local.work;
            if !local.exhausted {
                let choices: Vec<_> = local.choices.iter().map(Vec::as_slice).collect();
                if let Some(proof) = common_edge(p, walls, i, &choices, &mut work, work_limit) {
                    return (Some(proof), used, work, checks);
                }
                if !local.choices.is_empty() {
                    lists.push((
                        i,
                        local
                            .choices
                            .into_iter()
                            .map(|cells| (mask(&cells), cells))
                            .collect::<Vec<_>>(),
                    ));
                }
            }
        }
        // A complete anchored list remains useful even if the whole
        // catalog could not be completed. Every placement must agree
        // with, or be disjoint from, at least one placement of each
        // other complete list.
        let words = p.len().div_ceil(64);
        let mut changed = true;
        while changed && work < work_limit {
            changed = false;
            lists.sort_by_key(|(i, list)| (list.len(), *i));
            for a in 0..lists.len() {
                if lists[a].1.len() > 32 {
                    break;
                }
                let source: Vec<_> = lists[a].1.iter().map(|(m, _)| *m).collect();
                for (b, (pivot, placements)) in lists.iter_mut().enumerate() {
                    if a == b {
                        continue;
                    }
                    let before = placements.len();
                    placements.retain(|(candidate, _)| {
                        if source.len() as u64 > work_limit.saturating_sub(work) {
                            work = work_limit;
                            return true;
                        }
                        work += source.len() as u64;
                        source
                            .iter()
                            .any(|m| m == candidate || !overlaps(m, candidate, words))
                    });
                    if placements.len() != before {
                        changed = true;
                        let list: Vec<_> = placements
                            .iter()
                            .map(|(_, cells)| cells.as_slice())
                            .collect();
                        if let Some(proof) =
                            common_edge(p, walls, *pivot, &list, &mut work, work_limit)
                        {
                            return (Some(proof), used, work, checks);
                        }
                    }
                    if work >= work_limit {
                        break;
                    }
                }
                if work >= work_limit {
                    break;
                }
            }
        }
    }
    (None, used, work, checks)
}

struct LazyCover<'a> {
    remainder: RemainderScratch,
    p: &'a Puzzle,
    g: &'a Geometry,
    base: &'a [Option<bool>],
    domains: &'a Domains,
    flows: RegionFlows,
    cache: Vec<Option<Vec<Vec<usize>>>>,
    attempted: Vec<bool>,
    order: Vec<usize>,
    max: usize,
    limit: u64,
    work_limit: u64,
    failed: BTreeSet<Mask>,
    dynamic: bool,
}

impl LazyCover<'_> {
    fn catalog(
        &self,
        pivot: usize,
        walls: &[Option<bool>],
        domains: &Domains,
        cap: u64,
        flows: Option<&RegionFlows>,
        result: &mut Reading,
    ) -> Option<Vec<Vec<usize>>> {
        let mut catalog = Catalog {
            p: self.p,
            walls,
            g: self.g,
            choices: BTreeSet::new(),
            nodes: 0,
            checks: 0,
            work: 0,
            work_limit: self.work_limit.saturating_sub(result.work),
            limit: cap
                .min(self.limit.saturating_sub(result.nodes))
                .min(self.work_limit.saturating_sub(result.work) / 16),
            exhausted: false,
            pivot: Some(pivot),
            flow_cache: flows,
            check_remainder: true,
            remainder: RemainderScratch::default(),
            used: Vec::new(),
        };
        catalog.build(domains);
        result.nodes += catalog.nodes;
        result.catalog_units += catalog.nodes;
        result.catalog_checks += catalog.checks;
        result.work = result.work.saturating_add(catalog.work);
        if catalog.exhausted {
            None
        } else {
            Some(catalog.choices.into_iter().collect())
        }
    }

    fn visit(&mut self, occupied: Mask, used: &mut [usize], blocks: usize, result: &mut Reading) {
        if result.exhausted || result.answers.len() >= self.max {
            return;
        }
        if result.nodes >= self.limit || result.work >= self.work_limit {
            result.exhausted = true;
            return;
        }
        result.nodes += 1;
        result.depth = result.depth.max(blocks as u32);
        if self.failed.contains(&occupied) {
            return;
        }
        if used.iter().all(|&i| i != NONE) {
            let answer: Vec<_> = self
                .p
                .edges()
                .iter()
                .map(|&(a, b)| used[a] != used[b])
                .collect();
            if check_solution(self.p, &answer).is_ok() {
                result.answers.push(answer);
            }
            return;
        }
        let mut best: Option<Vec<Vec<usize>>> = None;
        let mut attempts = 0;
        for &i in &self.order {
            if used[i] != NONE {
                continue;
            }
            if !self.attempted[i]
                && best.as_ref().is_none_or(|b| b.len() > 4)
                && (attempts < 3 || best.is_none())
            {
                self.attempted[i] = true;
                self.cache[i] = self.catalog(
                    i,
                    self.base,
                    self.domains,
                    100_000,
                    Some(&self.flows),
                    result,
                );
                attempts += 1;
            }
            if let Some(list) = &self.cache[i] {
                let cap = best.as_ref().map_or(usize::MAX, Vec::len);
                let mut choices = Vec::new();
                for cells in list {
                    result.work += 1;
                    if cells.iter().all(|&c| used[c] == NONE) {
                        choices.push(cells.clone());
                    }
                    if choices.len() >= cap {
                        break;
                    }
                }
                if choices.len() < cap {
                    best = Some(choices);
                }
            }
            if best.as_ref().is_some_and(|b| b.len() <= 1) {
                break;
            }
            if result.nodes >= self.limit || result.work >= self.work_limit {
                result.exhausted = true;
                return;
            }
        }
        if best.is_none()
            || (blocks.is_multiple_of(4)
                && blocks > 0
                && best.as_ref().is_some_and(|b| b.len() > 16))
        {
            let mut walls = self.base.to_vec();
            for (e, &(a, b)) in self.p.edges().iter().enumerate() {
                if used[a] != NONE || used[b] != NONE {
                    walls[e] = Some(used[a] != used[b]);
                }
            }
            let mut d = self.domains.clone();
            let cap = if best.is_none() {
                self.work_limit
            } else {
                result.work.saturating_add(2_000_000).min(self.work_limit)
            };
            match self
                .g
                .propagate(self.p, &mut d, &mut walls, &mut result.work, cap)
            {
                Err(()) => return,
                Ok(None) => {
                    if best.is_none() {
                        result.exhausted = true;
                        return;
                    }
                }
                Ok(Some(info)) => {
                    let Some(flows) = RegionFlows::from_domains(self.p, &walls, self.g, &d) else {
                        return;
                    };
                    let mut order: Vec<_> = self
                        .order
                        .iter()
                        .copied()
                        .filter(|&i| used[i] == NONE)
                        .collect();
                    order.sort_by_key(|&i| (info.counts[i], i));
                    let attempts = if best.is_none() { order.len() } else { 3 };
                    for i in order.into_iter().take(attempts) {
                        let cap = if best.is_none() { 500_000 } else { 50_000 };
                        if let Some(choices) =
                            self.catalog(i, &walls, &d, cap, Some(&flows), result)
                        {
                            if best.as_ref().is_none_or(|b| choices.len() < b.len()) {
                                best = Some(choices);
                            }
                            if !self.dynamic || best.as_ref().is_some_and(|b| b.len() <= 4) {
                                break;
                            }
                        }
                        if result.nodes >= self.limit || result.work >= self.work_limit {
                            break;
                        }
                    }
                }
            }
        }
        let Some(best) = best else {
            result.exhausted = true;
            return;
        };
        let before = result.answers.len();
        for cells in best {
            let mut next = occupied;
            for &i in &cells {
                used[i] = blocks;
                next[i / 64] |= 1 << (i % 64);
            }
            // The candidate catalog is exact for the selected cell. The
            // occupied mask is enough to memoize an impossible remainder.
            if self.remainder.check(self.p, used, &mut result.work) {
                self.visit(next, used, blocks + 1, result);
            }
            for &i in &cells {
                used[i] = NONE;
            }
            if result.exhausted || result.answers.len() >= self.max {
                return;
            }
        }
        if result.answers.len() == before && self.failed.len() < 500_000 {
            self.failed.insert(occupied);
        }
    }
}

#[cfg(test)]
pub(super) fn compare_remainder_filters(p: &Puzzle, expected: &[Vec<bool>]) {
    let g = Geometry::new(p);
    let mut domains = g.domains();
    let mut walls = vec![None; p.edge_count()];
    if g.propagate(p, &mut domains, &mut walls, &mut 0, u64::MAX)
        .is_err()
    {
        assert!(expected.is_empty());
        return;
    }
    let mut catalog = Catalog {
        p,
        walls: &walls,
        g: &g,
        choices: BTreeSet::new(),
        nodes: 0,
        checks: 0,
        work: 0,
        work_limit: u64::MAX,
        limit: u64::MAX,
        exhausted: false,
        pivot: None,
        flow_cache: None,
        check_remainder: false,
        remainder: RemainderScratch::default(),
        used: Vec::new(),
    };
    catalog.build(&domains);
    assert!(!catalog.exhausted);
    let raw: Vec<_> = std::mem::take(&mut catalog.choices).into_iter().collect();
    let mut screened = raw.clone();
    filter_catalog(p, &mut screened, &mut 0, u64::MAX);
    filter_remainders(p, &mut screened, &mut 0, u64::MAX);
    filter_catalog(p, &mut screened, &mut 0, u64::MAX);
    catalog.check_remainder = true;
    catalog.build(&domains);
    assert!(!catalog.exhausted);
    let early: Vec<_> = catalog.choices.into_iter().collect();
    for choices in [raw, screened, early] {
        let mut result = search_choices(
            p,
            choices.clone(),
            usize::MAX,
            u64::MAX,
            u64::MAX,
            Reading::default(),
        );
        assert!(!result.exhausted);
        result.answers.sort();
        assert_eq!(result.answers, expected);
        // Narrow the complete catalog by a known edge, and compare
        // the full set of compatible answers to independent enumeration.
        for e in 0..p.edge_count() {
            for value in [false, true] {
                let mut cache = CatalogCache {
                    choices: Some(choices.clone()),
                };
                let mut partial = vec![None; p.edge_count()];
                partial[e] = Some(value);
                assert!(cache.refine(p, &partial, &mut 0, u64::MAX));
                let mut result = search_choices(
                    p,
                    cache.choices.unwrap(),
                    usize::MAX,
                    u64::MAX,
                    u64::MAX,
                    Reading::default(),
                );
                result.answers.sort();
                let compatible: Vec<_> =
                    expected.iter().filter(|a| a[e] == value).cloned().collect();
                assert!(!result.exhausted);
                assert_eq!(result.answers, compatible);
            }
        }
    }
}

#[cfg(test)]
pub(super) fn compare_symbolic(p: &Puzzle, partial: &[Option<bool>], expected: &[Vec<bool>]) {
    let g = Geometry::new(p);
    let mut d = g.domains();
    let mut state = partial.to_vec();
    if g.propagate(p, &mut d, &mut state, &mut 0, u64::MAX)
        .is_err()
    {
        assert!(expected.is_empty());
        return;
    }
    let mut catalog = Catalog {
        p,
        walls: &state,
        g: &g,
        choices: BTreeSet::new(),
        nodes: 0,
        checks: 0,
        work: 0,
        work_limit: u64::MAX,
        limit: 100_000,
        exhausted: false,
        pivot: None,
        flow_cache: None,
        check_remainder: true,
        remainder: RemainderScratch::default(),
        used: Vec::new(),
    };
    catalog.build(&d);
    assert!(!catalog.exhausted);
    let choices: Vec<_> = std::mem::take(&mut catalog.choices).into_iter().collect();
    let mut by_cell = vec![Vec::new(); p.len()];
    for (k, cells) in choices.iter().enumerate() {
        for &i in cells {
            by_cell[i].push(k);
        }
    }
    let mut result = Reading::default();
    sat_cover(
        p,
        &choices,
        by_cell,
        usize::MAX,
        100_000,
        u64::MAX,
        &mut result,
    );
    assert!(!result.exhausted);
    result.answers.sort();
    assert_eq!(result.answers, expected, "whole block exact cover");
    let mut symbolic = Symbolic::new(p, u64::MAX);
    catalog.build_inner(&d, Some(&mut symbolic));
    assert!(!catalog.exhausted && !symbolic.exhausted);
    let mut result = Reading::default();
    symbolic.solve(p, &state, usize::MAX, 100_000, u64::MAX, &mut result);
    assert!(!result.exhausted);
    result.answers.sort();
    assert_eq!(result.answers, expected, "symbolic overlap exact cover");
    let mut hybrid = Symbolic::new(p, u64::MAX);
    hybrid.whole_max = 2;
    catalog.build_inner(&d, Some(&mut hybrid));
    hybrid.whole_blocks(p, catalog.choices);
    assert!(!catalog.exhausted && !hybrid.exhausted);
    let mut result = Reading::default();
    hybrid.solve(p, &state, usize::MAX, 100_000, u64::MAX, &mut result);
    assert!(!result.exhausted);
    result.answers.sort();
    assert_eq!(result.answers, expected, "hybrid exact cover");
}

#[cfg(test)]
pub(super) fn compare_cover_methods(p: &Puzzle, partial: &[Option<bool>], expected: &[Vec<bool>]) {
    let g = Geometry::new(p);
    let mut d = g.domains();
    let mut state = partial.to_vec();
    g.propagate(p, &mut d, &mut state, &mut 0, u64::MAX)
        .unwrap()
        .unwrap();
    let mut catalog = Catalog {
        p,
        walls: &state,
        g: &g,
        choices: BTreeSet::new(),
        nodes: 0,
        checks: 0,
        work: 0,
        work_limit: u64::MAX,
        limit: 100_000,
        exhausted: false,
        pivot: None,
        flow_cache: None,
        check_remainder: true,
        remainder: RemainderScratch::default(),
        used: Vec::new(),
    };
    catalog.build(&d);
    assert!(!catalog.exhausted);
    let choices: Vec<_> = catalog.choices.into_iter().collect();
    let mut by_cell = vec![Vec::new(); p.len()];
    for (k, cells) in choices.iter().enumerate() {
        for &i in cells {
            by_cell[i].push(k);
        }
    }
    let mut arc = Reading::default();
    arc_cover(
        p,
        choices,
        &by_cell,
        usize::MAX,
        100_000,
        u64::MAX,
        &mut arc,
    );
    assert!(!arc.exhausted);
    arc.answers.sort();
    assert_eq!(arc.answers, expected);
    let mut lazy = LazyCover {
        remainder: RemainderScratch::default(),
        p,
        g: &g,
        base: &state,
        domains: &d,
        flows: RegionFlows::from_domains(p, &state, &g, &d).unwrap(),
        cache: (0..p.len()).map(|_| None).collect(),
        attempted: vec![false; p.len()],
        order: (0..p.len()).collect(),
        max: usize::MAX,
        limit: 100_000,
        work_limit: u64::MAX,
        failed: BTreeSet::new(),
        dynamic: true,
    };
    let mut result = Reading::default();
    lazy.visit([0; 7], &mut vec![NONE; p.len()], 0, &mut result);
    assert!(!result.exhausted);
    result.answers.sort();
    assert_eq!(result.answers, expected);
}
