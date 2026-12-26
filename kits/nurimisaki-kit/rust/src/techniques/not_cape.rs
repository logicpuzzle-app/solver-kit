use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let whites = ctx.cells.iter().filter(|&&c| c == WHITE).count();
    for i in 0..g.p.len() {
        if g.p.clues()[i] != Clue::None || ctx.cells[i] == BLACK {
            continue;
        }
        let mut white = 0;
        let mut open = [0; 4];
        let mut len = 0;
        for j in g.neighbours[i].into_iter().flatten() {
            match ctx.cells[j] {
                WHITE => white += 1,
                OPEN => {
                    open[len] = j;
                    len += 1;
                }
                _ => {}
            }
        }
        // With no circles a lone white cell (degree zero) is legal.
        let must_connect = !g.circles.is_empty() || whites > usize::from(ctx.cells[i] == WHITE);
        let possible = white + len;
        if ctx.cells[i] == WHITE {
            if must_connect && possible < 2 || white == 1 && len == 0 {
                return Err(());
            }
            let color = if (must_connect || white == 1) && possible == 2 {
                WHITE
            } else if !must_connect && white == 0 && possible == 1 {
                BLACK
            } else {
                continue;
            };
            let marks = open.map(|j| (j, color));
            if ctx.emit(&marks[..len], &[i])? {
                return Ok(());
            }
        } else if (must_connect && possible < 2 || white == 1 && len == 0)
            && ctx.emit(&[(i, BLACK)], &[i])?
        {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn no_dead_end() {
    assert_eq!(
        deduction(
            "nurimisaki/4/4/.",
            &[(5, WHITE), (1, BLACK), (4, BLACK), (2, WHITE), (8, WHITE)],
            2
        )
        .white,
        vec![3, 6]
    );
}
