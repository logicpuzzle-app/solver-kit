use super::*;
pub(in crate::solver) fn find(b: &Board<'_>) -> Option<Deduction> {
    for k in 0..b.blocks.len() {
        let Some(n) = b.numbers[k] else { continue };
        if b.counts[k] == [n, n] {
            continue;
        }
        let marks: Vec<_> = b
            .boundary(k)
            .filter(|&(_, j, e)| {
                b.walls[e].is_none()
                    && (0..2).any(|color| b.counts[k][color] + b.counts[b.ids[j]][color] > n)
            })
            .map(|(_, _, e)| (e, true))
            .collect();
        if !marks.is_empty() {
            return Some(Deduction::new("color_full", marks, b.blocks[k].clone()));
        }
    }
    None
}
#[cfg(test)]
#[test]
fn full_tile_cannot_grow() {
    let p = super::fixtures::puzzle(4, 1, &[false, false, true, true], &[(0, 1)]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    assert_eq!(find(&b).unwrap().marks, vec![(0, true)]);
}
