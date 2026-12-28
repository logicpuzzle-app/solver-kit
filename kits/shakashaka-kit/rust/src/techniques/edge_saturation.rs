use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "edge_saturation",
    1,
    "隅の2・辺の3",
    "Corner two and edge three",
    "盤面の隅の2または辺の3の全ての隣に三角形を置く。",
    "Place triangles in all neighbors of a corner two or an edge three."
);

pub(super) fn applies(p: &Puzzle, r: &Rule) -> bool {
    if r.kind != 1 {
        return false;
    }
    let i = r.focus[0];
    let (x, y) = (i % p.w(), i / p.w());
    let horizontal_edge = x == 0 || x + 1 == p.w();
    let vertical_edge = y == 0 || y + 1 == p.h();
    let edges = u8::from(horizontal_edge) + u8::from(vertical_edge);
    matches!(
        (edges, p.clues()[i]),
        (2, Clue::Number(2)) | (1, Clue::Number(3))
    )
}

#[test]
fn determines_both_neighbors() {
    let p = crate::puzzlink::parse("shakashaka/3/3/2").unwrap();
    let solved = solve(&p, &Limits::default());
    let step = solved
        .steps
        .iter()
        .find(|s| s.technique == INFO.id)
        .unwrap();
    assert_eq!(step.triangles, vec![(1, 1), (3, 1)]);
}
