use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "clue_corner",
    3,
    "数字のまわり",
    "Clue and corner",
    "数字と隣の長方形の角を同時に満たせない向きを除く。",
    "Match a clue and its adjacent rectangle corner together."
);

/// The two cells next to a numbered corner must satisfy the number and
/// the vertex simultaneously. Test only those two cells, keeping the
/// supported states of both constraints.
pub(in crate::solver) fn clue_pairs(rs: &[Rule], n: usize) -> Vec<(usize, usize, [usize; 2])> {
    let mut at = vec![vec![]; n];
    for (k, r) in rs.iter().enumerate().filter(|(_, r)| r.kind >= 2) {
        for &i in &r.cells {
            at[i].push(k);
        }
    }
    let mut pairs = Vec::new();
    for (k, r) in rs.iter().enumerate().filter(|(_, r)| r.kind <= 1) {
        for (offset, &i) in r.cells.iter().enumerate() {
            for &j in &r.cells[offset + 1..] {
                for &v in &at[i] {
                    if rs[v].cells.contains(&j) {
                        pairs.push((k, v, [i, j]));
                    }
                }
            }
        }
    }
    pairs
}
pub(in crate::solver) fn pair_support(
    a: &[u8],
    r: &Rule,
    v: &Rule,
    [i, j]: [usize; 2],
    work: &mut u64,
    limit: u64,
) -> Option<Vec<u8>> {
    let mut test = a.to_vec();
    let mut combined = a.to_vec();
    for &k in r.cells.iter().chain(&v.cells) {
        combined[k] = 0;
    }
    for x in 0..5 {
        if a[i] & (1 << x) == 0 {
            continue;
        }
        for y in 0..5 {
            if a[j] & (1 << y) == 0 {
                continue;
            }
            if limit.saturating_sub(*work) < 2 {
                return None;
            }
            test[i] = 1 << x;
            test[j] = 1 << y;
            *work += 2;
            if let (Some(left), Some(right)) = (
                r.table.support(&r.cells, &test),
                v.table.support(&v.cells, &test),
            ) {
                for (&k, &m) in r.cells.iter().zip(&left) {
                    combined[k] |= m;
                }
                for (&k, &m) in v.cells.iter().zip(&right) {
                    combined[k] |= m;
                }
            }
        }
    }
    Some(combined)
}

#[test]
fn determines_expected_cell() {
    let url = include_str!("../../../testdata/own-extra.tsv")
        .lines()
        .find_map(|line| line.strip_prefix("extra-3-8\t"))
        .unwrap();
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let solved = solve(&puzzle, &Limits::default());
    assert!(solved
        .steps
        .iter()
        .any(|step| step.technique == INFO.id && step.white.contains(&21)));
}
