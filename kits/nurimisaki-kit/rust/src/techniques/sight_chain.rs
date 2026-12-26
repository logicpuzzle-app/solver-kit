use super::{sight_overlap::locally_possible, *};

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
    for (a, left) in g.rays.iter().enumerate() {
        if active[a].count_ones() < 2 {
            continue;
        }
        for &b in &g.ray_pairs[a] {
            let right = &g.rays[b];
            if active[b].count_ones() < 2 {
                continue;
            }
            let mut supports = [0; 4];
            for (k, l) in left.iter().enumerate() {
                if active[a] & (1 << k) == 0 {
                    continue;
                }
                for (m, r) in right.iter().enumerate() {
                    if active[b] & (1 << m) == 0 || l.iter().any(|&(i, c)| r.contains(&(i, 3 - c)))
                    {
                        continue;
                    }
                    let mut merged = l.clone();
                    merged.extend(r.iter().copied().filter(|v| !l.contains(v)));
                    if locally_possible(g, ctx.cells, &merged) {
                        supports[k] |= 1 << m;
                    }
                }
            }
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
