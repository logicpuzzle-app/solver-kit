use super::*;

// If closing an entrance leaves a 2×2 completely outside the known white
// area's reach, that entrance must stay open.
pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let Some(cuts) = super::white_cut::cuts(g, ctx.cells).map_err(|_| ())? else {
        return Ok(());
    };
    let root = cuts.root;
    let mut seen = vec![0usize; g.p.len()];
    let mut stack = Vec::new();
    for (i, &separator) in cuts.separators.iter().enumerate() {
        if !separator || ctx.cells[i] != OPEN {
            continue;
        }
        let stamp = i + 1;
        seen[root] = stamp;
        stack.push(root);
        while let Some(j) = stack.pop() {
            for k in g.neighbours[j].into_iter().flatten() {
                if k != i && seen[k] != stamp && ctx.cells[k] != BLACK {
                    seen[k] = stamp;
                    // A circle is a dead end: the search reaches it but does not pass.
                    if g.p.clues()[k] == Clue::None {
                        stack.push(k);
                    }
                }
            }
        }
        if let Some(square) = g
            .squares
            .iter()
            .find(|s| s.iter().all(|&j| seen[j] != stamp))
        {
            let mut focus = square.to_vec();
            focus.push(i);
            if ctx.emit(&[(i, WHITE)], &focus)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

#[test]
fn blocked_pocket() {
    let s = deduction("nurimisaki/5/3/.", &[(2, BLACK), (12, BLACK)], 9);
    assert_eq!(s.white, vec![6]);
}
