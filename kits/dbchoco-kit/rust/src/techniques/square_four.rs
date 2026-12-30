use super::{shape_list::List, Puzzle};
pub(super) fn matches(_p: &Puzzle, list: &List) -> bool {
    list.iter()
        .all(|c| crate::polyomino::name_id(&c.shape) == Some("O4"))
}
#[cfg(test)]
#[test]
fn recognizes_square() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, true, true, false, false, true, true],
        &[],
    );
    assert!(matches(&p, &vec![prepare(&p, (0..8).collect())]));
}

#[cfg(test)]
#[test]
fn shared_edges_of_named_shape() {
    use super::{shape_list, Board};
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, true, true, false, false, true, true],
        &[(0, 4)],
    );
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
    assert_eq!(d.id, "square_four");
    assert_eq!(d.marks.len(), p.edge_count());
    assert!(d.marks.iter().all(|&(_, wall)| !wall));
}
