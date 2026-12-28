use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "zero",
    1,
    "0 のまわり",
    "Around a 0",
    "0 の隣を白にする。",
    "Neighbors of zero are white."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-2-2\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.white.contains(&0)));
}
