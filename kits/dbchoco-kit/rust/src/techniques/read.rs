use super::*;
pub(in crate::solver) fn order(
    p: &Puzzle,
    walls: &[Option<bool>],
    near: Option<usize>,
    cache: &shape_list::Cache,
) -> Vec<usize> {
    let mut list = Vec::new();
    for (e, &(a, b)) in p.edges().iter().enumerate() {
        if walls[e].is_some() {
            continue;
        }
        if let Some(near) = near {
            let (c, _) = p.edges()[near];
            if (a % p.w()).abs_diff(c % p.w()) + (a / p.w()).abs_diff(c / p.w()) > 6 {
                continue;
            }
        }
        let score = [a, b]
            .into_iter()
            .map(|i| {
                p.adjacent[i]
                    .iter()
                    .filter(|&&(_, f)| walls[f].is_some())
                    .count()
                    + usize::from(p.clues()[i].size().is_some())
            })
            .sum::<usize>();
        let support = cache.split_size(a, e).min(cache.split_size(b, e));
        list.push((
            support,
            p.gray()[a] == p.gray()[b],
            std::cmp::Reverse(score),
            e,
        ));
    }
    list.sort_unstable();
    list.into_iter().map(|(_, _, _, e)| e).collect()
}
// A deeper read gives priority to blocks whose remaining capacity is
// small, including large numbered blocks that are nearly complete.
pub(super) fn order_full(
    p: &Puzzle,
    walls: &[Option<bool>],
    cache: &shape_list::Cache,
) -> Vec<usize> {
    let Ok(b) = Board::new(p, walls) else {
        return order(p, walls, None, cache);
    };
    let (ids, tiles) = p.groups(|a, c, e| p.gray()[a] == p.gray()[c] && walls[e] != Some(true));
    let mut opposite = vec![0; tiles.len()];
    for (e, &(a, c)) in p.edges().iter().enumerate() {
        if p.gray()[a] != p.gray()[c] && walls[e] != Some(true) {
            opposite[ids[a]] = opposite[ids[a]].max(tiles[ids[c]].len());
            opposite[ids[c]] = opposite[ids[c]].max(tiles[ids[a]].len());
        }
    }
    let mut edges = Vec::new();
    for (e, &(a, c)) in p.edges().iter().enumerate() {
        if walls[e].is_some() {
            continue;
        }
        let capacity = [a, c]
            .into_iter()
            .map(|i| {
                let k = b.ids[i];
                let color = p.gray()[i] as usize;
                let cap = tiles[ids[i]]
                    .len()
                    .min(opposite[ids[i]])
                    .min(b.numbers[k].unwrap_or(usize::MAX));
                cap.saturating_sub(b.counts[k][color])
            })
            .min()
            .unwrap();
        let support = cache.split_size(a, e).min(cache.split_size(c, e));
        let group = b.blocks[b.ids[a]].len().max(b.blocks[b.ids[c]].len());
        let score = [a, c]
            .into_iter()
            .map(|i| {
                p.adjacent[i]
                    .iter()
                    .filter(|&&(_, f)| walls[f].is_some())
                    .count()
                    + usize::from(p.clues()[i].size().is_some())
            })
            .sum::<usize>();
        edges.push((
            support,
            capacity,
            std::cmp::Reverse(group),
            std::cmp::Reverse(score),
            p.gray()[a] == p.gray()[c],
            e,
        ));
    }
    edges.sort_unstable();
    edges.into_iter().map(|(_, _, _, _, _, e)| e).collect()
}
pub(in crate::solver) struct Branch {
    pub walls: Vec<Option<bool>>,
    pub chain: Marks,
    pub focus: Vec<usize>,
    pub rounds: u8,
    pub conflict: Option<Conflict>,
    pub cache: shape_list::Cache,
}
pub(in crate::solver) fn branch(
    p: &Puzzle,
    base: &[Option<bool>],
    mark: (usize, bool),
    limit: u8,
    tier: u8,
    budget: &mut Budget,
    base_cache: &shape_list::Cache,
) -> Branch {
    let mut walls = base.to_vec();
    walls[mark.0] = Some(mark.1);
    let mut out = Branch {
        walls,
        chain: Vec::new(),
        focus: Vec::new(),
        rounds: 1,
        conflict: None,
        cache: base_cache.clone(),
    };
    out.cache.begin_trial();
    for round in 0..=limit {
        if budget.exhausted() {
            break;
        }
        if out.walls.iter().all(Option::is_some) {
            if let Err(conflict) = Board::new(p, &out.walls) {
                out.conflict = Some(conflict);
                break;
            }
            let answer: Vec<_> = out.walls.iter().map(|v| v.unwrap()).collect();
            if let Err(e) = check_solution(p, &answer) {
                out.conflict = Some(match e {
                    crate::RuleError::SmallNumberArea | crate::RuleError::LargeNumberArea => {
                        Conflict::Number
                    }
                    crate::RuleError::Deadend => Conflict::Deadend,
                    crate::RuleError::DifferentShape => Conflict::Shape,
                    _ => Conflict::Partner,
                });
            }
            break;
        }
        if limit > 3 {
            match Board::new(p, &out.walls).and_then(|b| out.cache.propagate(&b, budget)) {
                Err(conflict) => {
                    out.conflict = Some(conflict);
                    break;
                }
                Ok(marks) if !marks.is_empty() => {
                    for (e, value) in marks {
                        out.walls[e] = Some(value);
                        out.chain.push((e, value));
                    }
                    out.rounds = round.saturating_add(1);
                    continue;
                }
                _ => {}
            }
        }
        let result = if limit > 3 {
            let cheap = direct(p, &out.walls, 2, budget, &mut out.cache, false);
            if matches!(cheap, Ok(None)) {
                direct(
                    p,
                    &out.walls,
                    if tier >= 3 { 5 } else { 4 },
                    budget,
                    &mut out.cache,
                    tier >= 3,
                )
            } else {
                cheap
            }
        } else {
            direct(p, &out.walls, 4, budget, &mut out.cache, false)
        };
        match result {
            Err(e) => {
                out.conflict = Some(e);
                out.rounds = round.max(1);
                break;
            }
            Ok(None) => break,
            Ok(Some(d)) if round < limit => {
                for (e, v) in d.marks {
                    if out.walls[e].is_none() {
                        out.walls[e] = Some(v);
                        out.chain.push((e, v))
                    }
                }
                out.focus.extend(d.focus);
                out.rounds = round + 1;
            }
            _ => break,
        }
    }
    let (a, b) = p.edges()[mark.0];
    out.focus.extend([a, b]);
    out
}
pub(in crate::solver) fn find(
    p: &Puzzle,
    walls: &[Option<bool>],
    tier: u8,
    budget: &mut Budget,
    cache: &shape_list::Cache,
) -> Result<Option<Deduction>, Conflict> {
    let limit = if tier == 4 { 1 } else { 3 };
    for e in order(p, walls, None, cache) {
        for value in [true, false] {
            if budget.exhausted() {
                return Ok(None);
            }
            let b = branch(p, walls, (e, value), limit, 2, budget, cache);
            if let Some(conflict) = b.conflict {
                let id = if b.rounds > 1 {
                    "short_read"
                } else {
                    match conflict {
                        Conflict::Number => "read_size",
                        Conflict::Size => "read_size",
                        Conflict::Partner => "read_partner",
                        Conflict::Shape => "read_shape",
                        Conflict::Deadend => "read_partner",
                    }
                };
                let mut d = Deduction::new(id, vec![(e, !value)], b.focus);
                d.assumed.push((e, value));
                d.rounds = Some(b.rounds);
                d.chain = b.chain;
                return Ok(Some(d));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::super::fixtures::{budget, puzzle};
    use super::*;
    fn check(p: &Puzzle, walls: &[Option<bool>], mark: (usize, bool), expected: Conflict) {
        let b = branch(
            p,
            walls,
            mark,
            1,
            2,
            &mut budget(),
            &shape_list::Cache::new(p),
        );
        assert_eq!(b.conflict, Some(expected));
    }
    #[test]
    fn read_number() {
        let p = puzzle(3, 1, &[false, true, false], &[(0, 1), (1, 2)]);
        check(&p, &[None; 2], (0, false), Conflict::Number);
    }
    #[test]
    fn read_size() {
        let p = puzzle(6, 1, &[false, true, true, false, false, true], &[]);
        check(
            &p,
            &[Some(false), Some(false), None, None, None],
            (2, true),
            Conflict::Size,
        );
    }
    #[test]
    fn read_partner() {
        let p = puzzle(2, 1, &[false, true], &[]);
        check(&p, &[None], (0, true), Conflict::Partner);
    }
    #[test]
    fn read_shape() {
        let p = puzzle(
            4,
            3,
            &[
                false, false, false, false, false, true, true, true, false, true, true, true,
            ],
            &[],
        );
        let mut walls = vec![Some(false); p.edge_count()];
        walls[0] = None;
        check(&p, &walls, (0, false), Conflict::Shape);
    }
    #[test]
    fn read_deadend() {
        let p = puzzle(2, 2, &[false, false, true, true], &[]);
        check(
            &p,
            &[Some(false), Some(false), None, Some(false)],
            (2, true),
            Conflict::Deadend,
        );
    }
    #[test]
    fn short_read() {
        let p = puzzle(
            6,
            1,
            &[false, false, false, true, true, true],
            &[(0, 3), (5, 3)],
        );
        let b = branch(
            &p,
            &[None; 5],
            (2, true),
            3,
            2,
            &mut budget(),
            &shape_list::Cache::new(&p),
        );
        assert_eq!(b.conflict, Some(Conflict::Number));
        assert_eq!(b.rounds, 2);
        assert_eq!(b.chain, vec![(0, false), (1, false)]);
    }
}
