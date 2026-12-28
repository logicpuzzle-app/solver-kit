use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "trial",
    6,
    "仮置き",
    "Trial",
    "候補ごとに基本の手を進め、共通する候補を残す。",
    "Keep the union of surviving branches."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-6-1\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.white.contains(&7)));
}
