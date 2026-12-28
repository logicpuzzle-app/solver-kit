use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "one_corner",
    3,
    "1 と長方形の角",
    "One and rectangle corner",
    "1 の斜めに接する角と数字を同時に満たすように隣の状態を決める。",
    "Match the clue one and the diagonally adjacent rectangle corner."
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
        .any(|step| step.technique == INFO.id && step.shaded.contains(&18)));
}

pub(super) fn applies(p: &Puzzle, r: &Rule) -> bool {
    p.clues()[r.focus[0]] == Clue::Number(1)
}
