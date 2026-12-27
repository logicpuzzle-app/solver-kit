use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let candidates: Vec<u8> = g
        .rays
        .iter()
        .map(|rays| {
            rays.iter()
                .enumerate()
                .filter(|(_, p)| ctx.compatible(p))
                .fold(0, |mask, (k, _)| mask | (1 << k))
        })
        .collect();
    for (a, &left) in candidates.iter().enumerate() {
        if left == 0 {
            return Err(());
        }
        if left.count_ones() < 2 {
            continue;
        }
        for (index, &b) in g.ray_pairs[a].iter().enumerate() {
            let right = candidates[b];
            if right.count_ones() < 2 {
                continue;
            }
            let supports = pair_supports(g, ctx, a, index);
            if (0..g.rays[a].len()).all(|k| left & (1 << k) == 0 || supports[k] == right) {
                continue;
            }
            let mut combinations = Vec::new();
            for (k, l) in g.rays[a].iter().enumerate() {
                for (m, r) in g.rays[b].iter().enumerate() {
                    if supports[k] & (1 << m) != 0 {
                        combinations.push(merge(l, r));
                    }
                }
            }
            if combinations.is_empty() {
                return Err(());
            }
            if ctx.emit(&common(&combinations), &[g.circles[a], g.circles[b]])? {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn merge(l: &Pattern, r: &Pattern) -> Pattern {
    let mut merged = l.clone();
    merged.extend(r.iter().copied().filter(|m| !l.contains(m)));
    merged
}

/// Both sight techniques use the same local compatibility test for pairs.
/// A cell outside the two ray neighbourhoods cannot change its result.
pub(super) fn pair_supports(
    g: &Geometry<'_>,
    ctx: &mut Context<'_>,
    a: usize,
    index: usize,
) -> [u8; 4] {
    let b = g.ray_pairs[a][index];
    let stamp = if let Some(cache) = ctx.cache.as_deref_mut() {
        if cache.sight_pairs.is_empty() {
            cache.sight_pairs = g
                .ray_pairs
                .iter()
                .map(|pairs| vec![(0, [0; 4]); pairs.len()])
                .collect();
        }
        let stamp = g.ray_near[a]
            .iter()
            .chain(&g.ray_near[b])
            .map(|&i| cache.changed_at[i])
            .max()
            .unwrap_or(1);
        let (previous, supports) = cache.sight_pairs[a][index];
        if stamp == previous {
            return supports;
        }
        stamp
    } else {
        0
    };
    let mut supports = [0; 4];
    for (k, l) in g.rays[a].iter().enumerate() {
        if !ctx.compatible(l) {
            continue;
        }
        for (m, r) in g.rays[b].iter().enumerate() {
            if !ctx.compatible(r) || l.iter().any(|&(i, c)| r.contains(&(i, 3 - c))) {
                continue;
            }
            if locally_possible(g, ctx.cells, &merge(l, r)) {
                supports[k] |= 1 << m;
            }
        }
    }
    if let Some(cache) = ctx.cache.as_deref_mut() {
        cache.sight_pairs[a][index] = (stamp, supports);
    }
    supports
}

// Only constraints touching the combined rays are relevant.
pub(super) fn locally_possible(g: &Geometry<'_>, cells: &[u8], marks: &[Mark]) -> bool {
    let value = |i| marks.iter().find(|m| m.0 == i).map_or(cells[i], |m| m.1);
    let w = g.p.w();
    let h = g.p.h();
    for &(i, _) in marks.iter().filter(|&&(i, _)| cells[i] == OPEN) {
        for j in std::iter::once(i).chain(g.neighbours[i].into_iter().flatten()) {
            if value(j) != WHITE {
                continue;
            }
            let mut white = 0;
            let mut possible = 0;
            for k in g.neighbours[j].into_iter().flatten() {
                white += usize::from(value(k) == WHITE);
                possible += usize::from(value(k) != BLACK);
            }
            if g.p.clues()[j] != Clue::None {
                if white > 1 || possible == 0 {
                    return false;
                }
            } else if possible < 2 {
                return false;
            }
        }
        let (x, y) = (i % w, i / w);
        for b in y.saturating_sub(1)..=y.min(h - 1) {
            for a in x.saturating_sub(1)..=x.min(w - 1) {
                if a + 1 >= w || b + 1 >= h {
                    continue;
                }
                let k = b * w + a;
                let color = value(k);
                if color != OPEN
                    && [k + 1, k + w, k + w + 1]
                        .into_iter()
                        .all(|j| value(j) == color)
                {
                    return false;
                }
            }
        }
    }
    true
}

#[test]
fn pair_exits() {
    let s = deduction("nurimisaki/4/3/3g3o", &[], 16);
    assert_eq!(s.black, vec![3]);
    assert!(s.white.is_empty());
}
