use super::*;
pub(in crate::solver) fn find(b: &Board<'_>) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        if !b.incomplete(k) {
            continue;
        }
        let exits: Vec<_> = b
            .boundary(k)
            .filter(|&(_, _, e)| b.walls[e].is_none())
            .collect();
        if exits.is_empty() {
            return Err(if b.numbers[k].is_some() {
                Conflict::Number
            } else if b.counts[k].contains(&0) {
                Conflict::Partner
            } else {
                Conflict::Size
            });
        }
        if exits.len() == 1 {
            return Ok(Some(Deduction::new(
                "one_exit",
                vec![(exits[0].2, false)],
                b.blocks[k].clone(),
            )));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn only_exit() {
    let p = super::fixtures::puzzle(2, 1, &[false, true], &[]);
    let b = Board::new(&p, &[None]).unwrap();
    assert_eq!(find(&b).unwrap().unwrap().marks, vec![(0, false)]);
}
