use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "corner_read",
    4,
    "長方形の矛盾",
    "Corner contradiction",
    "仮定から長方形の角が成立しなくなる向きを除く。",
    "Remove a state contradicting a corner."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-4-5\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.triangles.contains(&(8, 2))));
}
