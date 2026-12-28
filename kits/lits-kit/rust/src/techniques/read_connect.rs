use super::*;
pub(super) fn validate(p: &Puzzle, c: &Cells, focus: &mut Vec<usize>) -> Result<(), usize> {
    if !connected(p, c, None) {
        focus.extend(0..p.len());
        return Err(BLACK_CUT);
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn read_connect_marks() {
    super::assert_step("lits/5/5/3qroal8a", "read_connect", &[], &[7]);
}
