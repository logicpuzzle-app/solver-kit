use super::{shape_list::List, Puzzle};
pub(super) fn matches(_p: &Puzzle, list: &List) -> bool {
    list.iter()
        .all(|c| crate::polyomino::name_id(&c.shape) == Some("I3"))
}
#[cfg(test)]
#[test]
fn recognizes_line() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(3, 2, &[false, false, false, true, true, true], &[]);
    assert!(matches(&p, &vec![prepare(&p, (0..6).collect())]));
}

#[cfg(test)]
#[test]
fn shared_edges_of_named_shape() {
    use super::{shape_list, Board};
    let p = super::fixtures::puzzle(3, 2, &[false, false, false, true, true, true], &[(0, 3)]);
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let d = shape_list::find(
        &b,
        &mut super::fixtures::budget(),
        &mut shape_list::Cache::new(&p),
        true,
        5,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "straight_three");
    assert_eq!(d.marks.len(), p.edge_count());
    assert!(d.marks.iter().all(|&(_, wall)| !wall));
}
