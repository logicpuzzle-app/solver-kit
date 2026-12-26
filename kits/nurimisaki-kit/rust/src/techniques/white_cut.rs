use super::*;

// Tarjan low links, counting fixed white cells on the two sides of a cut.
// The iterative DFS also works on long thin boards without deep recursion.
pub(super) struct Cuts {
    pub root: usize,
    pub required: Vec<bool>,
    pub separators: Vec<bool>,
}

pub(super) fn cuts(g: &Geometry<'_>, cells: &[u8]) -> Result<Option<Cuts>, ()> {
    let Some(root) = cells.iter().position(|&c| c == WHITE) else {
        return Ok(None);
    };
    let total = cells.iter().filter(|&&c| c == WHITE).count();
    let n = g.p.len();
    let mut order = vec![0; n];
    let mut low = vec![0; n];
    let mut whites = vec![0; n];
    let mut stack = vec![(root, 0)];
    let mut time = 1;
    order[root] = time;
    low[root] = time;
    whites[root] = 1;
    let mut required = vec![false; n];
    let mut separators = vec![false; n];
    while let Some((i, dir)) = stack.last_mut() {
        let i = *i;
        if *dir < 4 {
            let d = *dir;
            *dir += 1;
            let Some(j) = g.neighbours[i][d] else {
                continue;
            };
            if cells[j] == BLACK {
                continue;
            }
            if order[j] == 0 {
                time += 1;
                order[j] = time;
                low[j] = time;
                whites[j] = usize::from(cells[j] == WHITE);
                stack.push((j, 0));
            } else {
                low[i] = low[i].min(order[j]);
            }
        } else {
            stack.pop();
            if let Some(&(parent, _)) = stack.last() {
                whites[parent] += whites[i];
                low[parent] = low[parent].min(low[i]);
                if low[i] >= order[parent] {
                    separators[parent] = true;
                    if whites[i] > 0 && whites[i] < total {
                        required[parent] = true;
                    }
                }
            }
        }
    }
    if whites[root] != total {
        return Err(());
    }
    Ok(Some(Cuts {
        root,
        required,
        separators,
    }))
}

pub(super) fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    let Some(cuts) = cuts(g, ctx.cells)? else {
        return Ok(());
    };
    for (i, &is_cut) in cuts.required.iter().enumerate() {
        if is_cut && ctx.cells[i] == OPEN && ctx.emit(&[(i, WHITE)], &[cuts.root, i])? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn bridge() {
    assert_eq!(
        deduction(
            "nurimisaki/3/3/.g.",
            &[(4, BLACK), (7, BLACK), (3, BLACK), (5, BLACK)],
            8
        )
        .white,
        vec![1]
    );
}
