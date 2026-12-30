//! Every real block provides a bijection of its white and gray cells
//! through one of the eight isometries. A board-wide bijection is a
//! necessary condition, including when some block lists are incomplete.
use super::*;
use std::collections::BTreeMap;

type Mapping = Vec<(usize, usize)>;

pub(super) fn mappings(p: &Puzzle, cells: &[usize], budget: &mut Budget) -> Option<Vec<Mapping>> {
    let white: Vec<_> = cells.iter().copied().filter(|&i| !p.gray()[i]).collect();
    let gray: Vec<_> = cells.iter().copied().filter(|&i| p.gray()[i]).collect();
    let left = crate::polyomino::coordinates(p.w(), &white);
    let right = crate::polyomino::coordinates(p.w(), &gray);
    let gx = right.iter().map(|&(x, _)| x).min().unwrap();
    let gy = right.iter().map(|&(_, y)| y).min().unwrap();
    let mut result = Vec::new();
    for direction in 0..8 {
        if !budget.spend(white.len()) {
            return None;
        }
        let points: Vec<_> = left
            .iter()
            .map(|&point| crate::polyomino::transform(point, direction))
            .collect();
        let x = gx - points.iter().map(|&(x, _)| x).min().unwrap();
        let y = gy - points.iter().map(|&(_, y)| y).min().unwrap();
        let mut mapping = Vec::new();
        for (&i, &(dx, dy)) in white.iter().zip(&points) {
            let (cx, cy) = (x + dx, y + dy);
            if cx < 0 || cy < 0 || cx >= p.w() as i32 || cy >= p.h() as i32 {
                break;
            }
            let j = cy as usize * p.w() + cx as usize;
            if gray.binary_search(&j).is_err() {
                break;
            }
            mapping.push((i, j));
        }
        if mapping.len() == white.len() && !result.contains(&mapping) {
            result.push(mapping);
        }
    }
    Some(result)
}

pub(super) fn find(
    b: &Board<'_>,
    cache: &mut shape_list::Cache,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    if b.p.len() > 225 {
        return Ok(None);
    }
    let mut by_cell = vec![None; b.p.len()];
    let mut known = Vec::new();
    let mut table = BTreeMap::<Vec<usize>, Vec<Mapping>>::new();
    for k in 0..b.blocks.len() {
        let Some(list) = cache.get(b, k).filter(|list| list.len() <= 48) else {
            continue;
        };
        if list.is_empty() {
            return Err(Conflict::Shape);
        }
        let mut possible = vec![vec![false; b.p.len()]; b.blocks[k].len()];
        for candidate in &list {
            if !table.contains_key(&candidate.cells) {
                let Some(value) = mappings(b.p, &candidate.cells, budget) else {
                    return Ok(None);
                };
                table.insert(candidate.cells.clone(), value);
            }
            for mapping in &table[&candidate.cells] {
                if !budget.spend(mapping.len() * b.blocks[k].len()) {
                    return Ok(None);
                }
                for (i, &a) in b.blocks[k].iter().enumerate() {
                    for &(white, gray) in mapping {
                        if white == a {
                            possible[i][gray] = true;
                        }
                        if gray == a {
                            possible[i][white] = true;
                        }
                    }
                }
            }
        }
        for (&i, choices) in b.blocks[k].iter().zip(possible) {
            by_cell[i] = Some(choices);
        }
        known.push(k);
    }
    if known.is_empty() {
        return Ok(None);
    }
    let (tile_ids, tiles) =
        b.p.groups(|a, c, e| b.p.gray()[a] == b.p.gray()[c] && b.walls[e] != Some(true));
    let mut contacts = vec![Vec::new(); tiles.len()];
    for (e, &(a, c)) in b.p.edges().iter().enumerate() {
        if b.p.gray()[a] != b.p.gray()[c] && b.walls[e] != Some(true) {
            contacts[tile_ids[a]].push(tile_ids[c]);
            contacts[tile_ids[c]].push(tile_ids[a]);
        }
    }
    for list in &mut contacts {
        list.sort_unstable();
        list.dedup();
    }
    let white: Vec<_> = (0..b.p.len()).filter(|&i| !b.p.gray()[i]).collect();
    if white.len() * 2 != b.p.len() {
        return Err(Conflict::Size);
    }
    let mut edges = Vec::new();
    for &a in &white {
        let mut choices = Vec::new();
        for &tile in &contacts[tile_ids[a]] {
            for &c in &tiles[tile] {
                if !budget.spend(1) {
                    return Ok(None);
                }
                if b.compatible(b.ids[a], c)
                    && by_cell[a].as_ref().is_none_or(|v| v[c])
                    && by_cell[c].as_ref().is_none_or(|v| v[a])
                    && cache.correspondence().is_none_or(|v| v[a][c])
                {
                    choices.push(c);
                }
            }
        }
        edges.push(choices);
    }
    let mut matched = vec![None; b.p.len()];
    let mut order: Vec<_> = (0..white.len()).collect();
    order.sort_by_key(|&i| (edges[i].len(), i));
    for i in order {
        match partner_matching::augment(
            i,
            &edges,
            &mut matched,
            &mut vec![false; b.p.len()],
            budget,
        ) {
            Some(true) => {}
            Some(false) => return Err(Conflict::Shape),
            None => return Ok(None),
        }
    }
    let Some(components) = clue_packing::allocation_components(&edges, &matched, budget) else {
        return Ok(None);
    };
    let mut relation = vec![vec![false; b.p.len()]; b.p.len()];
    for (i, &a) in white.iter().enumerate() {
        for &c in &edges[i] {
            if components[i] == components[matched[c].unwrap()] {
                relation[a][c] = true;
                relation[c][a] = true;
            }
        }
    }
    let mut marks = Vec::new();
    for (e, &(a, c)) in b.p.edges().iter().enumerate() {
        if b.walls[e].is_none()
            && relation[a][c]
            && (relation[a].iter().filter(|&&v| v).count() == 1
                || relation[c].iter().filter(|&&v| v).count() == 1)
        {
            marks.push((e, false));
        }
    }
    for k in known {
        let Some(mut list) = cache.get(b, k) else {
            continue;
        };
        let before = list.len();
        list.retain(|candidate| {
            table.get(&candidate.cells).is_none_or(|variants| {
                variants
                    .iter()
                    .any(|mapping| mapping.iter().all(|&(a, c)| relation[a][c]))
            })
        });
        if list.is_empty() {
            return Err(Conflict::Shape);
        }
        if list.len() != before {
            marks.extend(shape_list::common(b, &list));
            cache.store(b, k, list);
        }
    }
    cache.set_correspondence(relation);
    if marks.is_empty() {
        Ok(None)
    } else {
        let mut d = Deduction::new("shape_allocation", marks, (0..b.p.len()).collect());
        d.partial = true;
        Ok(Some(d))
    }
}

#[cfg(test)]
#[test]
fn shape_correspondences_are_isometries() {
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, true, true, false, false, true, true],
        &[],
    );
    let shapes = mappings(
        &p,
        &(0..8).collect::<Vec<_>>(),
        &mut super::fixtures::budget(),
    )
    .unwrap();
    assert_eq!(shapes.len(), 8);
    assert!(shapes.iter().all(|mapping| mapping.len() == 4));
}
