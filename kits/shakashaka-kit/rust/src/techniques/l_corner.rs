use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "l_corner",
    3,
    "L 字禁",
    "No L at a corner",
    "壁の角から斜め 1 マスのマスには、直角が角を向いた三角形は置けない（白地が L 字になる）。",
    "Diagonally one cell from a wall corner, a triangle with its right angle toward the corner is impossible (the white area would be L-shaped)."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if s.empty((0, 0))
        && s.wall((-1, 0))
        && s.wall((0, -1))
        && s.empty((1, 0))
        && s.empty((0, 1))
        && s.empty((1, 1))
    {
        s.instance(
            INFO,
            (0, 2, 0, 2),
            &[(1, 1)],
            &[(0, 0), (-1, 0), (0, -1), (1, 0), (0, 1), (1, 1)],
            Ready::Always,
        )
    } else {
        None
    }
}

#[test]
fn local_shape() {
    verify(make, (0, 0), 0, &[], &[], &[((1, 1), 29)], &[]);
}
