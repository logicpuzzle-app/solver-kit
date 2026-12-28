use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "zero_diagonal",
    2,
    "0 の斜め",
    "Diagonal of a zero",
    "0 の隣は白なので、斜めのマスには直角が 0 を向いた三角形が入る。",
    "White neighbors of a zero force a diagonal triangle with its right angle toward the zero."
);

#[test]
fn determines_four_diagonals() {
    let mut clues = vec![Clue::None; 81];
    clues[40] = Clue::Number(0);
    let puzzle = Puzzle::new(9, 9, clues).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    for expected in [(30, 3), (32, 4), (48, 2), (50, 1)] {
        assert!(
            solved
                .steps
                .iter()
                .any(|step| step.technique == INFO.id && step.triangles.contains(&expected)),
            "{expected:?}"
        );
    }
}
