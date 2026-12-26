use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let Some(root) = ctx.cells.iter().position(|&c| c == WHITE) else {
        return Ok(());
    };
    let mut seen = vec![false; g.p.len()];
    let mut stack = vec![root];
    seen[root] = true;
    while let Some(i) = stack.pop() {
        for j in g.neighbours[i].into_iter().flatten() {
            if !seen[j] && ctx.cells[j] != BLACK {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    let mut marks = Vec::new();
    for (i, &s) in seen.iter().enumerate() {
        if !s {
            match ctx.cells[i] {
                WHITE => return Err(()),
                OPEN => marks.push((i, BLACK)),
                _ => {}
            }
        }
    }
    ctx.emit(&marks, &[root])?;
    Ok(())
}

#[test]
fn isolated_area() {
    assert_eq!(
        deduction("nurimisaki/3/3/.", &[(1, BLACK), (4, BLACK), (7, BLACK)], 7).black,
        vec![2, 5, 8]
    );
}
