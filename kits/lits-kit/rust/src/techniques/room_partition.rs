use super::contacts::contact;
use super::*;

pub(in crate::solver) fn apply(
    g: &Geometry,
    c: &Cells,
    domains: &[Vec<&Placement>],
    graph: &[Vec<usize>],
    work: &mut u64,
    cap: u64,
) -> Result<Deduction, usize> {
    for r in 0..domains.len() {
        if domains[r].len() < 2 || graph[r].len() < 2 {
            continue;
        }
        *work += graph.len() as u64;
        if *work > cap {
            return Ok(None);
        }
        let mut seen = vec![false; graph.len()];
        seen[r] = true;
        let mut groups = vec![];
        for &s in &graph[r] {
            if seen[s] {
                continue;
            }
            let mut stack = vec![s];
            seen[s] = true;
            let mut group = vec![];
            while let Some(i) = stack.pop() {
                if graph[r].contains(&i) {
                    group.push(i);
                }
                for &j in &graph[i] {
                    if !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            groups.push(group);
        }
        if groups.len() < 2 {
            continue;
        }
        let d: Vec<_> = domains[r]
            .iter()
            .copied()
            .filter(|a| {
                groups.iter().all(|group| {
                    group.iter().any(|&s| {
                        domains[s].iter().any(|b| {
                            *work += 1;
                            *work > cap || contact(a, b, c)
                        })
                    })
                })
            })
            .collect();
        if *work > cap {
            return Ok(None);
        }
        let next = common(g, c, r, &d)?;
        if &next != c {
            return Ok(Some((
                ROOM_PARTITION,
                next,
                groups.into_iter().flatten().chain([r]).collect(),
            )));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn room_partition_marks() {
    super::assert_step("lits/5/5/05iqvq2a", "room_partition", &[18], &[]);
}
