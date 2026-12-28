use super::*;
pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &[Vec<&Placement>],
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    let p = g.p;
    if p.rooms.len() > 1 {
        let mut graph = vec![vec![]; p.rooms.len()];
        for &(r, s) in &g.pairs {
            *work += 1;
            if domains[r].iter().any(|a| {
                domains[s].iter().any(|b| {
                    *work += 1;
                    *work > cap || contact(a, b, c)
                })
            }) {
                graph[r].push(s);
                graph[s].push(r);
            }
        }
        if *work > cap {
            return Ok(None);
        }
        if let Some(step) = super::shape_exit::apply(g, c, domains, &graph, work, cap)? {
            return Ok(Some(step));
        }
        if let Some(step) = super::room_partition::apply(g, c, domains, &graph, work, cap)? {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

pub(super) fn contact(a: &Placement, b: &Placement, c: &Cells) -> bool {
    a.shape != b.shape
        && a.exit.iter().any(|i| b.a.contains(i))
        && !a.squares.iter().any(|sq| {
            sq.iter()
                .all(|&i| a.a.contains(&i) || b.a.contains(&i) || c[i] == Some(true))
        })
}
