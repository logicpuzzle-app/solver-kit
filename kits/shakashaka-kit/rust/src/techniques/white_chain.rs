use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "white_chain",
    2,
    "白マスの連鎖",
    "White chain",
    "確定した白マスに続く白地の角が長方形になるように候補を絞る。",
    "Extend or separate a fixed white square at a rectangle corner."
);

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-2-3\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.white.contains(&39)));
}

pub(super) fn applies(r: &Rule, a: &[u8]) -> bool {
    r.kind == 3 && r.cells.iter().any(|&i| a[i] == 1)
}
