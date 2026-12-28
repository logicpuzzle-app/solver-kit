use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    let p = g.p;
    *work += p.len() as u64;
    if !connected(p, c, None) {
        return Err(BLACK_CUT);
    }
    // Only test cells whose removal could disconnect the available graph.
    for i in 0..p.len() {
        if c[i].is_none()
            && p.adj[i].iter().filter(|&&j| c[j] != Some(false)).count() >= 2
            && local_cut(p, c, i)
        {
            *work += p.len() as u64;
            if *work > cap {
                return Ok(None);
            }
            if !connected(p, c, Some(i)) {
                let mut next = c.clone();
                next[i] = Some(true);
                return Ok(Some((BLACK_CUT, next, vec![p.room_ids[i]])));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn black_cut_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "black_cut", &[12], &[]);
}
