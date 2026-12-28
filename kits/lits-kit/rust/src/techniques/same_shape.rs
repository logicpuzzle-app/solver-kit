use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &mut [Vec<&Placement>],
) -> Result<Deduction, usize> {
    let p = g.p;
    for r in 0..domains.len() {
        let mut related = vec![r];
        let mut d = domains[r].clone();
        d.retain(|a| {
            !a.exit.iter().any(|&i| {
                let s = p.room_ids[i];
                let same = c[i] == Some(true) && domains[s].iter().all(|b| a.shape == b.shape);
                if same {
                    related.push(s)
                }
                same
            })
        });
        let next = common(g, c, r, &d).map_err(|_| 4usize)?;
        if &next != c {
            return Ok(Some((SAME_SHAPE, next, related)));
        }
        domains[r] = d;
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn same_shape_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "same_shape", &[11], &[]);
}
