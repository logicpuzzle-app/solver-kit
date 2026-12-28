use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &mut [Vec<&Placement>],
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    loop {
        let mut changed = false;
        for &(r, s) in &g.pairs {
            for (r, s) in [(r, s), (s, r)] {
                let mut d = domains[r].clone();
                d.retain(|a| {
                    domains[s].iter().any(|b| {
                        *work += 1;
                        if *work > cap {
                            return true;
                        }
                        !(a.shape == b.shape && a.exit.iter().any(|i| b.a.contains(i)))
                            && !a.squares.iter().any(|sq| {
                                sq.iter().all(|&i| {
                                    a.a.contains(&i) || b.a.contains(&i) || c[i] == Some(true)
                                })
                            })
                    })
                });
                if *work > cap {
                    return Ok(None);
                }
                let next = common(g, c, r, &d)?;
                if &next != c {
                    return Ok(Some((ROOM_PAIR, next, vec![r, s])));
                }
                changed |= d.len() != domains[r].len();
                domains[r] = d;
            }
        }
        if !changed {
            return Ok(None);
        }
    }
}

#[cfg(test)]
#[test]
fn room_pair_marks() {
    super::assert_step("lits/6/6/4l5ob4co5pqa", "room_pair", &[4], &[]);
}
