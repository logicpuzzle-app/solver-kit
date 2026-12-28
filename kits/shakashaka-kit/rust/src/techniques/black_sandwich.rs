use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "black_sandwich",
    4,
    "黒マス挟み",
    "Two cells between black cells",
    "黒マスや壁に挟まれた 2 マスは、両方白か、両方三角形になる。",
    "Two cells between black cells or walls are both white or both triangles."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if s.empty((0, 0)) && s.empty((1, 0)) && s.wall((-1, 0)) && s.wall((2, 0)) {
        s.instance(
            INFO,
            (-1, 2, -2, 2),
            &[(0, 0), (1, 0)],
            &[(-1, 0), (0, 0), (1, 0), (2, 0)],
            {
                let ids = s.ids(&[(0, 0), (1, 0)]);
                Ready::Sandwich(ids[0], ids[1])
            },
        )
    } else {
        None
    }
}

#[test]
fn local_shape() {
    for (m, wanted) in [(1, 1), (30, 30)] {
        verify(
            make,
            (4, 4),
            0,
            &[((-1, 0), Clue::Unknown), ((2, 0), Clue::Unknown)],
            &[((0, 0), m)],
            &[],
            &[((1, 0), 31 ^ wanted)],
        );
    }
}
