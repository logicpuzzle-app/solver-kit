use super::*;
pub(in crate::solver) fn find(b: &Board<'_>) -> Option<Deduction> {
    for k in 0..b.blocks.len() {
        if b.numbers[k].is_none() {
            continue;
        }
        let marks = b
            .boundary(k)
            .filter(|&(_, j, e)| b.walls[e].is_none() && !b.compatible(k, j))
            .map(|(_, _, e)| (e, true))
            .collect::<Vec<_>>();
        if !marks.is_empty() {
            return Some(Deduction::new("number_differ", marks, b.blocks[k].clone()));
        }
    }
    None
}
#[cfg(test)]
#[test]
fn different_adjacent_numbers() {
    let p = super::fixtures::puzzle(2, 1, &[false, true], &[(0, 1), (1, 2)]);
    let b = Board::new(&p, &[None]).unwrap();
    assert_eq!(find(&b).unwrap().marks, vec![(0, true)]);
}
