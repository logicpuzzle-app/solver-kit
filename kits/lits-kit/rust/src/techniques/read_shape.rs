use super::*;
pub(super) fn filter<'a>(
    p: &Puzzle,
    c: &Cells,
    r: usize,
    domains: &[Vec<&'a Placement>],
    focus: &mut Vec<usize>,
) -> Result<Vec<&'a Placement>, usize> {
    let room = &p.rooms[r];
    let d: Vec<_> = domains[r]
        .iter()
        .copied()
        .filter(|a| {
            !a.exit.iter().any(|&i| {
                c[i] == Some(true) && domains[p.room_ids[i]].iter().all(|b| a.shape == b.shape)
            })
        })
        .collect();
    if d.is_empty() {
        focus.extend(room);
        focus.extend(
            domains[r]
                .iter()
                .flat_map(|a| a.exit.iter().copied())
                .filter(|&i| c[i] == Some(true)),
        );
        return Err(SAME_SHAPE);
    }
    Ok(d)
}
#[cfg(test)]
#[test]
fn read_shape_marks() {
    super::assert_step("lits/6/6/9qqvrch0148m", "read_shape", &[], &[14]);
}
