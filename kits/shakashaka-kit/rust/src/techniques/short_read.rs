use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "short_read",
    5,
    "短い読み",
    "Short read",
    "基本の手を数回進めると矛盾する向きを除く。",
    "Reject states after a few deductions."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-5-1\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.triangles.contains(&(40, 1))));
}
