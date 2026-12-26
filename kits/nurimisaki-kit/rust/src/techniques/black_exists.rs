use super::*;

pub(super) fn apply(_g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    // The board must contain at least one black cell.
    if !ctx.cells.contains(&BLACK) {
        let mut open = ctx.cells.iter().enumerate().filter(|(_, c)| **c == OPEN);
        let Some((i, _)) = open.next() else {
            return Err(());
        };
        if open.next().is_none() {
            ctx.emit(&[(i, BLACK)], &[i])?;
        }
    }
    Ok(())
}

#[test]
fn last_black() {
    let s = deduction("nurimisaki/3/1/.", &[(1, WHITE)], 4);
    assert_eq!(s.black, vec![2]);
}
