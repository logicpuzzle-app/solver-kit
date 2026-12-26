use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let candidates: Vec<_> = g
        .rays
        .iter()
        .map(|rays| {
            rays.iter()
                .filter(|p| ctx.compatible(p))
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect();
    for (a, left) in candidates.iter().enumerate() {
        if left.is_empty() {
            return Err(());
        }
        if left.len() < 2 {
            continue;
        }
        for &b in &g.ray_pairs[a] {
            let right = &candidates[b];
            if right.len() < 2 {
                continue;
            }
            let mut conflict = false;
            let mut combinations = Vec::new();
            for l in left {
                for r in right {
                    if l.iter().any(|&(i, c)| r.contains(&(i, 3 - c))) {
                        conflict = true;
                        continue;
                    }
                    let mut merged = l.clone();
                    merged.extend(r.iter().copied().filter(|m| !l.contains(m)));
                    if !locally_possible(g, ctx.cells, &merged) {
                        conflict = true;
                        continue;
                    }
                    combinations.push(merged);
                }
            }
            if conflict {
                if combinations.is_empty() {
                    return Err(());
                }
                if ctx.emit(&common(&combinations), &[g.circles[a], g.circles[b]])? {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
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
