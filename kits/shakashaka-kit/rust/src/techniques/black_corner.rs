use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "black_corner",
    2,
    "黒マスの角",
    "Corner of a black cell",
    "黒マスの角で、白地が直角か直線になるように決める。",
    "At a black cell corner, the white area must form a right angle or straight edge."
);

pub(super) fn display(p: &Puzzle, r: &Rule, a: &[u8], b: &[u8]) -> TechniqueInfo {
    let black = *r
        .focus
        .iter()
        .find(|&&i| p.clues()[i] != Clue::None)
        .unwrap();
    let adjacent = p.neighbors(black);
    let sides: Vec<_> = r
        .cells
        .iter()
        .copied()
        .filter(|i| adjacent.contains(&Some(*i)))
        .collect();
    let diagonal = *r.cells.iter().find(|i| !sides.contains(i)).unwrap();
    if sides.iter().all(|&i| a[i] == 1) && a[diagonal] != b[diagonal] {
        return match p.clues()[black] {
            Clue::Number(0) => zero_diagonal::INFO,
            Clue::Number(_) => clue_diagonal::INFO,
            _ => black_diagonal::INFO,
        };
    }
    for (side, other) in [(sides[0], sides[1]), (sides[1], sides[0])] {
        if a[side] != 1 || a[other] & 1 == 0 || b[other] & 1 != 0 {
            continue;
        }
        let direction = adjacent.iter().position(|&i| i == Some(side)).unwrap();
        if p.neighbors(side)[direction].is_none_or(|i| p.clues()[i] != Clue::None) {
            return wall_black::INFO;
        }
    }
    INFO
}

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
        .any(|step| step.technique == INFO.id && step.white.contains(&21)));
}
