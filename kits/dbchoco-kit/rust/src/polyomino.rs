//! Free polyomino geometry. Coordinates are (column, row).
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub type Cell = (i32, i32);
pub type ShapeKey = Vec<Cell>;
const NEIGHBORS: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

fn normalize(mut cells: ShapeKey) -> ShapeKey {
    let x = cells.iter().map(|c| c.0).min().unwrap_or(0);
    let y = cells.iter().map(|c| c.1).min().unwrap_or(0);
    for c in &mut cells {
        c.0 -= x;
        c.1 -= y;
    }
    cells.sort_unstable();
    cells.dedup();
    cells
}

pub fn transform((mut x, mut y): Cell, direction: u8) -> Cell {
    if direction & 1 != 0 {
        std::mem::swap(&mut x, &mut y);
    }
    (
        if direction & 2 != 0 { -x } else { x },
        if direction & 4 != 0 { -y } else { y },
    )
}

pub fn orientations(cells: &[Cell]) -> Vec<ShapeKey> {
    let mut result: Vec<_> = (0..8)
        .map(|dir| normalize(cells.iter().map(|&c| transform(c, dir)).collect()))
        .collect();
    result.sort_unstable();
    result.dedup();
    result
}

pub fn canonical(cells: &[Cell]) -> ShapeKey {
    (0..8)
        .map(|dir| normalize(cells.iter().map(|&c| transform(c, dir)).collect()))
        .min()
        .unwrap_or_default()
}

fn neighbors(width: usize, i: usize) -> [Option<usize>; 4] {
    [
        i.checked_sub(width),
        i.checked_add(width),
        (!i.is_multiple_of(width)).then(|| i - 1),
        (i % width + 1 < width).then(|| i + 1),
    ]
}

fn connected(width: usize, cells: &[usize]) -> bool {
    let mut reached = BTreeSet::from([cells[0]]);
    let mut pending = vec![cells[0]];
    while let Some(i) = pending.pop() {
        for j in neighbors(width, i).into_iter().flatten() {
            if cells.binary_search(&j).is_ok() && reached.insert(j) {
                pending.push(j);
            }
        }
    }
    reached.len() == cells.len()
}

pub(crate) fn coordinates(width: usize, cells: &[usize]) -> ShapeKey {
    cells
        .iter()
        .map(|&i| ((i % width) as i32, (i / width) as i32))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShapeInfo {
    pub size: usize,
    pub name: Option<&'static str>,
    pub cells: ShapeKey,
}

impl ShapeInfo {
    /// Display labels in Japanese and English, including unnamed large shapes.
    pub fn labels(&self) -> (String, String) {
        if let Some((ja, en)) = self.name.and_then(name_labels) {
            (ja.to_owned(), en.to_owned())
        } else {
            (
                format!("{}マスの形", self.size),
                format!("{}-cell shape", self.size),
            )
        }
    }
}

#[derive(Debug)]
pub struct Shape {
    pub id: usize,
    pub info: ShapeInfo,
    pub orientations: Vec<ShapeKey>,
}

const NAMED: &[(&str, &str, &str, &str)] = &[
    ("monomino", "1マス", "Monomino", "#"),
    ("domino", "ドミノ", "Domino", "##"),
    ("I3", "直線3", "Straight tromino", "###"),
    ("L3", "L字3", "L tromino", "##/#."),
    ("I4", "I字4", "I tetromino", "####"),
    ("O4", "正方形4", "O tetromino", "##/##"),
    ("T4", "T字4", "T tetromino", "###/.#."),
    ("S4", "S字4", "S tetromino", ".##/##."),
    ("L4", "L字4", "L tetromino", "#./#./##"),
    ("F5", "F字5", "F pentomino", ".##/##./.#."),
    ("I5", "I字5", "I pentomino", "#####"),
    ("L5", "L字5", "L pentomino", "#./#./#./##"),
    ("N5", "N字5", "N pentomino", "##../.###"),
    ("P5", "P字5", "P pentomino", "##/##/#."),
    ("T5", "T字5", "T pentomino", "###/.#./.#."),
    ("U5", "U字5", "U pentomino", "#.#/###"),
    ("V5", "V字5", "V pentomino", "#../#../###"),
    ("W5", "W字5", "W pentomino", "#../##./.##"),
    ("X5", "X字5", "X pentomino", ".#./###/.#."),
    ("Y5", "Y字5", "Y pentomino", "####/.#.."),
    ("Z5", "Z字5", "Z pentomino", "##./.#./.##"),
];

fn names() -> &'static BTreeMap<ShapeKey, &'static str> {
    static NAMES: OnceLock<BTreeMap<ShapeKey, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        NAMED
            .iter()
            .map(|&(id, _, _, diagram)| {
                let cells = diagram
                    .split('/')
                    .enumerate()
                    .flat_map(|(y, row)| {
                        row.bytes()
                            .enumerate()
                            .filter_map(move |(x, c)| (c == b'#').then_some((x as i32, y as i32)))
                    })
                    .collect::<Vec<_>>();
                (canonical(&cells), id)
            })
            .collect()
    })
}

pub fn name_labels(id: &str) -> Option<(&'static str, &'static str)> {
    NAMED.iter().find(|n| n.0 == id).map(|n| (n.1, n.2))
}

pub fn name_id(key: &ShapeKey) -> Option<&'static str> {
    names().get(key).copied()
}

pub fn shape_info(key: ShapeKey) -> ShapeInfo {
    ShapeInfo {
        size: key.len(),
        name: name_id(&key),
        cells: key,
    }
}

/// Indexed by size, then by the lexicographic canonical coordinate list.
/// Extend each free shape by one neighboring cell and canonicalize.
pub fn catalog() -> &'static [Vec<Shape>] {
    static TABLE: OnceLock<Vec<Vec<Shape>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = vec![Vec::new()];
        let mut keys = BTreeSet::from([vec![(0, 0)]]);
        for size in 1..=8 {
            let mut next = BTreeSet::new();
            if size < 8 {
                for key in &keys {
                    for &(x, y) in key {
                        for (dx, dy) in NEIGHBORS {
                            let c = (x + dx, y + dy);
                            if !key.contains(&c) {
                                let mut extended = key.clone();
                                extended.push(c);
                                next.insert(canonical(&extended));
                            }
                        }
                    }
                }
            }
            table.push(
                keys.into_iter()
                    .enumerate()
                    .map(|(id, key)| Shape {
                        id,
                        orientations: orientations(&key),
                        info: shape_info(key),
                    })
                    .collect(),
            );
            keys = next;
        }
        table
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Placement {
    pub key: ShapeKey,
    pub cells: Vec<usize>,
}

/// Grow connected subsets of a rectangular lattice, containing all required
/// cells. With no required cells, use each minimum cell as a separate root.
/// Returning false from spend cancels the entire enumeration.
pub fn grow(
    width: usize,
    allowed: &[usize],
    required: &[usize],
    size: usize,
    mut spend: impl FnMut(usize) -> bool,
) -> Option<Vec<Placement>> {
    if width == 0 || size == 0 || required.len() > size {
        return Some(Vec::new());
    }
    let allowed: BTreeSet<_> = allowed.iter().copied().collect();
    if allowed.len() < size || required.iter().any(|i| !allowed.contains(i)) {
        return Some(Vec::new());
    }
    // Exact occupied regions and fully known tiles need no subset search.
    if allowed.len() == size || required.len() == size {
        let cells: Vec<_> = if required.len() == size {
            required
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        } else {
            allowed.iter().copied().collect()
        };
        if !spend(size) {
            return None;
        }
        if cells.len() == size && connected(width, &cells) {
            return Some(vec![Placement {
                key: canonical(&coordinates(width, &cells)),
                cells,
            }]);
        }
        return Some(Vec::new());
    }
    // When a tile almost fills its region, enumerate the omitted cells.
    let missing = allowed.len() - size;
    if missing <= 4 && missing < size.saturating_sub(required.len()) {
        let options: Vec<_> = allowed
            .iter()
            .copied()
            .filter(|i| !required.contains(i))
            .collect();
        let mut indices: Vec<_> = (0..missing).collect();
        let mut result = Vec::new();
        loop {
            if !spend(allowed.len()) {
                return None;
            }
            let cells: Vec<_> = allowed
                .iter()
                .copied()
                .filter(|i| !indices.iter().any(|&j| options[j] == *i))
                .collect();
            if connected(width, &cells) {
                result.push(Placement {
                    key: canonical(&coordinates(width, &cells)),
                    cells,
                });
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
        result.sort_unstable();
        return Some(result);
    }
    if allowed.len() <= 128 {
        let cells: Vec<_> = allowed.iter().copied().collect();
        let adjacency: Vec<_> = cells
            .iter()
            .map(|&i| {
                neighbors(width, i)
                    .into_iter()
                    .flatten()
                    .filter_map(|j| cells.binary_search(&j).ok())
                    .fold(0u128, |mask, j| mask | (1u128 << j))
            })
            .collect();
        let fixed = required.iter().fold(0u128, |mask, i| {
            mask | (1u128 << cells.binary_search(i).unwrap())
        });
        let roots: Vec<_> = if fixed != 0 {
            vec![fixed]
        } else {
            (0..cells.len()).map(|i| 1u128 << i).collect()
        };
        let mut result = Vec::new();
        for root in roots {
            let excluded = if fixed == 0 { root - 1 } else { 0 };
            visit_masks(root, &adjacency, size, |mask| {
                let count = mask.count_ones() as usize;
                if !spend(count) {
                    return None;
                }
                if count == size {
                    // Multiple required cells can start disconnected.
                    let mut reached = 1u128 << mask.trailing_zeros();
                    let mut pending = reached;
                    while pending != 0 {
                        let i = pending.trailing_zeros() as usize;
                        pending &= !(1u128 << i);
                        let next = adjacency[i] & mask & !reached;
                        pending |= next;
                        reached |= next;
                    }
                    if reached == mask {
                        let cells: Vec<_> = cells
                            .iter()
                            .enumerate()
                            .filter_map(|(j, &i)| (mask & (1u128 << j) != 0).then_some(i))
                            .collect();
                        result.push(Placement {
                            key: canonical(&coordinates(width, &cells)),
                            cells,
                        });
                    }
                    return Some(0);
                }
                let mut bits = mask;
                let mut expansion = 0;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    expansion |= adjacency[i];
                }
                Some(expansion & !excluded)
            })?;
        }
        result.sort_unstable();
        return Some(result);
    }
    let roots = required
        .iter()
        .min()
        .copied()
        .map_or_else(|| allowed.iter().copied().collect::<Vec<_>>(), |i| vec![i]);
    let mut result = Vec::new();
    for root in roots {
        let mut level = BTreeSet::from([vec![root]]);
        for count in 1..=size {
            let mut next = BTreeSet::new();
            for cells in level {
                if !spend(count) {
                    return None;
                }
                if count == size {
                    if required.iter().all(|i| cells.binary_search(i).is_ok()) {
                        result.push(Placement {
                            key: canonical(&coordinates(width, &cells)),
                            cells,
                        });
                    }
                    continue;
                }
                for &i in &cells {
                    for j in neighbors(width, i).into_iter().flatten() {
                        if (required.is_empty() && j < root) || !allowed.contains(&j) {
                            continue;
                        }
                        if let Err(pos) = cells.binary_search(&j) {
                            let mut extended = cells.clone();
                            extended.insert(pos, j);
                            next.insert(extended);
                        }
                    }
                }
            }
            level = next;
            if level.is_empty() {
                break;
            }
        }
    }
    result.sort_unstable();
    Some(result)
}

/// Place a specified free shape. Each placement includes all required cells
/// and at least one anchor (when anchors is nonempty).
pub fn place(
    width: usize,
    allowed: &[usize],
    required: &[usize],
    anchors: &[usize],
    key: &ShapeKey,
    mut spend: impl FnMut(usize) -> bool,
) -> Option<Vec<Placement>> {
    if width == 0 || key.is_empty() || required.len() > key.len() {
        return Some(Vec::new());
    }
    let allowed: BTreeSet<_> = allowed.iter().copied().collect();
    let roots: Vec<_> = if let Some(&i) = required.first() {
        vec![i]
    } else if anchors.is_empty() {
        allowed.iter().copied().collect()
    } else {
        anchors.to_vec()
    };
    let generated;
    let directions = if key.len() <= 8 {
        let shapes = &catalog()[key.len()];
        if let Ok(i) = shapes.binary_search_by(|s| s.info.cells.cmp(key)) {
            &shapes[i].orientations
        } else {
            generated = orientations(key);
            &generated
        }
    } else {
        generated = orientations(key);
        &generated
    };
    let mut result = BTreeSet::new();
    for direction in directions {
        let mut offsets = BTreeSet::new();
        for &root in &roots {
            for &(x, y) in direction {
                offsets.insert(((root % width) as i32 - x, (root / width) as i32 - y));
            }
        }
        for (x, y) in offsets {
            if !spend(key.len()) {
                return None;
            }
            let mut cells = Vec::with_capacity(key.len());
            for &(dx, dy) in direction {
                let (cx, cy) = (x + dx, y + dy);
                if cx < 0 || cx >= width as i32 || cy < 0 {
                    break;
                }
                let i = cy as usize * width + cx as usize;
                if !allowed.contains(&i) {
                    break;
                }
                cells.push(i);
            }
            if cells.len() != key.len() {
                continue;
            }
            cells.sort_unstable();
            if required.iter().all(|i| cells.binary_search(i).is_ok())
                && (anchors.is_empty() || anchors.iter().any(|i| cells.binary_search(i).is_ok()))
            {
                result.insert(cells);
            }
        }
    }
    Some(
        result
            .into_iter()
            .map(|cells| Placement {
                key: key.clone(),
                cells,
            })
            .collect(),
    )
}

/// Join only placements having the same free shape. The source is anchored
/// by required cells. Opposite-side anchors are derived from all geometrically
/// adjacent source cells for that shape, before any pair is constructed.
pub(crate) fn paired(
    width: usize,
    source: (&[usize], &[usize]),
    opposite: (&[usize], &[usize]),
    size: usize,
    mut spend: impl FnMut(usize) -> bool,
    mut valid: impl FnMut(&[usize]) -> bool,
) -> Option<Vec<Vec<usize>>> {
    let (source, fixed) = source;
    let (opposite, opposite_fixed) = opposite;
    let mut by_shape = BTreeMap::<ShapeKey, Vec<Vec<usize>>>::new();
    for placement in grow(width, source, fixed, size, &mut spend)? {
        by_shape
            .entry(placement.key)
            .or_default()
            .push(placement.cells);
    }
    let opposite_set: BTreeSet<_> = opposite.iter().copied().collect();
    let mut result = BTreeSet::new();
    for (key, sources) in by_shape {
        let contacts: BTreeSet<_> = sources
            .iter()
            .flatten()
            .flat_map(|&i| neighbors(width, i).into_iter().flatten())
            .filter(|i| opposite_set.contains(i))
            .collect();
        if contacts.is_empty() {
            continue;
        }
        let anchors: Vec<_> = contacts.into_iter().collect();
        let partners = place(width, opposite, opposite_fixed, &anchors, &key, &mut spend)?;
        // Map the opposite contact cells to the placements containing them.
        let mut index = BTreeMap::<usize, Vec<usize>>::new();
        for (j, partner) in partners.iter().enumerate() {
            for &i in &partner.cells {
                index.entry(i).or_default().push(j);
            }
        }
        for cells in sources {
            let matches: BTreeSet<_> = cells
                .iter()
                .flat_map(|&i| neighbors(width, i).into_iter().flatten())
                .filter_map(|i| index.get(&i))
                .flatten()
                .copied()
                .collect();
            for j in matches {
                if !spend(size) {
                    return None;
                }
                let mut pair = cells.clone();
                pair.extend(&partners[j].cells);
                pair.sort_unstable();
                if valid(&pair) {
                    result.insert(pair);
                }
            }
        }
    }
    Some(result.into_iter().collect())
}

/// A connected set and its image under a fixed grid isometry can be
/// represented by one membership mask. Constraints are expressed in that
/// shared coordinate system, independently of either solver.
pub(crate) struct MaskConstraints {
    pub adjacency: Vec<u128>,
    pub contacts: Vec<u128>,
    pub requirements: Vec<u128>,
    pub forbidden: Vec<u128>,
    pub clues: Vec<Option<usize>>,
}

#[derive(Clone, Copy)]
pub(crate) struct MaskRange {
    pub must: u128,
    pub may: u128,
    pub minimum: usize,
    pub maximum: usize,
}

impl MaskConstraints {
    pub fn connected(&self, root: u128, allowed: u128) -> u128 {
        let mut reached = root & allowed;
        let mut pending = reached;
        while pending != 0 {
            let index = pending.trailing_zeros() as usize;
            pending &= pending - 1;
            let growth = self.adjacency[index] & allowed & !reached;
            reached |= growth;
            pending |= growth;
        }
        reached
    }

    fn neighbors(&self, mut bits: u128) -> u128 {
        let mut adjacent = 0;
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            adjacent |= self.adjacency[i];
        }
        adjacent
    }

    // Paths can use at most the number of still available cells.
    // Traversing a cell already required costs nothing. This is a
    // necessary distance bound even when the required set is disconnected.
    fn within_optional(&self, root: u128, range: MaskRange, remaining: usize) -> u128 {
        let mut reached = self.connected(root, range.must);
        let mut frontier = reached;
        for _ in 0..remaining {
            let extra = self.neighbors(frontier) & range.may & !reached;
            if extra == 0 {
                break;
            }
            frontier = extra;
            reached |= extra;
            let mut pending = self.neighbors(extra) & range.must & !reached;
            while pending != 0 {
                let growth = self.neighbors(pending) & range.must & !reached;
                frontier |= pending;
                reached |= pending;
                pending = growth & !reached;
            }
        }
        reached
    }

    /// Propagate necessary conditions only. Every completion of the
    /// incoming interval remains in the outgoing interval.
    pub fn restrict(&self, mut range: MaskRange) -> Option<MaskRange> {
        let root = 1u128 << range.must.trailing_zeros();
        loop {
            let previous = (range.must, range.may);
            let mut bits = range.must;
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                range.must |= self.requirements[i];
                range.may &= !self.forbidden[i];
                if let Some(n) = self.clues[i] {
                    range.minimum = range.minimum.max(n);
                    range.maximum = range.maximum.min(n);
                }
            }
            range.minimum = range.minimum.max(range.must.count_ones() as usize);
            range.maximum = range.maximum.min(range.may.count_ones() as usize);
            if range.minimum > range.maximum
                || range.must & !range.may != 0
                || range.must.count_ones() as usize > range.maximum
            {
                return None;
            }
            let mut bits = range.may & !range.must;
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                let bit = 1u128 << i;
                bits &= bits - 1;
                if self.forbidden[i] & (1u128 << i) != 0
                    || self.requirements[i] & !range.may != 0
                    || self.clues[i].is_some_and(|n| n < range.minimum || n > range.maximum)
                {
                    range.may &= !bit;
                }
            }
            range.may = self.connected(root, range.may);
            let remaining = range
                .maximum
                .saturating_sub(range.must.count_ones() as usize);
            if remaining <= 8
                && range.must.count_ones() >= 2
                && (range.may & !range.must).count_ones() as usize > remaining
            {
                range.may &= self.within_optional(root, range, remaining);
            }
            if range.must & !range.may != 0 || (range.may.count_ones() as usize) < range.minimum {
                return None;
            }
            if range.must.count_ones() as usize == range.maximum {
                range.may = range.must;
            }
            if range.may.count_ones() as usize == range.minimum {
                range.must = range.may;
            }
            // At least one openable edge must join the two halves.
            let mut contact_bits = range.may;
            let mut endpoints = 0;
            while contact_bits != 0 {
                let i = contact_bits.trailing_zeros() as usize;
                let bit = 1u128 << i;
                contact_bits &= contact_bits - 1;
                if self.contacts[i] & range.may != 0 {
                    endpoints |= bit | (self.contacts[i] & range.may);
                }
            }
            if endpoints == 0 {
                return None;
            }
            if endpoints.count_ones() <= 2 {
                // With two distinct endpoints a self-contact is an
                // alternative, so only force endpoints common to all contacts.
                let mut common = endpoints;
                let mut bits = endpoints;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    let bit = 1u128 << i;
                    bits &= bits - 1;
                    let mut others = self.contacts[i] & range.may;
                    while others != 0 {
                        let other = 1u128 << others.trailing_zeros();
                        others &= others - 1;
                        common &= bit | other;
                    }
                }
                range.must |= common;
            }
            if previous == (range.must, range.may) {
                return Some(range);
            }
        }
    }

    pub fn frontier(&self, range: MaskRange) -> u128 {
        let mut bits = range.must;
        let mut frontier = 0;
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            frontier |= self.adjacency[i];
        }
        frontier & range.may & !range.must
    }

    /// Split by membership of one cell at a time. A branch may be kept
    /// as an interval by the caller at any depth.
    pub fn split(&self, range: MaskRange) -> Option<(MaskRange, MaskRange)> {
        let frontier = self.frontier(range);
        let options = if frontier == 0 {
            range.may & !range.must
        } else {
            frontier
        };
        if options == 0 {
            return None;
        }
        let bit = 1u128 << options.trailing_zeros();
        Some((
            MaskRange {
                must: range.must | bit,
                ..range
            },
            MaskRange {
                may: range.may & !bit,
                ..range
            },
        ))
    }
}

/// Enumerate connected expansions of a required mask without storing every
/// intermediate subset. Earlier siblings are excluded from later branches.
/// The visitor evaluates a subset and returns admissible neighboring bits.
pub(crate) fn visit_masks(
    initial: u128,
    adjacency: &[u128],
    minimum: usize,
    mut visit: impl FnMut(u128) -> Option<u128>,
) -> Option<()> {
    fn walk(
        mask: u128,
        mut excluded: u128,
        adjacency: &[u128],
        minimum: usize,
        visit: &mut impl FnMut(u128) -> Option<u128>,
    ) -> Option<()> {
        let mut frontier = visit(mask)? & !excluded & !mask;
        if frontier == 0 {
            return Some(());
        }
        if (mask.count_ones() as usize) < minimum {
            // Excluding a bridge can leave too few cells in the overlap.
            let mut reached = mask;
            let mut pending = frontier;
            while pending != 0 && (reached.count_ones() as usize) < minimum {
                let i = pending.trailing_zeros() as usize;
                let bit = 1u128 << i;
                pending &= !bit;
                reached |= bit;
                pending |= adjacency[i] & !reached & !excluded;
            }
            if (reached.count_ones() as usize) < minimum {
                return Some(());
            }
        }
        while frontier != 0 {
            // Earlier siblings have excluded cells from this branch.
            // If too few remain in the entire overlap, no later sibling
            // can reach the required size either.
            if adjacency.len() - (excluded.count_ones() as usize) < minimum {
                break;
            }
            let bit = 1u128 << frontier.trailing_zeros();
            frontier &= !bit;
            walk(mask | bit, excluded, adjacency, minimum, visit)?;
            excluded |= bit;
        }
        Some(())
    }
    walk(initial, 0, adjacency, minimum, &mut visit)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_names() {
        assert_eq!(
            catalog().iter().map(Vec::len).collect::<Vec<_>>(),
            [0, 1, 1, 2, 5, 12, 35, 108, 369]
        );
        assert_eq!(names().len(), 21);
        for (id, count) in [("I4", 2), ("O4", 1), ("L4", 8)] {
            let shape = catalog()[4]
                .iter()
                .find(|s| s.info.name == Some(id))
                .unwrap();
            assert_eq!(shape.orientations.len(), count);
        }
        for shape in catalog().iter().flatten() {
            for direction in &shape.orientations {
                assert_eq!(canonical(direction), shape.info.cells);
            }
        }
    }
    #[test]
    fn placements_agree() {
        let allowed = [0, 1, 2, 3, 4, 5];
        for size in 1..=5 {
            for required in [vec![], vec![0], vec![0, 4]] {
                let grown = grow(3, &allowed, &required, size, |_| true).unwrap();
                let mut placed: Vec<_> = catalog()[size]
                    .iter()
                    .flat_map(|s| {
                        place(3, &allowed, &required, &[], &s.info.cells, |_| true).unwrap()
                    })
                    .collect();
                placed.sort_unstable();
                assert_eq!(grown, placed);
            }
        }
        assert_eq!(grow(3, &allowed, &[], 2, |_| true).unwrap().len(), 7);
        assert_eq!(
            grow(3, &allowed, &[], 3, |_| true)
                .unwrap()
                .iter()
                .filter(|s| shape_info(s.key.clone()).name == Some("L3"))
                .count(),
            8
        );
        assert!(grow(3, &allowed, &[], 3, |_| false).is_none());
        assert!(
            place(3, &allowed, &[], &[], &catalog()[2][0].info.cells, |_| {
                false
            })
            .is_none()
        );
    }
    #[test]
    fn mask_expansions_are_unique() {
        let adjacency = [0b0110, 0b1001, 0b1001, 0b0110];
        let mut masks = Vec::new();
        visit_masks(1, &adjacency, 1, |mask| {
            masks.push(mask);
            Some(
                adjacency
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .fold(0, |a, (_, b)| a | b),
            )
        })
        .unwrap();
        masks.sort_unstable();
        assert_eq!(masks, [1, 3, 5, 7, 11, 13, 15]);
    }
    #[test]
    fn translation_reflection_and_large_shape() {
        let shape = vec![(0, 0), (1, 0), (1, 1), (1, 2)];
        let shifted: Vec<_> = shape.iter().map(|&(x, y)| (-y - 7, x + 15)).collect();
        assert_eq!(canonical(&shape), canonical(&shifted));
        let region: Vec<_> = (0..10).collect();
        let key = canonical(&coordinates(10, &(0..9).collect::<Vec<_>>()));
        let info = shape_info(key.clone());
        assert_eq!(info.name, None);
        assert_eq!(
            info.labels(),
            ("9マスの形".to_owned(), "9-cell shape".to_owned())
        );
        let grown = grow(10, &region, &[], 9, |_| true).unwrap();
        let copied = place(10, &region, &[], &[], &key, |_| true).unwrap();
        assert_eq!(grown, copied);
        assert_eq!(copied.len(), 2);
    }
}
