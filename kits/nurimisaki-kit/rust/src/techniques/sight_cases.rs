use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    scan(g, ctx, true)
}

pub(super) fn fast(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    scan(g, ctx, false)
}

fn scan(g: &Geometry<'_>, ctx: &mut Context<'_>, local: bool) -> Scan {
    for (&i, rays) in g.circles.iter().zip(&g.rays) {
        if !local && !matches!(g.p.clues()[i], Clue::Number(_)) {
            continue;
        }
        let ways: Vec<_> = rays
            .iter()
            .filter(|p| {
                ctx.compatible(p)
                    && (!local || super::sight_overlap::locally_possible(g, ctx.cells, p))
            })
            .collect();
        if ways.is_empty() {
            return Err(());
        }
        if ctx.emit(&common(&ways), &[i])? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn long_ray() {
    let s = deduction("nurimisaki/4/2/4", &[], 5);
    assert_eq!(s.white, vec![1, 2, 3]);
    assert_eq!(s.black, vec![4]);
}
