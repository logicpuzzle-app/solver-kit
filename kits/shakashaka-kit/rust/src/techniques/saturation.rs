use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "saturation",
    1,
    "数字の飽和",
    "Saturation",
    "数字に必要な三角形の数から候補を絞る。",
    "Match the clue count."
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
        .any(|step| step.technique == INFO.id && step.white.contains(&2)));
}
