use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "one_knight",
    4,
    "1 と桂馬の黒マス",
    "One and a knight's-move black cell",
    "1 の桂馬の位置に黒マスがあると、1 の隣のうち黒マスから遠い 2 マスが白になる。",
    "With a black cell a knight's move from a 1, the two neighbors of the 1 farther from it are white."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if s.clue() == Clue::Number(1) && s.black((1, -2)) {
        s.instance(
            INFO,
            (-1, 1, -2, 1),
            CARDINAL,
            &[(0, 0), (1, -2)],
            Ready::Always,
        )
    } else {
        None
    }
}

#[test]
fn local_shape() {
    verify(
        make,
        (4, 4),
        0,
        &[((0, 0), Clue::Number(1)), ((1, -2), Clue::Unknown)],
        &[],
        &[((-1, 0), 1), ((0, 1), 1)],
        &[],
    );
}
