//! Fit both halves simultaneously, using the overlap of the reachable
//! regions under each rotation, reflection and displacement.
use super::*;
use std::collections::BTreeSet;

pub(super) fn visit_overlaps(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    budget: &mut Budget,
    mut visit: impl FnMut(
        &[Option<usize>],
        &[bool],
        &[usize],
        Vec<usize>,
        usize,
        &mut Budget,
    ) -> Option<()>,
) -> Option<()> {
    let p = b.p;
    let root = fixed[0];
    let color = p.gray()[root];
    let opposite = b.fixed_color(k, !color);
    let minimum = fixed.len().max(opposite.len());
    let (rx, ry) = ((root % p.w()) as i32, (root / p.w()) as i32);
    let contacts: BTreeSet<_> = region
        .iter()
        .flat_map(|&i| {
            p.adjacent[i].iter().filter_map(move |&(j, e)| {
                (p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                    .then_some(j)
            })
        })
        .collect();
    // The partner root must be reachable from some possible contact.
    let partner_region = b.reach(k, !color, &contacts.iter().copied().collect::<Vec<_>>());
    let (tile_ids, tiles) =
        p.groups(|a, c, e| p.gray()[a] == p.gray()[c] && b.walls[e] != Some(true));
    let slack: Vec<_> = tiles
        .iter()
        .map(|tile| {
            let values: BTreeSet<_> = tile.iter().filter_map(|&i| b.numbers[b.ids[i]]).collect();
            tile.len().saturating_sub(values.iter().sum::<usize>())
        })
        .collect();
    for anchor in partner_region {
        let (ax, ay) = ((anchor % p.w()) as i32, (anchor / p.w()) as i32);
        let mut seen = BTreeSet::new();
        for direction in 0..8 {
            if !budget.spend(region.len()) {
                return None;
            }
            let mut mapping = vec![None; p.len()];
            for &i in region {
                let (x, y) = ((i % p.w()) as i32 - rx, (i / p.w()) as i32 - ry);
                if x.unsigned_abs() as usize + y.unsigned_abs() as usize >= cap {
                    continue;
                }
                let (dx, dy) = crate::polyomino::transform((x, y), direction);
                let (x, y) = (ax + dx, ay + dy);
                if x < 0 || y < 0 || x >= p.w() as i32 || y >= p.h() as i32 {
                    continue;
                }
                let j = y as usize * p.w() + x as usize;
                if p.gray()[j] == color || !b.compatible(k, j) {
                    continue;
                }
                let a = b.numbers[b.ids[i]];
                let c = b.numbers[b.ids[j]];
                if a.zip(c).is_some_and(|(a, c)| a != c) || a.or(c).is_some_and(|n| n > cap) {
                    continue;
                }
                mapping[i] = Some(j);
            }
            if mapping[root].is_none() {
                continue;
            }
            let mut reach = vec![root];
            let mut present = vec![false; p.len()];
            present[root] = true;
            let mut head = 0;
            while head < reach.len() {
                let i = reach[head];
                head += 1;
                for &(j, e) in &p.adjacent[i] {
                    if let Some(other) = mapping[j] {
                        if !present[j]
                            && b.walls[e] != Some(true)
                            && p.adjacent[mapping[i].unwrap()]
                                .iter()
                                .any(|&(x, f)| x == other && b.walls[f] != Some(true))
                        {
                            present[j] = true;
                            reach.push(j);
                        }
                    }
                }
            }
            let cap = cap.min(reach.len());
            if cap < minimum
                || b.numbers[k].is_some_and(|n| n > cap)
                || fixed.iter().any(|&i| !present[i])
            {
                continue;
            }
            let mut required = fixed.to_vec();
            let mut possible = true;
            for &j in &opposite {
                if let Some(&i) = reach.iter().find(|&&i| mapping[i] == Some(j)) {
                    required.push(i);
                } else {
                    possible = false;
                    break;
                }
            }
            if !possible {
                continue;
            }
            if let Some(n) = b.numbers[k] {
                for tile in [tile_ids[root], tile_ids[anchor]] {
                    if slack[tile] >= n {
                        continue;
                    }
                    for &cell in &tiles[tile] {
                        if b.numbers[b.ids[cell]] != Some(n) {
                            continue;
                        }
                        if p.gray()[cell] == color {
                            if !present[cell] {
                                possible = false;
                                break;
                            }
                            required.push(cell);
                        } else if let Some(&i) = reach.iter().find(|&&i| mapping[i] == Some(cell)) {
                            required.push(i);
                        } else {
                            possible = false;
                            break;
                        }
                    }
                    if !possible {
                        break;
                    }
                }
                // A numbered half without a local clue would use more
                // than the unreserved capacity.
                if (slack[tile_ids[root]] < n
                    && !tiles[tile_ids[root]]
                        .iter()
                        .any(|&i| b.numbers[b.ids[i]] == Some(n)))
                    || (slack[tile_ids[anchor]] < n
                        && !tiles[tile_ids[anchor]]
                            .iter()
                            .any(|&i| b.numbers[b.ids[i]] == Some(n)))
                {
                    possible = false;
                }
            }
            if !possible {
                continue;
            }
            let allocation = b.allocation();
            if let Some(n) = b.numbers[k].filter(|&n| n > allocation.slack(root)) {
                let Some(cells) = allocation.forced(root, n) else {
                    continue;
                };
                for &cell in cells {
                    if p.gray()[cell] == color {
                        if !present[cell] {
                            possible = false;
                            break;
                        }
                        required.push(cell);
                    } else if let Some(&i) = reach.iter().find(|&&i| mapping[i] == Some(cell)) {
                        required.push(i);
                    } else {
                        possible = false;
                        break;
                    }
                }
                if !possible {
                    continue;
                }
            }
            let cap = if b.numbers[k].is_none() {
                let numbered = reach
                    .iter()
                    .filter_map(|&i| b.numbers[b.ids[i]].or(b.numbers[b.ids[mapping[i].unwrap()]]))
                    .max()
                    .unwrap_or(0);
                cap.min(numbered.max(allocation.slack(root)))
            } else {
                cap
            };
            required.sort_unstable();
            required.dedup();
            if required.len() > cap {
                continue;
            }
            let partners: BTreeSet<_> = reach.iter().map(|&i| mapping[i].unwrap()).collect();
            if !reach.iter().any(|&i| {
                p.adjacent[i]
                    .iter()
                    .any(|&(j, e)| partners.contains(&j) && b.walls[e] != Some(true))
            }) {
                continue;
            }
            reach.sort_unstable();
            if !seen.insert(reach.iter().map(|&i| (i, mapping[i])).collect::<Vec<_>>()) {
                continue;
            }
            visit(&mapping, &present, &reach, required, cap, budget)?;
        }
    }
    Some(())
}

pub(super) fn complete_pair(
    b: &Board<'_>,
    mapping: &[Option<usize>],
    tile: &[usize],
) -> Option<Vec<usize>> {
    let p = b.p;
    let color = p.gray()[tile[0]];
    let mut cells = tile.to_vec();
    cells.extend(tile.iter().map(|&i| mapping[i].unwrap()));
    cells.sort_unstable();
    if tile.iter().any(|&i| {
        p.adjacent[i].iter().any(|&(j, e)| {
            p.gray()[j] != color && b.walls[e] != Some(true) && cells.binary_search(&j).is_ok()
        })
    }) && shape_copy::valid(b, &cells, tile.len())
    {
        Some(cells)
    } else {
        None
    }
}

pub(super) struct Fit<'a> {
    pub(super) mapping: &'a [Option<usize>],
    pub(super) reach: &'a [usize],
    pub(super) required: &'a [usize],
    pub(super) cap: usize,
}

// The overlap is normally small enough to represent each connected set
// by a bit mask. This also avoids constructing copies of partial shapes.
pub(super) fn mask_constraints(
    b: &Board<'_>,
    fit: &Fit<'_>,
) -> (
    crate::polyomino::MaskConstraints,
    crate::polyomino::MaskRange,
) {
    use crate::polyomino::{MaskConstraints, MaskRange};
    let mut index = vec![None; b.p.len()];
    let mut must = 0;
    for (i, &a) in fit.reach.iter().enumerate() {
        index[a] = Some(i);
        index[fit.mapping[a].unwrap()] = Some(i);
        if fit.required.binary_search(&a).is_ok() {
            must |= 1u128 << i;
        }
    }
    let len = fit.reach.len();
    let mut graph = MaskConstraints {
        adjacency: vec![0; len],
        contacts: vec![0; len],
        requirements: vec![0; len],
        forbidden: vec![0; len],
        clues: vec![None; len],
    };
    for (i, &a) in fit.reach.iter().enumerate() {
        let partner = fit.mapping[a].unwrap();
        let bit = 1u128 << i;
        graph.clues[i] = b.numbers[b.ids[a]].or(b.numbers[b.ids[partner]]);
        if let Some(n) = graph.clues[i].filter(|&n| n > b.allocation().slack(a)) {
            if let Some(required) = b.allocation().forced(a, n) {
                for &j in required {
                    if let Some(j) = index[j] {
                        graph.requirements[i] |= 1u128 << j;
                    } else {
                        graph.forbidden[i] |= bit;
                    }
                }
            }
        }

        for cell in [a, partner] {
            for &j in &b.blocks[b.ids[cell]] {
                if let Some(j) = index[j] {
                    graph.requirements[i] |= 1u128 << j;
                } else {
                    graph.forbidden[i] |= bit;
                }
            }
            for &(j, e) in &b.p.adjacent[cell] {
                let Some(j_index) = index[j] else { continue };
                if b.walls[e] == Some(true) {
                    graph.forbidden[i] |= 1u128 << j_index;
                } else if b.p.gray()[cell] != b.p.gray()[j] {
                    graph.contacts[i] |= 1u128 << j_index;
                } else if cell == a
                    && b.p.adjacent[partner]
                        .iter()
                        .any(|&(x, f)| Some(x) == fit.mapping[j] && b.walls[f] != Some(true))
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
    (
        graph,
        MaskRange {
            must,
            may,
            minimum: fit.required.len(),
            maximum: fit.cap,
        },
    )
}

fn enumerate_masks(
    b: &Board<'_>,
    k: usize,
    fit: Fit<'_>,
    budget: &mut Budget,
    result: &mut BTreeSet<Vec<usize>>,
) -> Option<()> {
    let (graph, mut range) = mask_constraints(b, &fit);
    if let Some(n) = b.numbers[k] {
        range.minimum = n;
        range.maximum = n;
    }
    let mut stack = vec![range];
    while let Some(range) = stack.pop() {
        if !budget.spend(1 + fit.reach.len() / 4) {
            return None;
        }
        let Some(range) = graph.restrict(range) else {
            continue;
        };
        if let Some((inside, outside)) = graph.split(range) {
            stack.push(outside);
            stack.push(inside);
        } else {
            let tile: Vec<_> = fit
                .reach
                .iter()
                .enumerate()
                .filter_map(|(i, &a)| (range.must & (1u128 << i) != 0).then_some(a))
                .collect();
            if !budget.spend(tile.len()) {
                return None;
            }
            if let Some(cells) = complete_pair(b, fit.mapping, &tile) {
                result.insert(cells);
            }
        }
    }
    Some(())
}

pub(super) fn grow_masks(
    b: &Board<'_>,
    k: usize,
    fit: Fit<'_>,
    budget: &mut Budget,
    result: &mut BTreeSet<Vec<usize>>,
) -> Option<()> {
    let p = b.p;
    let mut adjacent = vec![0u128; fit.reach.len()];
    let mut contacts = vec![0u128; fit.reach.len()];
    let mut index = vec![None; p.len()];
    let mut opposite = vec![None; p.len()];
    let mut numbers = Vec::new();
    let mut initial = 0u128;
    for (i, &a) in fit.reach.iter().enumerate() {
        index[a] = Some(i);
        opposite[fit.mapping[a].unwrap()] = Some(i);
        numbers.push(b.numbers[b.ids[a]].or(b.numbers[b.ids[fit.mapping[a].unwrap()]]));
        if fit.required.binary_search(&a).is_ok() {
            initial |= 1u128 << i;
        }
    }
    for (i, &a) in fit.reach.iter().enumerate() {
        for &(c, e) in &p.adjacent[a] {
            if b.walls[e] == Some(true) {
                continue;
            }
            if let Some(j) = index[c] {
                if p.adjacent[fit.mapping[a].unwrap()]
                    .iter()
                    .any(|&(x, f)| Some(x) == fit.mapping[c] && b.walls[f] != Some(true))
                {
                    adjacent[i] |= 1u128 << j;
                }
            } else if let Some(j) = opposite[c] {
                contacts[i] |= 1u128 << j;
            }
        }
    }
    crate::polyomino::visit_masks(
        initial,
        &adjacent,
        b.numbers[k].unwrap_or(fit.required.len()),
        |mask| {
            let size = mask.count_ones() as usize;
            if !budget.spend(1 + size / 4) {
                return None;
            }
            let mut bits = mask;
            let mut number = b.numbers[k];
            let mut valid = true;
            let mut connected_to_partner = false;
            let mut expansion = 0u128;
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if let Some(n) = numbers[i] {
                    if n < size || n > fit.cap || number.is_some_and(|m| m != n) {
                        valid = false;
                        break;
                    }
                    number = Some(n);
                }
                connected_to_partner |= contacts[i] & mask != 0;
                expansion |= adjacent[i];
            }
            if !valid {
                return Some(0);
            }
            if connected_to_partner && number.is_none_or(|n| n == size) {
                if !budget.spend(size) {
                    return None;
                }
                let tile: Vec<_> = fit
                    .reach
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &a)| (mask & (1u128 << i) != 0).then_some(a))
                    .collect();
                if let Some(cells) = complete_pair(b, fit.mapping, &tile) {
                    result.insert(cells);
                }
            }
            if size < fit.cap && number.is_none_or(|n| n > size) {
                expansion &= !mask;
                let mut valid = expansion;
                while expansion != 0 {
                    let i = expansion.trailing_zeros() as usize;
                    expansion &= expansion - 1;
                    if numbers[i]
                        .is_some_and(|n| n <= size || n > fit.cap || number.is_some_and(|m| m != n))
                    {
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

fn reserved_masks(
    b: &Board<'_>,
    k: usize,
    fit: Fit<'_>,
    budget: &mut Budget,
    result: &mut BTreeSet<Vec<usize>>,
) -> Option<()> {
    let root = fit.required[0];
    let allocation = b.allocation();
    let slack = allocation.slack(root);
    if slack >= fit.required.len() {
        grow_masks(
            b,
            k,
            Fit {
                cap: slack.min(fit.cap),
                ..fit
            },
            budget,
            result,
        )?;
    }
    for (&size, cells) in &allocation.numbered[allocation.regions[root]] {
        if size <= slack || size > fit.cap || size < fit.required.len() {
            continue;
        }
        if !budget.spend(fit.reach.len()) {
            return None;
        }
        let mut required = fit.required.to_vec();
        let mut possible = true;
        for &cell in cells {
            if let Some(&i) = fit
                .reach
                .iter()
                .find(|&&i| i == cell || fit.mapping[i] == Some(cell))
            {
                required.push(i);
            } else {
                possible = false;
                break;
            }
        }
        if !possible {
            continue;
        }
        required.sort_unstable();
        required.dedup();
        if required.len() <= size {
            enumerate_masks(
                b,
                k,
                Fit {
                    required: &required,
                    cap: size,
                    ..fit
                },
                budget,
                result,
            )?;
        }
    }
    Some(())
}

pub(super) fn placements(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    budget: &mut Budget,
) -> Option<Vec<Vec<usize>>> {
    let p = b.p;
    let color = p.gray()[fixed[0]];
    let minimum = fixed.len().max(b.counts[k][!color as usize]);
    let mut result = BTreeSet::new();
    visit_overlaps(
        b,
        k,
        region,
        fixed,
        cap,
        budget,
        |mapping, present, reach, required, cap, budget| {
            if let Some(n) = b.numbers[k] {
                // When the overlap is almost the required size, listing
                // the few omitted cells avoids enumerating all smaller shapes.
                let missing = reach.len() - n;
                if missing <= 4 && missing < n.saturating_sub(required.len()) {
                    let options: Vec<_> = reach
                        .iter()
                        .copied()
                        .filter(|i| required.binary_search(i).is_err())
                        .collect();
                    let mut indices: Vec<_> = (0..missing).collect();
                    loop {
                        if !budget.spend(reach.len()) {
                            return None;
                        }
                        let tile: Vec<_> = reach
                            .iter()
                            .copied()
                            .filter(|i| !indices.iter().any(|&j| options[j] == *i))
                            .collect();
                        if let Some(cells) = complete_pair(b, mapping, &tile) {
                            result.insert(cells);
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
                    return Some(());
                }
            }
            if reach.len() <= 128 {
                let slack = b.allocation().slack(fixed[0]);
                let enumerate = if b.numbers[k].is_some_and(|n| n >= 7) {
                    enumerate_masks
                } else if b.numbers[k].is_none() && slack <= 8 && slack < cap {
                    reserved_masks
                } else {
                    grow_masks
                };
                return enumerate(
                    b,
                    k,
                    Fit {
                        mapping,
                        reach,
                        required: &required,
                        cap,
                    },
                    budget,
                    &mut result,
                );
            }
            let start = required.len();
            let mut frontier = BTreeSet::from([required]);
            for size in start..=cap {
                let mut next = BTreeSet::new();
                for tile in frontier {
                    if !budget.spend(size) {
                        return None;
                    }
                    let number = b.numbers[k].or_else(|| {
                        tile.iter().find_map(|&i| {
                            b.numbers[b.ids[i]].or(b.numbers[b.ids[mapping[i].unwrap()]])
                        })
                    });
                    if tile.iter().any(|&i| {
                        [i, mapping[i].unwrap()].iter().any(|&j| {
                            b.numbers[b.ids[j]].is_some_and(|n| n < size || Some(n) != number)
                        })
                    }) {
                        continue;
                    }
                    if number.is_none_or(|n| n == size) && size >= minimum {
                        if let Some(cells) = complete_pair(b, mapping, &tile) {
                            result.insert(cells);
                        }
                    }
                    if size < cap && number.is_none_or(|n| n > size) {
                        for &i in &tile {
                            for &(j, e) in &p.adjacent[i] {
                                if !present[j]
                                    || tile.contains(&j)
                                    || b.walls[e] == Some(true)
                                    || !p.adjacent[mapping[i].unwrap()].iter().any(|&(x, f)| {
                                        Some(x) == mapping[j] && b.walls[f] != Some(true)
                                    })
                                {
                                    continue;
                                }
                                let mut expanded = tile.clone();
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
            Some(())
        },
    )?;
    Some(result.into_iter().collect())
}

#[cfg(test)]
#[test]
fn two_shapes_grow_in_the_same_direction() {
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, true, true, false, false, true, true],
        &[(0, 4)],
    );
    let b = Board::new(&p, &[None; 10]).unwrap();
    assert_eq!(
        placements(
            &b,
            0,
            &[0, 1, 4, 5],
            &[0],
            4,
            &mut super::fixtures::budget()
        )
        .unwrap(),
        vec![(0..8).collect::<Vec<_>>()]
    );
}
