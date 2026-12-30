use super::shape_list::{common, deduction, Cache, List};
use super::*;
use std::collections::BTreeSet;
pub(super) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut Cache,
    mut incomplete: Vec<(usize, Vec<usize>)>,
    lists: &mut Vec<(usize, List)>,
    tier: u8,
) -> Result<Option<Deduction>, Conflict> {
    // Every possible block touches an opposite-color cell reachable from
    // the source tile. If their lists are complete, their union is a
    // complete list for the source too, even if its own enumeration was cut off.
    let mut changed = true;
    while changed {
        changed = false;
        let mut pending = Vec::new();
        for (k, region) in incomplete {
            let color = b.p.gray()[region[0]];
            let contacts: BTreeSet<_> = region
                .iter()
                .flat_map(|&i| {
                    b.p.adjacent[i].iter().filter_map(move |&(j, e)| {
                        (b.p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                            .then_some(b.ids[j])
                    })
                })
                .collect();
            let mut union = std::collections::BTreeMap::new();
            let mut complete = true;
            for other in contacts {
                let Some(list) = cache.get(b, other) else {
                    complete = false;
                    break;
                };
                if !budget.spend(list.iter().map(|c| c.cells.len()).sum()) {
                    return Ok(None);
                }
                for candidate in list {
                    if b.blocks[k]
                        .iter()
                        .all(|i| candidate.cells.binary_search(i).is_ok())
                    {
                        union.insert(candidate.cells.clone(), candidate);
                    }
                }
            }
            if !complete {
                pending.push((k, region));
                continue;
            }
            if union.is_empty() {
                return Err(Conflict::Shape);
            }
            let list: List = union.into_values().collect();
            let marks = common(b, &list);
            cache.store(b, k, list.clone());
            if !marks.is_empty() && (list.len() <= 16 || tier >= 5) {
                return Ok(Some(deduction(
                    b,
                    k,
                    if list.len() > 16 {
                        "shape_deep"
                    } else if list[0].cells.iter().any(|&i| {
                        b.ids[i] != k
                            && b.p.gray()[i] != color
                            && list.iter().all(|c| c.cells.binary_search(&i).is_ok())
                    }) {
                        "only_cover"
                    } else {
                        "shape_contact"
                    },
                    marks,
                    region,
                    &list,
                    false,
                )));
            }
            if list.len() <= 256 {
                lists.push((k, list))
            }
            changed = true;
        }
        incomplete = pending;
    }

    Ok(None)
}
#[cfg(test)]
#[test]
fn partner_lists_cover_source() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[None; 4]).unwrap();
    let mut cache = Cache::new(&p);
    cache.store(&b, 2, vec![prepare(&p, vec![0, 2])]);
    cache.store(&b, 3, vec![prepare(&p, vec![1, 3])]);
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut cache,
        vec![(0, vec![0, 1])],
        &mut Vec::new(),
        5,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "only_cover");
    assert_eq!(d.candidates, Some(1));
    assert_eq!(d.shapes[0].name, Some("monomino"));
    assert!(d.marks.contains(&(2, false)));
    assert!(d.marks.contains(&(0, true)));
}
