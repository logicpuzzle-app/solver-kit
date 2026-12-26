use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    for &i in &g.circles {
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
        if white > 1 || white + len == 0 {
            return Err(());
        }
        let color = if white == 1 {
            BLACK
        } else if len == 1 {
            WHITE
        } else {
            continue;
        };
        let marks = open.map(|j| (j, color));
        if ctx.emit(&marks[..len], &[i])? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn exit() {
    let step = deduction("nurimisaki/3/3/.h", &[(1, WHITE)], 0);
    assert_eq!(step.black, vec![3]);
}
