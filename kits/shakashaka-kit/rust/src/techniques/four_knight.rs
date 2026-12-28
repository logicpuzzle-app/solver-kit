use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "four_knight",
    4,
    "4 と桂馬の黒マス",
    "Full clue and a knight's-move black cell",
    "まわりが全部三角形になる数字（4 など）と桂馬の位置の黒マスから、黒マスの隣のマスの三角形が決まる。",
    "A clue whose neighbors are all triangles (such as a 4) and a black cell a knight's move away fix the triangle beside that black cell."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if s.full() && s.black((-1, -2)) && s.empty((0, -1)) && s.empty((0, -2)) {
        s.instance(
            INFO,
            (-1, 1, -2, 1),
            &[(0, -1), (0, -2)],
            &[(0, 0), (-1, -2), (0, -1), (0, -2)],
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
        &[((0, 0), Clue::Number(4)), ((-1, -2), Clue::Unknown)],
        &[],
        &[((0, -2), 2)],
        &[],
    );
}
