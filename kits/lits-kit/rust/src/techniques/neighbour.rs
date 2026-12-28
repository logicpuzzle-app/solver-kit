use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &mut [Vec<&Placement>],
) -> Result<Deduction, usize> {
    let p = g.p;
    for (r, d) in domains.iter_mut().enumerate() {
        if p.rooms.len() > 1 {
            d.retain(|a| a.exit.iter().any(|&i| c[i] != Some(false)));
        }
        let next = common(g, c, r, d)?;
        if &next != c {
            return Ok(Some((NEIGHBOUR, next, vec![r])));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn neighbour_marks() {
    super::assert_step("lits/5/5/d5p4acq4", "neighbour", &[15], &[20]);
}
