use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let Some(cuts) = super::white_cut::cuts(g, ctx.cells).map_err(|_| ())? else {
        return Ok(());
    };
    let marks: Vec<_> = (0..g.p.len())
        .filter(|&i| cuts.reached[i] == 0 && ctx.cells[i] == OPEN)
        .map(|i| (i, BLACK))
        .collect();
    ctx.emit(&marks, &[cuts.root])?;
    Ok(())
}

#[test]
fn isolated_area() {
    assert_eq!(
        deduction("nurimisaki/3/3/.", &[(1, BLACK), (4, BLACK), (7, BLACK)], 7).black,
        vec![2, 5, 8]
    );
}
