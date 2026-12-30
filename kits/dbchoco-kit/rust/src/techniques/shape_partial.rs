//! Bounds and witnesses for shape placements that cannot be listed in full.
use super::shape_overlap::{complete_pair, mask_constraints, visit_overlaps, Fit};
use super::*;

// A partial fit represents every possible completion between its required
// and allowed sets. Intersect only statements true of the whole interval.
fn envelope_marks(b: &Board<'_>, fit: &Fit<'_>, must: u128, may: u128, common: &mut Option<Marks>) {
    let mut lower = vec![false; b.p.len()];
    let mut upper = vec![false; b.p.len()];
    for (i, &a) in fit.reach.iter().enumerate() {
        let partner = fit.mapping[a].unwrap();
        if must & (1u128 << i) != 0 {
            lower[a] = true;
            lower[partner] = true;
        }
        if may & (1u128 << i) != 0 {
            upper[a] = true;
            upper[partner] = true;
        }
    }
    let valid = |e: usize, value: bool| {
        let (a, c) = b.p.edges()[e];
        if value {
            (lower[a] && !upper[c]) || (lower[c] && !upper[a])
        } else {
            lower[a] && lower[c]
        }
    };
    if let Some(marks) = common {
        marks.retain(|&(e, v)| valid(e, v));
    } else {
        *common = Some(
            b.p.edges()
                .iter()
                .enumerate()
                .filter_map(|(e, _)| {
                    if b.walls[e].is_some() {
                        None
                    } else if valid(e, false) {
                        Some((e, false))
                    } else if valid(e, true) {
                        Some((e, true))
                    } else {
                        None
                    }
                })
                .collect(),
        );
    }
}

pub(super) fn bounds(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    depth: u32,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    let mut common = None;
    let mut fits = 0u32;
    let mut deepest = 0;
    let mut undecided = false;
    let complete = visit_overlaps(
        b,
        k,
        region,
        fixed,
        cap,
        budget,
        |mapping, _, reach, required, cap, budget| {
            if reach.len() > 128 {
                // The mask implementation cannot represent this fit.
                // It might change every mark, so no deduction is possible.
                undecided = true;
                return None;
            }
            let fit = Fit {
                mapping,
                reach,
                required: &required,
                cap,
            };
            let (graph, mut range) = mask_constraints(b, &fit);
            if let Some(n) = b.numbers[k] {
                range.minimum = n;
                range.maximum = n;
            }
            if !budget.spend(reach.len()) {
                return None;
            }
            let Some(mut range) = graph.restrict(range) else {
                return Some(());
            };
            // A cell separating mandatory cells, or leaving insufficient
            // capacity when removed, is compulsory in this orientation.
            let mut options = range.may & !range.must;
            let root = 1u128 << range.must.trailing_zeros();
            if range.minimum > range.must.count_ones() as usize || range.must.count_ones() > 1 {
                while options != 0 {
                    if !budget.spend(1 + reach.len() / 4) {
                        return None;
                    }
                    let bit = 1u128 << options.trailing_zeros();
                    options &= options - 1;
                    let reached = graph.connected(root, range.may & !bit);
                    if reached & range.must != range.must
                        || (reached.count_ones() as usize) < range.minimum
                    {
                        range.must |= bit;
                    }
                }
            }
            let mut stack = vec![(range, 0)];
            while let Some((range, level)) = stack.pop() {
                deepest = deepest.max(level);
                if !budget.spend(1 + reach.len() / 4) {
                    return None;
                }
                let Some(range) = graph.restrict(range) else {
                    continue;
                };
                if level < depth {
                    if let Some((inside, outside)) = graph.split(range) {
                        stack.push((outside, level + 1));
                        stack.push((inside, level + 1));
                        continue;
                    }
                }
                fits = fits.saturating_add(1);
                if !budget.spend(reach.len() + common.as_ref().map_or(b.p.edge_count(), Vec::len)) {
                    return None;
                }
                envelope_marks(b, &fit, range.must, range.may, &mut common);
                if common.as_ref().is_some_and(Vec::is_empty) {
                    // Later fits can only remove marks. No need to search them.
                    undecided = true;
                    return None;
                }
            }
            Some(())
        },
    );
    if undecided || complete.is_none() {
        return Ok(None);
    }
    let Some(marks) = common else {
        return Err(Conflict::Shape);
    };
    if marks.is_empty() {
        return Ok(None);
    }
    let mut d = Deduction::new(
        if deepest == 0 {
            "shape_bound"
        } else {
            "shape_root"
        },
        marks,
        b.blocks[k].clone(),
    );
    d.partial = true;
    d.depth = (deepest > 0).then_some(deepest);
    d.shape_size = b.numbers[k];
    d.shape_numbered = Some(b.numbers[k].is_some());
    if deepest > 0 {
        d.candidates = Some(fits);
    }
    Ok(Some(d))
}

type Envelope = (Vec<bool>, Vec<bool>);

/// The union and intersection of feasible orientation intervals. Unknown
/// membership inside each interval is intentionally retained.
pub(super) fn envelope(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    budget: &mut Budget,
) -> Result<Option<Envelope>, Conflict> {
    envelope_relation(b, k, region, fixed, cap, None, budget)
}

pub(super) fn envelope_relation(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    relation: Option<&[Vec<bool>]>,
    budget: &mut Budget,
) -> Result<Option<Envelope>, Conflict> {
    let mut possible = vec![false; b.p.len()];
    let mut required = vec![true; b.p.len()];
    let mut any = false;
    let complete = visit_overlaps(
        b,
        k,
        region,
        fixed,
        cap,
        budget,
        |mapping, _, reach, mandatory, cap, budget| {
            let fit = Fit {
                mapping,
                reach,
                required: &mandatory,
                cap,
            };
            if reach.len() > 128 {
                return None;
            }
            if !budget.spend(reach.len() + b.p.len()) {
                return None;
            }
            let (mut graph, mut range) = mask_constraints(b, &fit);
            if let Some(relation) = relation {
                for (i, &a) in reach.iter().enumerate() {
                    if !relation[a][mapping[a].unwrap()] {
                        graph.forbidden[i] |= 1u128 << i;
                    }
                }
            }
            if let Some(n) = b.numbers[k] {
                range.minimum = n;
                range.maximum = n;
            }
            let Some(range) = graph.restrict(range) else {
                return Some(());
            };
            let mut local = vec![false; b.p.len()];
            for (i, &a) in reach.iter().enumerate() {
                let bit = 1u128 << i;
                let c = mapping[a].unwrap();
                if range.may & bit != 0 {
                    possible[a] = true;
                    possible[c] = true;
                }
                if range.must & bit != 0 {
                    local[a] = true;
                    local[c] = true;
                }
            }
            for (a, c) in required.iter_mut().zip(local) {
                *a &= c;
            }
            any = true;
            Some(())
        },
    );
    if complete.is_none() {
        return Ok(None);
    }
    if !any {
        return Err(Conflict::Shape);
    }
    Ok(Some((possible, required)))
}

#[derive(Clone, Copy)]
struct Projected {
    overlap: u128,
    same: bool,
}

// Convert a few complete neighboring lists to constraints on a partial
// overlap. Each list is a disjunction: the block is either identical to
// the current block or occupies disjoint cells.
fn project_lists(
    b: &Board<'_>,
    k: usize,
    fit: &Fit<'_>,
    lists: &[(usize, shape_list::List)],
    budget: &mut Budget,
) -> Option<Vec<Vec<Projected>>> {
    let mut index = vec![0u128; b.p.len()];
    for (i, &a) in fit.reach.iter().enumerate() {
        index[a] = 1u128 << i;
        index[fit.mapping[a].unwrap()] = 1u128 << i;
    }
    let mut projected = Vec::new();
    for (other, list) in lists {
        if *other == k || list.len() > 16 {
            continue;
        }
        let mut options = Vec::new();
        for candidate in list {
            if !budget.spend(1 + candidate.cells.len() / 4) {
                return None;
            }
            let mask = candidate
                .cells
                .iter()
                .fold(0, |mask, &cell| mask | index[cell]);
            // Every selected pair must be present in an identical block.
            let same = mask.count_ones() as usize * 2 == candidate.cells.len()
                && candidate.cells.iter().all(|&cell| index[cell] != 0);
            options.push(Projected {
                overlap: mask,
                same,
            });
        }
        if !options.is_empty() {
            projected.push(options);
        }
    }
    Some(projected)
}

fn apply_support(
    graph: &crate::polyomino::MaskConstraints,
    mut range: crate::polyomino::MaskRange,
    support: &[Vec<Projected>],
    budget: &mut Budget,
) -> Option<Option<crate::polyomino::MaskRange>> {
    loop {
        let Some(before) = graph.restrict(range) else {
            return Some(None);
        };
        range = before;
        for list in support {
            if !budget.spend(list.len()) {
                return None;
            }
            let mut any = false;
            let mut may = 0;
            let mut must = range.may;
            for candidate in list {
                if candidate.overlap & range.must == 0 {
                    // Separate blocks cannot share any of the occupied cells.
                    may |= range.may & !candidate.overlap;
                    must &= range.must;
                    any = true;
                }
                if candidate.same
                    && range.must & !candidate.overlap == 0
                    && candidate.overlap & !range.may == 0
                {
                    may |= candidate.overlap;
                    must &= candidate.overlap;
                    any = true;
                }
            }
            if !any {
                return Some(None);
            }
            range.may &= may;
            range.must |= must;
        }
        if (range.must, range.may) == (before.must, before.may) {
            return Some(Some(range));
        }
    }
}

// Removing the pairs already required by a fit can separate the
// remaining board. Each separated component must end with equal
// colors. The undecided pairs can change its balance by at most one
// each; pairs entirely inside or outside it change nothing.
fn remaining_range(
    b: &Board<'_>,
    index: &[u128],
    mut range: crate::polyomino::MaskRange,
) -> Option<crate::polyomino::MaskRange> {
    let incoming = range;
    let mut seen = vec![false; b.p.len()];
    let mut queue = Vec::new();
    for root in 0..b.p.len() {
        if seen[root] || index[root] & incoming.must != 0 {
            continue;
        }
        seen[root] = true;
        queue.clear();
        queue.push(root);
        let mut head = 0;
        let mut balance = 0i32;
        let mut possible = [0u128; 2];
        while head < queue.len() {
            let a = queue[head];
            head += 1;
            let gray = b.p.gray()[a];
            balance += if gray { 1 } else { -1 };
            possible[gray as usize] |= index[a] & incoming.may;
            for &(j, e) in &b.p.adjacent[a] {
                if !seen[j] && b.walls[e] != Some(true) && index[j] & incoming.must == 0 {
                    seen[j] = true;
                    queue.push(j);
                }
            }
        }
        let white = possible[0] & !possible[1];
        let gray = possible[1] & !possible[0];
        let min = -(white.count_ones() as i32);
        let max = gray.count_ones() as i32;
        if balance < min || balance > max {
            return None;
        }
        // Apply after visiting all components: the component partition
        // above is defined by the incoming mandatory set.
        if balance == min {
            range.must |= white;
            range.may &= !gray;
        }
        if balance == max {
            range.must |= gray;
            range.may &= !white;
        }
    }
    if range.must & !range.may != 0 {
        return None;
    }
    Some(range)
}

pub(super) enum Witnesses {
    Unknown,
    NoCommon,
    Deduction(Deduction),
}

struct WitnessFit<'a, 'b> {
    board: &'a Board<'b>,
    fit: Fit<'a>,
    graph: crate::polyomino::MaskConstraints,
    index: Vec<u128>,
    support: Vec<Vec<Projected>>,
    remaining: bool,
}
impl WitnessFit<'_, '_> {
    fn find(
        &self,
        range: crate::polyomino::MaskRange,
        budget: &mut Budget,
    ) -> Option<Option<Vec<usize>>> {
        let mut stack = vec![range];
        let b = self.board;
        while let Some(range) = stack.pop() {
            if !budget.spend(1 + self.fit.reach.len() / 4) {
                return None;
            }
            let Some(mut range) = apply_support(&self.graph, range, &self.support, budget)? else {
                continue;
            };
            if self.remaining && range.must.count_ones() >= 3 {
                if !budget.spend(b.p.len()) {
                    return None;
                }
                let Some(remaining) = remaining_range(b, &self.index, range) else {
                    continue;
                };
                let Some(tightened) = self.graph.restrict(remaining) else {
                    continue;
                };
                range = tightened;
            }
            let size = range.must.count_ones() as usize;
            if size >= range.minimum
                && size <= range.maximum
                && self
                    .graph
                    .connected(1u128 << range.must.trailing_zeros(), range.must)
                    == range.must
            {
                if !budget.spend(size) {
                    return None;
                }
                let tile: Vec<_> = self
                    .fit
                    .reach
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &a)| (range.must & (1u128 << i) != 0).then_some(a))
                    .collect();
                if let Some(cells) = complete_pair(b, self.fit.mapping, &tile) {
                    if !self.remaining {
                        return Some(Some(cells));
                    }
                    if !budget.spend(b.p.len() * 2) {
                        return None;
                    }
                    if leftover_shape::balanced(b, &cells) && leftover_shape::clues_fit(b, &cells) {
                        return Some(Some(cells));
                    }
                }
            }
            if let Some((inside, outside)) = self.graph.split(range) {
                stack.push(outside);
                stack.push(inside);
            }
        }
        Some(None)
    }

    // The complement of a canonical edge mark has at most two
    // membership cases in a fixed isometry. Search each case until the
    // first witness, rather than listing all completions of the fit.
    fn counterexample(
        &self,
        range: crate::polyomino::MaskRange,
        mark: (usize, bool),
        budget: &mut Budget,
    ) -> Option<Option<Vec<usize>>> {
        use crate::polyomino::MaskRange;
        let (a, c) = self.board.p.edges()[mark.0];
        let (a, c) = (self.index[a], self.index[c]);
        let mut cases = Vec::with_capacity(2);
        if mark.1 {
            if a != 0 && c != 0 && (a | c) & !range.may == 0 {
                cases.push(MaskRange {
                    must: range.must | a | c,
                    ..range
                });
            }
            if (a | c) & range.must == 0 {
                cases.push(MaskRange {
                    may: range.may & !(a | c),
                    ..range
                });
            }
        } else {
            for bit in [a, c] {
                if bit & range.must == 0 {
                    cases.push(MaskRange {
                        may: range.may & !bit,
                        ..range
                    });
                }
            }
        }
        for case in cases {
            if let Some(cells) = self.find(case, budget)? {
                return Some(Some(cells));
            }
        }
        Some(None)
    }
}

/// Find a witness for an edge's opposite value, sharing each successful
/// placement among every remaining edge. An exhausted search never
/// proves absence of a witness.
pub(super) fn witnesses(
    b: &Board<'_>,
    k: usize,
    region: &[usize],
    fixed: &[usize],
    cap: usize,
    lists: &[(usize, shape_list::List)],
    budget: &mut Budget,
) -> Result<Witnesses, Conflict> {
    let mut common: Option<Marks> = None;
    let mut witnesses = 0u32;
    let mut tested = 0u32;
    let complete = visit_overlaps(
        b,
        k,
        region,
        fixed,
        cap,
        budget,
        |mapping, _, reach, required, cap, budget| {
            if reach.len() > 128 {
                return None;
            }
            let fit = Fit {
                mapping,
                reach,
                required: &required,
                cap,
            };
            let (graph, mut range) = mask_constraints(b, &fit);
            if let Some(n) = b.numbers[k] {
                range.minimum = n;
                range.maximum = n;
            }
            let mut index = vec![0u128; b.p.len()];
            for (i, &a) in reach.iter().enumerate() {
                let bit = 1u128 << i;
                index[a] = bit;
                index[mapping[a].unwrap()] = bit;
            }
            let support = project_lists(b, k, &fit, lists, budget)?;
            let search = WitnessFit {
                board: b,
                fit,
                graph,
                index,
                support,
                remaining: !lists.is_empty(),
            };
            let Some(range) = apply_support(&search.graph, range, &search.support, budget)? else {
                return Some(());
            };
            if common.is_none() {
                let Some(cells) = search.find(range, budget)? else {
                    return Some(());
                };
                let marks = shape_list::common(b, &vec![shape_list::prepare(b.p, cells)]);
                tested = marks.len() as u32;
                common = Some(marks);
                witnesses = 1;
            }
            let marks = common.as_mut().unwrap();
            let mut i = 0;
            while i < marks.len() {
                if let Some(cells) = search.counterexample(range, marks[i], budget)? {
                    witnesses += 1;
                    marks.retain(|&(e, v)| {
                        let (a, c) = b.p.edges()[e];
                        let a = cells.binary_search(&a).is_ok();
                        let c = cells.binary_search(&c).is_ok();
                        if v {
                            a != c
                        } else {
                            a && c
                        }
                    });
                    // Earlier edges have already been checked for this fit;
                    // a witness cannot remove them.
                } else {
                    i += 1;
                }
            }
            if marks.is_empty() {
                return None;
            }
            Some(())
        },
    );
    if common.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Witnesses::NoCommon);
    }
    if complete.is_none() {
        return Ok(Witnesses::Unknown);
    }
    let Some(marks) = common else {
        return Err(Conflict::Shape);
    };
    let mut d = Deduction::new("shape_witness", marks, b.blocks[k].clone());
    d.partial = true;
    d.depth = Some(tested);
    d.candidates = Some(witnesses);
    d.shape_numbered = Some(b.numbers[k].is_some());
    d.shape_size = b.numbers[k];
    Ok(Witnesses::Deduction(d))
}

#[cfg(test)]
#[test]
fn footprint_of_full_square() {
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, true, true, false, false, true, true],
        &[(0, 4)],
    );
    let b = Board::new(&p, &[None; 10]).unwrap();
    let d = bounds(
        &b,
        0,
        &[0, 1, 4, 5],
        &[0],
        4,
        0,
        &mut super::fixtures::budget(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.marks.len(), 10);
    assert!(d.marks.iter().all(|&(_, v)| !v));
}

#[cfg(test)]
mod comparison {
    use super::*;
    use crate::solver::techniques::shape_overlap::{grow_masks, placements};
    use std::collections::BTreeSet;

    fn reference(b: &Board<'_>, k: usize, region: &[usize], fixed: &[usize], cap: usize) -> List {
        let mut budget = Budget {
            work: 0,
            limit: 100_000_000,
        };
        let mut result = BTreeSet::new();
        visit_overlaps(
            b,
            k,
            region,
            fixed,
            cap,
            &mut budget,
            |mapping, _, reach, required, cap, budget| {
                assert!(reach.len() <= 128);
                grow_masks(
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
                )
            },
        )
        .expect("reference enumeration must finish");
        result
            .into_iter()
            .map(|cells| shape_list::prepare(b.p, cells))
            .collect()
    }

    type List = shape_list::List;

    fn compare(p: &Puzzle, walls: &[Option<bool>], counts: &mut [usize; 4]) {
        let b = Board::new(p, walls).unwrap();
        for (k, block) in b.blocks.iter().enumerate() {
            let color = p.gray()[block[0]];
            let fixed = b.fixed_color(k, color);
            let region = b.reach(k, color, &fixed[..1]);
            let cap = region.len().min(b.numbers[k].unwrap_or(usize::MAX));
            let reference = reference(&b, k, &region, &fixed, cap);
            counts[0] += 1;
            let full = placements(
                &b,
                k,
                &region,
                &fixed,
                cap,
                &mut Budget {
                    work: 0,
                    limit: 100_000_000,
                },
            )
            .unwrap();
            assert_eq!(
                full,
                reference
                    .iter()
                    .map(|c| c.cells.clone())
                    .collect::<Vec<_>>()
            );
            let common = if reference.is_empty() {
                Vec::new()
            } else {
                shape_list::common(&b, &reference)
            };
            if !reference.is_empty() {
                let mut relation = vec![vec![false; p.len()]; p.len()];
                for candidate in &reference {
                    let variants = shape_correspondence::mappings(
                        p,
                        &candidate.cells,
                        &mut Budget {
                            work: 0,
                            limit: 10_000_000,
                        },
                    )
                    .unwrap();
                    assert!(!variants.is_empty());
                    for mapping in variants {
                        for (a, c) in mapping {
                            relation[a][c] = true;
                            relation[c][a] = true;
                        }
                    }
                }
                let (may, must) = envelope_relation(
                    &b,
                    k,
                    &region,
                    &fixed,
                    cap,
                    Some(&relation),
                    &mut Budget {
                        work: 0,
                        limit: 10_000_000,
                    },
                )
                .unwrap()
                .unwrap();
                for candidate in &reference {
                    assert!(candidate.cells.iter().all(|&i| may[i]));
                    assert!(must
                        .iter()
                        .enumerate()
                        .all(|(i, &v)| !v || candidate.cells.binary_search(&i).is_ok()));
                }
                counts[3] += 1;
            }
            for depth in [0, 3] {
                match bounds(
                    &b,
                    k,
                    &region,
                    &fixed,
                    cap,
                    depth,
                    &mut Budget {
                        work: 0,
                        limit: 10_000_000,
                    },
                ) {
                    Err(_) => assert!(reference.is_empty()),
                    Ok(Some(d)) => {
                        assert!(d.partial);
                        assert!(
                            !reference.is_empty()
                                && d.marks.iter().all(|mark| common.contains(mark))
                        );
                        counts[1] += 1;
                    }
                    Ok(None) => {}
                }
            }
            match witnesses(
                &b,
                k,
                &region,
                &fixed,
                cap,
                &[],
                &mut Budget {
                    work: 0,
                    limit: 10_000_000,
                },
            ) {
                Err(_) => assert!(reference.is_empty()),
                Ok(Witnesses::Deduction(d)) => {
                    assert!(d.partial);
                    assert!(
                        !reference.is_empty() && d.marks.iter().all(|mark| common.contains(mark))
                    );
                    counts[2] += 1;
                }
                Ok(Witnesses::NoCommon) => assert!(common.is_empty()),
                Ok(Witnesses::Unknown) => {}
            }
        }
    }

    fn compare_supported(p: &Puzzle, walls: &[Option<bool>]) -> (usize, usize) {
        let b = Board::new(p, walls).unwrap();
        let targets: Vec<_> = b
            .blocks
            .iter()
            .enumerate()
            .map(|(k, block)| {
                let fixed = b.fixed_color(k, p.gray()[block[0]]);
                let region = b.reach(k, p.gray()[block[0]], &fixed[..1]);
                let cap = region.len().min(b.numbers[k].unwrap_or(usize::MAX));
                (k, region, fixed, cap)
            })
            .collect();
        let lists: Vec<_> = targets
            .iter()
            .map(|(k, region, fixed, cap)| (*k, reference(&b, *k, region, fixed, *cap)))
            .collect();
        let mut deductions = 0;
        for (k, region, fixed, cap) in &targets {
            let filtered: List = lists[*k]
                .1
                .iter()
                .filter(|candidate| {
                    leftover_shape::balanced(&b, &candidate.cells)
                        && leftover_shape::clues_fit(&b, &candidate.cells)
                        && lists.iter().all(|(_, choices)| {
                            choices.iter().any(|other| {
                                candidate.cells == other.cells
                                    || candidate
                                        .cells
                                        .iter()
                                        .all(|i| other.cells.binary_search(i).is_err())
                            })
                        })
                })
                .cloned()
                .collect();
            assert!(!filtered.is_empty());
            let common = shape_list::common(&b, &filtered);
            match witnesses(
                &b,
                *k,
                region,
                fixed,
                *cap,
                &lists,
                &mut Budget {
                    work: 0,
                    limit: 10_000_000,
                },
            )
            .unwrap()
            {
                Witnesses::Deduction(d) => {
                    assert!(d.marks.iter().all(|mark| common.contains(mark)));
                    deductions += 1;
                }
                Witnesses::Unknown | Witnesses::NoCommon => {}
            }
        }
        (targets.len(), deductions)
    }

    #[test]
    fn partial_matches_all_placements() {
        let mut counts = [0; 4];
        let mut supported = (0, 0);
        for line in include_str!("../../../testdata/own.tsv")
            .lines()
            .chain(include_str!("../../../testdata/own-extra.tsv").lines())
        {
            let p = crate::puzzlink::parse(line.rsplit('\t').next().unwrap()).unwrap();
            if p.len() > 64 {
                continue;
            }
            let walls = vec![None; p.edge_count()];
            compare(&p, &walls, &mut counts);
            let solution = crate::count_solutions(&p, 2, 5_000_000).first.unwrap();
            let walls: Vec<_> = solution
                .into_iter()
                .enumerate()
                .map(|(e, v)| (e % 3 == 0).then_some(v))
                .collect();
            compare(&p, &walls, &mut counts);
        }
        // Congruent row pairs give valid self-made boards of different
        // dimensions. Both the untouched and a partially marked state
        // are compared, with a known partition used only for marks.
        for (w, h) in [(6, 6), (7, 6), (8, 8)] {
            for parity in 0..2 {
                let gray: Vec<_> = (0..w * h).map(|i| (i / w + parity) % 2 == 0).collect();
                let numbers: Vec<_> = (0..h / 2)
                    .map(|row| (2 * row * w + parity, w as u32))
                    .collect();
                let p = super::super::fixtures::puzzle(w, h, &gray, &numbers);
                let answer: Vec<_> = p
                    .edges()
                    .iter()
                    .map(|&(a, c)| a / w / 2 != c / w / 2)
                    .collect();
                assert!(crate::check_solution(&p, &answer).is_ok());
                compare(&p, &vec![None; p.edge_count()], &mut counts);
                let walls: Vec<_> = answer
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (i % 3 == 0).then_some(v))
                    .collect();
                compare(&p, &walls, &mut counts);
                let checked = compare_supported(&p, &walls);
                supported.0 += checked.0;
                supported.1 += checked.1;
            }
        }
        // Two twelve-cell halves on each side of a vertical separation.
        let w = 8;
        let h = 6;
        let gray: Vec<_> = (0..w * h).map(|i| i / w >= 3).collect();
        let p = super::super::fixtures::puzzle(w, h, &gray, &[(0, 12), (4, 12)]);
        let answer: Vec<_> = p
            .edges()
            .iter()
            .map(|&(a, c)| a % w / 4 != c % w / 4)
            .collect();
        assert!(crate::check_solution(&p, &answer).is_ok());
        let walls: Vec<_> = answer
            .iter()
            .enumerate()
            .map(|(i, &v)| (v || i % 4 == 0).then_some(v))
            .collect();
        compare(&p, &walls, &mut counts);
        let checked = compare_supported(&p, &walls);
        supported.0 += checked.0;
        supported.1 += checked.1;
        println!(
            "supported witness blocks {}, deductions {}",
            supported.0, supported.1
        );
        println!(
            "blocks {}, bound/root deductions {}, witness deductions {}, correspondence envelopes {}",
            counts[0], counts[1], counts[2], counts[3]
        );
        assert!(counts[1] > 0 && counts[2] > 0);
    }
}

#[cfg(test)]
#[test]
fn a_neck_leaves_only_one_balanced_extension() {
    use crate::polyomino::MaskRange;
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[]);
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let range = MaskRange {
        must: 1,
        may: 3,
        minimum: 1,
        maximum: 2,
    };
    let result = remaining_range(&b, &[2, 1, 1, 2], range).unwrap();
    assert_eq!(result.must, 3);
    assert!(remaining_range(&b, &[2, 1, 1, 2], MaskRange { may: 1, ..range }).is_none());
}
