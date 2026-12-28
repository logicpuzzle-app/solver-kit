use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "clue_diagonal",
    2,
    "数字の斜め",
    "Diagonal of a clue",
    "数字の隣の 2 マスが白なら、その間の斜めのマスに三角形が入る。",
    "Two white neighbors of a clue force a triangle diagonally between them."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-3-1\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.triangles.contains(&(27, 1))));
}
