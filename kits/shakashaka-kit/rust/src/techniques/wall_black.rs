use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "wall_black",
    2,
    "壁から 1 マスの黒マス",
    "Black cell one off a wall",
    "壁との間が 1 マスの黒マスは、壁と平行な隣に三角形が入る。",
    "A black cell one cell off a wall has a triangle beside it, parallel to the wall."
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
        .any(|step| step.technique == INFO.id && step.shaded.contains(&7)));
}
