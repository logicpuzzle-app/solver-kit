use super::read::round;
use super::*;
type Read = Option<(
    usize,
    Cells,
    Vec<(usize, bool)>,
    u8,
    Vec<(usize, bool)>,
    Vec<usize>,
)>;

pub(in crate::solver) fn short_read(
    g: &Geometry,
    c: &Cells,
    work: &mut u64,
    cap: u64,
    rounds: usize,
) -> Result<Read, usize> {
    let mut candidates: Vec<_> = (0..c.len()).filter(|&i| c[i].is_none()).collect();
    candidates.sort_by_key(|&i| {
        (
            std::cmp::Reverse(g.p.adj[i].iter().filter(|&&j| c[j].is_some()).count()),
            i,
        )
    });
    for i in candidates {
        for b in [true, false] {
            if *work >= cap {
                return Ok(None);
            }
            let mut a = c.clone();
            a[i] = Some(b);
            let mut chain = vec![];
            let mut focus = vec![i];
            for used in 1..=rounds {
                match round(g, &a, work, cap, &mut focus, &mut chain) {
                    Err(e) => {
                        let mut next = c.clone();
                        next[i] = Some(!b);
                        let index = if rounds > 1 {
                            SHORT_READ
                        } else {
                            match e {
                                SAME_SHAPE => READ_SHAPE,
                                SQUARE => READ_SQUARE,
                                BLACK_CUT => READ_CONNECT,
                                _ => READ_ROOM,
                            }
                        };
                        return Ok(Some((index, next, vec![(i, b)], used as u8, chain, focus)));
                    }
                    Ok(Some(n)) if n != a => {
                        a = n;
                    }
                    _ => break,
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn short_read_marks() {
    super::assert_step("lits/5/5/3qjoak9a", "short_read", &[], &[3]);
}
