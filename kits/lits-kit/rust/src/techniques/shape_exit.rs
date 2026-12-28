use super::contacts::contact;
use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &[Vec<&Placement>],
    graph: &[Vec<usize>],
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    for r in 0..domains.len() {
        let d: Vec<_> = domains[r]
            .iter()
            .copied()
            .filter(|a| {
                graph[r].iter().any(|&s| {
                    domains[s].iter().any(|b| {
                        *work += 1;
                        *work > cap || contact(a, b, c)
                    })
                })
            })
            .collect();
        if *work > cap {
            return Ok(None);
        }
        let next = common(g, c, r, &d)?;
        if &next != c {
            return Ok(Some((SHAPE_EXIT, next, vec![r])));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn shape_exit_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "shape_exit", &[2, 7], &[5, 10]);
}
