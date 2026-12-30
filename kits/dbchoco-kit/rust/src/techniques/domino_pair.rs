use super::shape_list::List;
pub(super) fn matches(list: &List) -> bool {
    list.iter().all(|c| c.cells.len() == 4)
}
#[cfg(test)]
#[test]
fn recognizes_domino() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, true], &[]);
    assert!(matches(&vec![prepare(&p, vec![0, 1, 2, 3])]));
}
