use super::trial::{propagate, trial};
use super::*;
pub(super) fn extend(
    g: &Geometry,
    mut a: Cells,
    depth: u8,
    i: usize,
    work: &mut u64,
    cap: u64,
) -> Result<Cells, usize> {
    if depth > 1 {
        while *work < cap {
            match trial(g, &a, depth - 1, Some(i), work, cap)? {
                Some((n, _)) => a = propagate(g, n, work, cap)?,
                None => break,
            }
        }
    }
    Ok(a)
}
#[cfg(test)]
#[test]
fn nested_trial_marks() {
    super::assert_step(
        "lits/8/8/grf8iqnjjmogf129l0biao60",
        "nested_trial",
        &[],
        &[10],
    );
}
