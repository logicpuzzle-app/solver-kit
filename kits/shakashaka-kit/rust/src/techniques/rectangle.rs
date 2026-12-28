use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "rectangle",
    2,
    "長方形の角",
    "Rectangle corners",
    "格子点で白い角を直角または直線にする。",
    "White sectors must form right or straight angles."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-2-1\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.triangles.contains(&(10, 4))));
}
