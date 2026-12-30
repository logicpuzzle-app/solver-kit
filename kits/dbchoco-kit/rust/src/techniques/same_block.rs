use super::*;
pub(in crate::solver) fn find(b: &Board<'_>) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        let mut marks = Vec::new();
        for &a in &b.blocks[k] {
            for &(c, e) in &b.p.adjacent[a] {
                if a < c && b.ids[c] == k {
                    match b.walls[e] {
                        Some(true) => return Err(Conflict::Deadend),
                        None => marks.push((e, false)),
                        _ => {}
                    }
                }
            }
        }
        marks.extend(b.boundary(k).filter_map(|(_, j, e)| {
            (b.walls[e].is_none() && b.separated[k].binary_search(&b.ids[j]).is_ok())
                .then_some((e, true))
        }));
        if !marks.is_empty() {
            return Ok(Some(Deduction::new(
                "same_block",
                marks,
                b.blocks[k].clone(),
            )));
        }
    }
    for vertex in &b.p.vertices {
        let walls = vertex.iter().filter(|&&e| b.walls[e] == Some(true)).count();
        let unknown: Vec<_> = vertex
            .iter()
            .copied()
            .filter(|&e| b.walls[e].is_none())
            .collect();
        if unknown.is_empty() && walls == 1 {
            return Err(Conflict::Deadend);
        }
        if unknown.len() == 1 && walls <= 1 {
            let focus = vertex
                .iter()
                .flat_map(|&e| {
                    let (a, c) = b.p.edges()[e];
                    [a, c]
                })
                .collect();
            return Ok(Some(Deduction::new(
                "same_block",
                vec![(unknown[0], walls == 1)],
                focus,
            )));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn extend_wall() {
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[Some(true), Some(false), Some(false), None]).unwrap();
    assert_eq!(find(&b).unwrap().unwrap().marks, vec![(3, true)]);
}
