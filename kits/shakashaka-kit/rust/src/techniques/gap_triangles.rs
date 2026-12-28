use super::{window::*, *};
pub(super) const INFO: TechniqueInfo = technique!(
    "gap_triangles",
    4,
    "1 マス空きの三角形",
    "Triangles one cell apart",
    "三角形から 1 マス空けた先には、向かい合って 90° 回った向きの三角形は置けない。",
    "Two cells away from a triangle, the facing orientation rotated by 90 degrees is impossible."
);
pub(super) fn make(s: &Shape<'_>) -> Option<Instance> {
    if s.empty((0, 0)) && s.empty((1, 0)) && s.empty((2, 0)) {
        s.instance(
            INFO,
            (0, 2, -1, 1),
            &[(1, 0), (2, 0)],
            &[(0, 0), (1, 0), (2, 0)],
            Ready::Gap(
                s.i,
                s.index((2, 0)).unwrap(),
                s.triangle((-1, -1)) | s.triangle((-1, 1)),
            ),
        )
    } else {
        None
    }
}

#[test]
fn local_shape() {
    for (m, excluded) in [(2, 4), (16, 8)] {
        let b = verify(
            make,
            (4, 4),
            0,
            &[],
            &[((0, 0), m)],
            &[],
            &[((2, 0), excluded)],
        );
        if m == 2 {
            assert_eq!(b[42] & 18, 18);
        }
    }
}

#[test]
fn symmetric_shape() {
    let p = Puzzle::new(9, 9, vec![Clue::None; 81]).unwrap();
    for rotation in 0..8 {
        let shape = Shape {
            p: &p,
            i: 40,
            rotation,
        };
        let m = shape.triangle((-1, -1));
        let excluded = shape.triangle((1, -1));
        verify(
            make,
            (4, 4),
            rotation,
            &[],
            &[((0, 0), m)],
            &[],
            &[((2, 0), excluded)],
        );
    }
}
