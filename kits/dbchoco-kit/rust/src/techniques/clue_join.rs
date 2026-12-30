//! If the unreserved cells in a same-color region are fewer than n,
//! two separate halves of size n cannot both fit there.
use super::*;
use std::collections::BTreeMap;

pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    let (_, tiles) =
        b.p.groups(|a, c, e| b.p.gray()[a] == b.p.gray()[c] && b.walls[e] != Some(true));
    for tile in tiles {
        let mut numbered = BTreeMap::<usize, Vec<usize>>::new();
        for &i in &tile {
            if let Some(n) = b.numbers[b.ids[i]] {
                numbered.entry(n).or_default().push(i);
            }
        }
        let reserved = numbered.keys().sum::<usize>();
        if reserved > tile.len() {
            return Err(Conflict::Size);
        }
        for (n, required) in numbered {
            if n <= tile.len() - reserved
                || required.len() < 2
                || required.iter().all(|&i| b.ids[i] == b.ids[required[0]])
            {
                continue;
            }
            if required.len() > n {
                return Err(Conflict::Number);
            }
            let mut possible = vec![true; b.p.len()];
            for &root in &required {
                if !budget.spend(tile.len()) {
                    return Ok(None);
                }
                let mut distance = vec![usize::MAX; b.p.len()];
                let mut q = vec![root];
                distance[root] = 0;
                let mut head = 0;
                while head < q.len() {
                    let i = q[head];
                    head += 1;
                    if distance[i] + 1 >= n {
                        continue;
                    }
                    for &(j, e) in &b.p.adjacent[i] {
                        if distance[j] == usize::MAX
                            && b.p.gray()[j] == b.p.gray()[root]
                            && b.walls[e] != Some(true)
                            && required.iter().all(|&r| b.compatible(b.ids[r], j))
                        {
                            distance[j] = distance[i] + 1;
                            q.push(j);
                        }
                    }
                }
                for (i, v) in possible.iter_mut().enumerate() {
                    *v &= distance[i] != usize::MAX;
                }
            }
            if required.iter().any(|&i| !possible[i]) || possible.iter().filter(|&&v| v).count() < n
            {
                return Err(Conflict::Number);
            }
            let all = possible.iter().filter(|&&v| v).count() == n;
            let mut marks = Vec::new();
            for (e, &(a, c)) in b.p.edges().iter().enumerate() {
                if b.walls[e].is_some() || b.p.gray()[a] != b.p.gray()[c] {
                    continue;
                }
                let a_required = required.binary_search(&a).is_ok() || (all && possible[a]);
                let c_required = required.binary_search(&c).is_ok() || (all && possible[c]);
                if a_required && c_required {
                    marks.push((e, false));
                } else if (a_required && !possible[c]) || (c_required && !possible[a]) {
                    marks.push((e, true));
                }
            }
            if !all {
                let (sum, cuts, _) = bridges::cuts(
                    b.p,
                    required[0],
                    |_, j, e| possible[j] && b.walls[e] != Some(true),
                    |i| i32::from(required.binary_search(&i).is_ok()),
                );
                if sum as usize != required.len() {
                    return Err(Conflict::Partner);
                }
                marks.extend(cuts.into_iter().filter_map(|(e, n)| {
                    (n > 0 && n < sum && b.walls[e].is_none()).then_some((e, false))
                }));
            }
            if !marks.is_empty() {
                return Ok(Some(Deduction::new("clue_join", marks, required)));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn equal_numbers_must_share_the_half() {
    let p = super::fixtures::puzzle(
        5,
        2,
        &[
            false, false, false, false, false, true, true, true, true, true,
        ],
        &[(0, 3), (2, 3), (4, 2)],
    );
    let b = Board::new(&p, &[None; 13]).unwrap();
    let d = find(&b, &mut super::fixtures::budget()).unwrap().unwrap();
    assert!(d.marks.contains(&(0, false)));
    assert!(d.marks.contains(&(1, false)));
    assert!(d.marks.contains(&(2, true)));
}
