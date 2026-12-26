use super::*;

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    for s in &g.squares {
        let mut counts = [0; 3];
        for &i in s {
            counts[ctx.cells[i] as usize] += 1;
        }
        if counts[1] == 4 || counts[2] == 4 {
            return Err(());
        }
        if counts[0] == 1 && (counts[1] == 3 || counts[2] == 3) {
            let i = *s.iter().find(|&&j| ctx.cells[j] == OPEN).unwrap();
            let color = if counts[1] == 3 { BLACK } else { WHITE };
            if ctx.emit(&[(i, color)], s)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

#[test]
fn three() {
    assert_eq!(
        deduction("nurimisaki/2/2/", &[(0, BLACK), (1, BLACK), (2, BLACK)], 1).white,
        vec![3]
    );
}
