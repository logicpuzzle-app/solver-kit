use super::*;
pub(in crate::solver) fn apply(p: &Puzzle, c: &Cells) -> Result<Deduction, usize> {
    for (r, room) in p.rooms.iter().enumerate() {
        let Some(&start) = room.iter().find(|&&i| c[i] == Some(true)) else {
            continue;
        };
        let mut dist = vec![usize::MAX; p.len()];
        dist[start] = 0;
        let mut queue = vec![start];
        let mut k = 0;
        while k < queue.len() {
            let i = queue[k];
            k += 1;
            if dist[i] == 3 {
                continue;
            }
            for &j in &p.room_adj[i] {
                if p.room_ids[j] == r && c[j] != Some(false) && dist[j] == usize::MAX {
                    dist[j] = dist[i] + 1;
                    queue.push(j);
                }
            }
        }
        let mut next = c.clone();
        for &i in room {
            if dist[i] == usize::MAX {
                set(&mut next, i, false)?;
            }
        }
        if &next != c {
            return Ok(Some((REACH, next, vec![r])));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn reach_marks() {
    super::assert_step("lits/5/5/d5p4acq4", "reach", &[], &[4]);
}
