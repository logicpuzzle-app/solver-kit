use super::*;

// Test the colourings of a small rectangle against the squares and neighbour
// counts touching it. Unassigned cells outside the rectangle remain free.
pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let (w, h) = (g.p.w(), g.p.h());
    let mut rectangle = 0;
    for (width, height) in [(3, 2), (2, 3), (3, 3), (4, 3), (3, 4), (4, 4)] {
        if w < width || h < height {
            continue;
        }
        for y in 0..=h - height {
            for x in 0..=w - width {
                let slot = rectangle;
                rectangle += 1;
                let focus: Vec<_> = (y..y + height)
                    .flat_map(|b| (x..x + width).map(move |a| b * w + a))
                    .collect();
                let open: Vec<_> = focus
                    .iter()
                    .copied()
                    .filter(|&i| ctx.cells[i] == OPEN)
                    .collect();
                if open.len() < 2 || open.len() > 9 || open.len() == focus.len() {
                    continue;
                }
                let mut touched = focus.clone();
                for &i in &focus {
                    touched.extend(g.neighbours[i].into_iter().flatten());
                }
                touched.sort_unstable();
                touched.dedup();
                let squares: Vec<_> = (y.saturating_sub(1)..(y + height).min(h - 1))
                    .flat_map(|b| {
                        (x.saturating_sub(1)..(x + width).min(w - 1)).map(move |a| {
                            let i = b * w + a;
                            [i, i + 1, i + w, i + w + 1]
                        })
                    })
                    .collect();
                let mut affected: Vec<_> = open
                    .iter()
                    .flat_map(|&i| g.rays_at[i].iter().copied())
                    .collect();
                affected.sort_unstable();
                affected.dedup();
                let stamp = if let Some(cache) = ctx.cache.as_deref_mut() {
                    let mut stamp = 0;
                    // Exit checks read up to two orthogonal steps outside the rectangle.
                    for &i in &touched {
                        for j in std::iter::once(i).chain(g.neighbours[i].into_iter().flatten()) {
                            stamp = stamp.max(cache.changed_at[j]);
                        }
                    }
                    // Compatibility of a ray also depends on its distant cells.
                    for &a in &affected {
                        for &(i, _) in g.rays[a].iter().flatten() {
                            stamp = stamp.max(cache.changed_at[i]);
                        }
                    }
                    if cache.rectangle_miss.len() <= slot {
                        cache.rectangle_miss.resize(slot + 1, 0);
                    }
                    if cache.rectangle_miss[slot] == stamp {
                        continue;
                    }
                    stamp
                } else {
                    0
                };
                let rays: Vec<_> = affected
                    .into_iter()
                    .map(|a| g.rays[a].iter().filter(|r| ctx.compatible(r)).collect())
                    .collect();
                let colors = enumerate(g, ctx.cells, &open, &touched, &squares, &rays)?;
                let marks: Vec<_> = open
                    .iter()
                    .zip(colors)
                    .filter_map(|(&i, c)| (c != OPEN).then_some((i, c)))
                    .collect();
                if ctx.emit(&marks, &focus)? {
                    return Ok(());
                }
                if let Some(cache) = ctx.cache.as_deref_mut() {
                    cache.rectangle_miss[slot] = stamp;
                }
            }
        }
    }
    Ok(())
}

fn enumerate(
    g: &Geometry<'_>,
    cells: &mut [u8],
    open: &[usize],
    touched: &[usize],
    squares: &[[usize; 4]],
    rays: &[Vec<&Pattern>],
) -> Result<Vec<u8>, ()> {
    let mut common = vec![OPEN; open.len()];
    let mut found = false;
    for mask in 0..1usize << open.len() {
        for (k, &i) in open.iter().enumerate() {
            cells[i] = if mask & (1 << k) == 0 { WHITE } else { BLACK };
        }
        if squares
            .iter()
            .any(|s| cells[s[0]] != OPEN && s.iter().all(|&i| cells[i] == cells[s[0]]))
        {
            continue;
        }
        if touched.iter().any(|&i| {
            if cells[i] != WHITE {
                return false;
            }
            let mut white = 0;
            let mut potential = 0;
            for j in g.neighbours[i].into_iter().flatten() {
                white += usize::from(cells[j] == WHITE);
                potential += usize::from(cells[j] != BLACK);
            }
            if g.p.clues()[i] != Clue::None {
                white > 1 || potential == 0
            } else {
                white == 1 && potential == 1 || (!g.circles.is_empty() && potential < 2)
            }
        }) {
            continue;
        }
        if rays
            .iter()
            .any(|rays| !rays.iter().any(|r| compatible(cells, r)))
        {
            continue;
        }
        for (k, &i) in open.iter().enumerate() {
            if !found {
                common[k] = cells[i];
            } else if common[k] != cells[i] {
                common[k] = OPEN;
            }
        }
        found = true;
        if common.iter().all(|&c| c == OPEN) {
            break;
        }
    }
    for &i in open {
        cells[i] = OPEN;
    }
    if found {
        Ok(common)
    } else {
        Err(())
    }
}

#[test]
fn local_rectangle() {
    let s = deduction(
        "nurimisaki/3/3/.",
        &[(1, BLACK), (4, WHITE), (7, BLACK)],
        18,
    );
    assert!(s.white.contains(&3));
}
