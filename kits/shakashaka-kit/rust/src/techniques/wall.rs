use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "wall",
    1,
    "壁沿い・隅",
    "Wall and corner",
    "壁に接する白い角が直角または直線になるようにする。",
    "White corners at walls must be straight or right angles."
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
        .any(|step| step.technique == INFO.id && step.white.contains(&0)));
}
