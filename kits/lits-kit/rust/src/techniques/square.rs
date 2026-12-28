use super::*;
pub(in crate::solver) fn apply(p: &Puzzle, c: &Cells) -> Result<Deduction, usize> {
    for s in &p.squares {
        let b = s.iter().filter(|&&i| c[i] == Some(true)).count();
        if b == 4 {
            return Err(SQUARE);
        }
        if b == 3 {
            if let Some(&i) = s.iter().find(|&&i| c[i].is_none()) {
                let mut next = c.clone();
                set(&mut next, i, false)?;
                return Ok(Some((
                    SQUARE,
                    next,
                    s.iter().map(|&i| p.room_ids[i]).collect(),
                )));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn square_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "square", &[], &[6]);
}
