use super::*;
pub(in crate::solver) fn apply(p: &Puzzle, c: &Cells) -> Result<Deduction, usize> {
    for (r, room) in p.rooms.iter().enumerate() {
        let b = room.iter().filter(|&&i| c[i] == Some(true)).count();
        let avail = room.iter().filter(|&&i| c[i] != Some(false)).count();
        if b > 4 || avail < 4 {
            return Err(ROOM_FULL);
        }
        if b == 4 {
            let mut next = c.clone();
            for &i in room {
                if c[i].is_none() {
                    next[i] = Some(false);
                }
            }
            if &next != c {
                return Ok(Some((ROOM_FULL, next, vec![r])));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn room_full_marks() {
    super::assert_step("lits/5/5/5mhga6hu", "room_full", &[], &[17]);
}
