use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "wall_clue",
    3,
    "壁から 1 マスの数字",
    "Clue one off a wall",
    "壁との間が 1 マスの数字は、壁と平行な両隣に三角形が入り、残りの隣は数字で決まる。",
    "A clue one cell off a wall has triangles on both sides parallel to the wall; the clue then fixes its remaining neighbor."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if matches!(s.clue(), Clue::Number(_)) && s.empty((0, -1)) && s.wall((0, -2)) {
        s.instance(
            INFO,
            (-1, 1, -1, 1),
            &[(-1, 0), (1, 0), (0, 1)],
            &[(0, 0), (0, -1), (0, -2)],
            Ready::Always,
        )
    } else {
        None
    }
}

#[test]
fn local_shape() {
    for (n, m) in [(2, 1), (3, 6)] {
        verify(
            make,
            (4, 1),
            0,
            &[((0, 0), Clue::Number(n))],
            &[],
            &[((-1, 0), 12), ((1, 0), 18), ((0, 1), m)],
            &[],
        );
    }
}
