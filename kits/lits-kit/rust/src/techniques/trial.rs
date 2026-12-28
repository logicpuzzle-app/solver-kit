use super::*;
pub(super) fn propagate(
    g: &Geometry,
    mut c: Cells,
    work: &mut u64,
    cap: u64,
) -> Result<Cells, usize> {
    loop {
        if c.iter().all(Option::is_some) {
            return if check_solution(g.p, &c.iter().map(|b| b.unwrap()).collect::<Vec<_>>()).is_ok()
            {
                Ok(c)
            } else {
                Err(ROOM_FULL)
            };
        }
        if *work >= cap {
            return Ok(c);
        }
        match deduct(g, &c, 5, work, cap)? {
            Some((_, n, _)) => c = n,
            None => return Ok(c),
        }
    }
}
type Trial = Option<(Cells, Vec<(usize, bool)>)>;
pub(in crate::solver) fn trial(
    g: &Geometry,
    c: &Cells,
    depth: u8,
    near: Option<usize>,
    work: &mut u64,
    cap: u64,
) -> Result<Trial, usize> {
    let p = g.p;
    let mut candidates: Vec<_> = (0..p.len())
        .filter(|&i| {
            c[i].is_none()
                && near.is_none_or(|j| {
                    (i / p.w()).abs_diff(j / p.w()) <= 8 && (i % p.w()).abs_diff(j % p.w()) <= 8
                })
        })
        .collect();
    candidates.sort_by_key(|&i| {
        (
            std::cmp::Reverse(p.adj[i].iter().filter(|&&j| c[j].is_some()).count()),
            i,
        )
    });
    for i in candidates {
        let mut branches = vec![];
        for b in [true, false] {
            if *work >= cap {
                return Ok(None);
            }
            let mut a = c.clone();
            a[i] = Some(b);
            let branch = propagate(g, a, work, cap)
                .and_then(|a| super::nested_trial::extend(g, a, depth, i, work, cap));
            if *work > cap {
                return Ok(None);
            }
            match branch {
                Err(_) => {
                    let mut next = c.clone();
                    next[i] = Some(!b);
                    return Ok(Some((next, vec![(i, b)])));
                }
                Ok(a) => branches.push(a),
            }
        }
        let mut next = c.clone();
        for j in 0..p.len() {
            if branches[0][j] == branches[1][j] {
                next[j] = branches[0][j];
            }
        }
        if &next != c {
            return Ok(Some((next, vec![(i, true)])));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn trial_marks() {
    super::assert_step("lits/5/5/3qjoak9a", "trial", &[5], &[]);
}
