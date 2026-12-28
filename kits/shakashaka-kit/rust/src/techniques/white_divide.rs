use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "white_divide",
    2,
    "白マスの分断",
    "White separation",
    "白マスが作る角を長方形に保つため間に三角形を置く。",
    "Place a triangle to separate white cells at a rectangle corner."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-4-2\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.shaded.contains(&33)));
}

pub(super) fn applies(r: &Rule, a: &[u8], b: &[u8]) -> bool {
    r.cells.iter().filter(|&&i| a[i] == 1).count() >= 2
        && r.cells.iter().any(|&i| a[i] & 1 != 0 && b[i] & 1 == 0)
        && !r.cells.iter().any(|&i| a[i] != 1 && b[i] == 1)
}
