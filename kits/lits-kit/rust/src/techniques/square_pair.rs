use super::*;

pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &mut [Vec<&Placement>],
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    for &(r, s) in &g.pairs {
        for (r, s) in [(r, s), (s, r)] {
            let d: Vec<_> = domains[r]
                .iter()
                .copied()
                .filter(|a| {
                    domains[s].iter().any(|b| {
                        *work += 1;
                        *work > cap
                            || !a.squares.iter().any(|sq| {
                                sq.iter().all(|&i| {
                                    a.a.contains(&i) || b.a.contains(&i) || c[i] == Some(true)
                                })
                            })
                    })
                })
                .collect();
            if *work > cap {
                return Ok(None);
            }
            let next = common(g, c, r, &d)?;
            if &next != c {
                return Ok(Some((SQUARE_PAIR, next, vec![r, s])));
            }
            domains[r] = d;
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn square_pair_marks() {
    super::assert_step("lits/7/7/26qdraem0r90acpd1g", "square_pair", &[42], &[]);
}
