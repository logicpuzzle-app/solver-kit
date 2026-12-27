use super::{
    sight_overlap::{locally_possible, pair_supports},
    *,
};

struct Pair {
    a: usize,
    b: usize,
    // Each bit is an exit of circle b compatible with the indexed exit of a.
    supports: [u8; 4],
}

// Carry exit restrictions between overlapping circles until every remaining
// direction has a compatible direction at each neighbour.
pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let mut active = vec![0u8; g.circles.len()];
    for (i, rays) in g.rays.iter().enumerate() {
        for (k, ray) in rays.iter().enumerate() {
            if ctx.compatible(ray) && locally_possible(g, ctx.cells, ray) {
                active[i] |= 1 << k;
            }
        }
        if active[i] == 0 {
            return Err(());
        }
    }
    let mut pairs = Vec::new();
    for a in 0..g.rays.len() {
        if active[a].count_ones() < 2 {
            continue;
        }
        for (index, &b) in g.ray_pairs[a].iter().enumerate() {
            if active[b].count_ones() < 2 {
                continue;
            }
            let supports = pair_supports(g, ctx, a, index);
            pairs.push(Pair { a, b, supports });
        }
    }
    let mut focus = Vec::new();
    loop {
        let mut changed = false;
        for pair in &pairs {
            let (a, b) = (pair.a, pair.b);
            let mut keep_a = 0;
            let mut keep_b = 0;
            for (k, &support) in pair.supports.iter().enumerate() {
                if active[a] & (1 << k) != 0 && support & active[b] != 0 {
                    keep_a |= 1 << k;
                    keep_b |= support & active[b];
                }
            }
            if keep_a == 0 || keep_b == 0 {
                return Err(());
            }
            if active[a] != keep_a || active[b] != keep_b {
                changed = true;
                active[a] = keep_a;
                active[b] = keep_b;
                focus.extend([g.circles[a], g.circles[b]]);
            }
        }
        if !changed {
            break;
        }
    }
    for (i, rays) in g.rays.iter().enumerate() {
        let ways: Vec<_> = rays
            .iter()
            .enumerate()
            .filter(|(k, _)| active[i] & (1 << k) != 0)
            .map(|(_, p)| p.clone())
            .collect();
        let mut witnesses = focus.clone();
        witnesses.push(g.circles[i]);
        if ctx.emit(&common(&ways), &witnesses)? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn eliminates_unsupported_direction() {
    let s = deduction("nurimisaki/4/3/3g2o", &[], 17);
    assert!(s.white.contains(&4));
}
