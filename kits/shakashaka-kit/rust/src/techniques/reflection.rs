use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "reflection",
    1,
    "三角形の反射",
    "Reflection",
    "確定した三角形の斜辺を直線または直角で続ける。",
    "Continue a fixed triangle along a straight edge or right angle."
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
        .any(|step| step.technique == INFO.id && step.white.contains(&18)));
}

pub(super) fn applies(r: &Rule, a: &[u8]) -> bool {
    r.kind >= 2 && r.cells.iter().any(|&i| a[i] != 1 && a[i].count_ones() == 1)
}
