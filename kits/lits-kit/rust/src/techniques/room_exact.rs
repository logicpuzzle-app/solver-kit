use super::*;
pub(in crate::solver) fn apply(p: &Puzzle, c: &Cells) -> Result<Deduction, usize> {
    for (r, room) in p.rooms.iter().enumerate() {
        if room.iter().filter(|&&i| c[i] != Some(false)).count() == 4 {
            let mut next = c.clone();
            for &i in room {
                if c[i].is_none() {
                    next[i] = Some(true);
                }
            }
            if &next != c {
                return Ok(Some((ROOM_EXACT, next, vec![r])));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn room_exact_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "room_exact", &[0], &[]);
}
