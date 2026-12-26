use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    for &i in &g.circles {
        let Clue::Number(n) = g.p.clues()[i] else {
            continue;
        };
        if n < 2 {
            return Err(());
        }
        let Some(dir) = g.neighbours[i]
            .iter()
            .position(|j| j.is_some_and(|j| ctx.cells[j] == WHITE))
        else {
            continue;
        };
        let mut marks = Vec::new();
        let mut end = i;
        for _ in 1..n {
            end = g.neighbours[end][dir].ok_or(())?;
            match ctx.cells[end] {
                OPEN => marks.push((end, WHITE)),
                WHITE => {}
                _ => return Err(()),
            }
        }
        if let Some(j) = g.neighbours[end][dir] {
            match ctx.cells[j] {
                OPEN => marks.push((j, BLACK)),
                BLACK => {}
                _ => return Err(()),
            }
        }
        if ctx.emit(&marks, &[i])? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn known_exit() {
    let s = deduction("nurimisaki/5/2/3", &[(1, WHITE)], 3);
    assert_eq!(s.white, vec![2]);
    assert_eq!(s.black, vec![3]);
}
