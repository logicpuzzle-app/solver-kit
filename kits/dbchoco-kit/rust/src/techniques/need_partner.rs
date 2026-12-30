use super::*;
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        if b.counts[k][0] > 0 && b.counts[k][1] > 0 {
            continue;
        }
        let color = b.p.gray()[b.blocks[k][0]];
        if !budget.spend(b.p.len()) {
            return Ok(None);
        }
        let region = b.reach(k, color, &b.blocks[k][..1]);
        let exits: Vec<_> = region
            .iter()
            .flat_map(|&i| {
                b.p.adjacent[i].iter().filter_map(move |&(j, e)| {
                    (b.p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                        .then_some(e)
                })
            })
            .collect();
        if exits.is_empty() {
            return Err(Conflict::Partner);
        }
        if exits.len() == 1 {
            let edge = exits[0];
            let (a, c) = b.p.edges()[edge];
            let contact = if b.p.gray()[a] == color { a } else { c };
            let root = b.blocks[k][0];
            let mut marks = Vec::new();
            if b.walls[edge].is_none() {
                marks.push((edge, false))
            }
            if contact != root {
                let (_, cuts, _) = bridges::cuts(
                    b.p,
                    root,
                    |_, j, e| {
                        b.walls[e] != Some(true) && b.p.gray()[j] == color && b.compatible(k, j)
                    },
                    |i| i32::from(i == root) - i32::from(i == contact),
                );
                marks.extend(
                    cuts.into_iter().filter_map(|(e, n)| {
                        (n != 0 && b.walls[e].is_none()).then_some((e, false))
                    }),
                );
            }
            if !marks.is_empty() {
                let mut focus = region;
                focus.extend([a, c]);
                return Ok(Some(Deduction::new("need_partner", marks, focus)));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn connect_to_only_partner() {
    let p = super::fixtures::puzzle(4, 1, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    let mut marks = find(&b, &mut super::fixtures::budget())
        .unwrap()
        .unwrap()
        .marks;
    marks.sort_unstable();
    assert_eq!(marks, vec![(0, false), (1, false)]);
}
#[cfg(test)]
#[test]
fn do_not_repeat_an_existing_contact() {
    let p = super::fixtures::puzzle(4, 1, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[None, Some(false), None]).unwrap();
    let d = find(&b, &mut super::fixtures::budget()).unwrap().unwrap();
    assert!(!d.marks.contains(&(1, false)));
    assert_eq!(d.marks, vec![(0, false)]);
}
