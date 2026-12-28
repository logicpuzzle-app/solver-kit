use super::*;
pub(super) fn domains<'a>(
    g: &'a Geometry,
    c: &Cells,
    work: &mut u64,
    cap: u64,
    focus: &mut Vec<usize>,
) -> Result<Option<Vec<Vec<&'a Placement>>>, usize> {
    let p = g.p;
    let mut domains = Vec::with_capacity(p.rooms.len());
    for (r, room) in p.rooms.iter().enumerate() {
        let forced: Vec<_> = room
            .iter()
            .copied()
            .filter(|&i| c[i] == Some(true))
            .collect();
        *work += g.placements[r].len() as u64;
        if *work > cap {
            return Ok(None);
        }
        let d: Vec<_> = g.placements[r]
            .iter()
            .filter(|a| {
                a.a.iter().all(|&i| c[i] != Some(false))
                    && forced.iter().all(|i| a.a.contains(i))
                    && !a
                        .squares
                        .iter()
                        .any(|sq| sq.iter().all(|&i| a.a.contains(&i) || c[i] == Some(true)))
            })
            .collect();
        if d.is_empty() {
            focus.extend(room);
            return Err(ROOM_COMMON);
        }
        domains.push(d);
    }
    Ok(Some(domains))
}
#[cfg(test)]
#[test]
fn read_room_marks() {
    super::assert_step("lits/5/5/d5p4acq4", "read_room", &[], &[6]);
}
