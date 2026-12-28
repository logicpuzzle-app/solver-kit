use super::*;
pub(super) fn apply(
    p: &Puzzle,
    c: &Cells,
    next: &mut Cells,
    focus: &mut Vec<usize>,
    chain: &mut Vec<(usize, bool)>,
) -> Result<(), usize> {
    for sq in &p.squares {
        let blacks = sq.iter().filter(|&&i| c[i] == Some(true)).count();
        if blacks == 4 {
            focus.extend(sq);
            return Err(SQUARE);
        }
        if blacks == 3 {
            if let Some(&i) = sq.iter().find(|&&i| c[i].is_none()) {
                if next[i].is_none() {
                    chain.push((i, false));
                }
                next[i] = Some(false);
                focus.extend(sq);
            }
        }
    }
    Ok(())
}
pub(super) fn validate(p: &Puzzle, next: &Cells, focus: &mut Vec<usize>) -> Result<(), usize> {
    for sq in &p.squares {
        if sq.iter().all(|&i| next[i] == Some(true)) {
            focus.extend(sq);
            return Err(SQUARE);
        }
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn read_square_marks() {
    super::assert_step("lits/6/6/5d5sb44c5paa", "read_square", &[], &[7]);
}
