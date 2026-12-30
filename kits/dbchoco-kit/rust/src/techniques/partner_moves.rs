use super::*;
use crate::moves::Geometry;

pub(in crate::solver) fn find(
    p: &Puzzle,
    walls: &[Option<bool>],
    geometry: &Geometry,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    let mut state = walls.to_vec();
    let mut domains = geometry.domains();
    let info = geometry
        .propagate(p, &mut domains, &mut state, &mut budget.work, budget.limit)
        .map_err(|_| Conflict::Shape)?;
    let Some(info) = info else { return Ok(None) };
    let Some(w) = info.witness else {
        return Ok(None);
    };
    let mut focus = w.partners;
    focus.push(w.cell);
    let mut d = Deduction::new("partner_moves", vec![(w.edge, w.wall)], focus);
    d.candidates = Some(w.candidates as u32);
    // These are isometries, rather than enumerated shapes.
    d.partial = true;
    Ok(Some(d))
}

pub(in crate::solver) fn trial(
    p: &Puzzle,
    walls: &[Option<bool>],
    geometry: &Geometry,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    let mut state = walls.to_vec();
    let mut domains = geometry.domains();
    let info = geometry
        .propagate(p, &mut domains, &mut state, &mut budget.work, budget.limit)
        .map_err(|_| Conflict::Shape)?;
    let Some(info) = info else { return Ok(None) };
    let mut order: Vec<_> = p
        .edges()
        .iter()
        .enumerate()
        .filter(|(e, _)| state[*e].is_none())
        .map(|(e, &(a, b))| {
            (
                info.counts[a].min(info.counts[b]),
                p.gray()[a] == p.gray()[b],
                info.supports[e],
                e,
            )
        })
        .collect();
    order.sort_unstable();
    for (_, _, _, e) in order {
        for value in [true, false] {
            if budget.exhausted() {
                return Ok(None);
            }
            let mut branch = state.clone();
            branch[e] = Some(value);
            if geometry
                .propagate(
                    p,
                    &mut domains.clone(),
                    &mut branch,
                    &mut budget.work,
                    budget.limit,
                )
                .is_err()
            {
                let (a, b) = p.edges()[e];
                let mut d = Deduction::new("trial", vec![(e, !value)], vec![a, b]);
                d.assumed.push((e, value));
                return Ok(Some(d));
            }
        }
    }
    Ok(None)
}
