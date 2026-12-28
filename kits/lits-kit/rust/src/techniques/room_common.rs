use super::*;
pub(in crate::solver) fn apply<'a>(
    g: &'a Geometry,
    c: &Cells,
    work: &mut u64,
    cap: u64,
) -> Result<(Deduction, Vec<Vec<&'a Placement>>), usize> {
    let p = g.p;
    let mut domains = vec![];
    for (r, all) in g.placements.iter().enumerate() {
        *work += all.len() as u64;
        if *work > cap {
            return Ok((None, vec![]));
        }
        let forced: Vec<_> = p.rooms[r]
            .iter()
            .copied()
            .filter(|&i| c[i] == Some(true))
            .collect();
        let d: Vec<_> = all
            .iter()
            .filter(|a| {
                a.a.iter().all(|&i| c[i] != Some(false))
                    && forced.iter().all(|i| a.a.contains(i))
                    && !a
                        .squares
                        .iter()
                        .any(|s| s.iter().all(|&i| a.a.contains(&i) || c[i] == Some(true)))
            })
            .collect();
        let next = common(g, c, r, &d)?;
        if &next != c {
            return Ok((Some((ROOM_COMMON, next, vec![r])), vec![]));
        }
        domains.push(d);
    }
    Ok((None, domains))
}

#[cfg(test)]
#[test]
fn room_common_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "room_common", &[1], &[]);
}
