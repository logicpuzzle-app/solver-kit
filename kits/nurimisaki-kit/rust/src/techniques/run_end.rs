use super::*;

// Add the turn at the end of each numbered ray, even before its direction
// is known. The predecessor is white and the forward cell cannot be white.
pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    for (&i, rays) in g.circles.iter().zip(&g.rays) {
        if !matches!(g.p.clues()[i], Clue::Number(_)) {
            continue;
        }
        let mut ways = Vec::new();
        for mut way in rays.iter().filter(|p| ctx.compatible(p)).cloned() {
            let mut whites = way.iter().filter(|m| m.1 == WHITE).map(|m| m.0);
            let first = whites.next().unwrap();
            let end = whites.next_back().unwrap_or(first);
            if g.p.clues()[end] == Clue::None {
                let dir = g.neighbours[i]
                    .iter()
                    .position(|&j| j == Some(first))
                    .unwrap();
                let sides: Vec<_> = [(dir + 1) % 4, (dir + 3) % 4]
                    .into_iter()
                    .filter_map(|d| g.neighbours[end][d])
                    .filter(|&j| ctx.cells[j] != BLACK && !way.contains(&(j, BLACK)))
                    .collect();
                if sides.is_empty() {
                    continue;
                }
                if sides.len() == 1 {
                    way.push((sides[0], WHITE));
                }
            }
            ways.push(way);
        }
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
fn must_turn() {
    assert_eq!(
        deduction("nurimisaki/4/3/3", &[(4, BLACK)], 6).white,
        vec![1, 2, 6]
    );
}
