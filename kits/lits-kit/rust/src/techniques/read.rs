use super::*;
// A round applies the room and square rules to the cells known at its start.
// Marks from different rooms are accumulated before starting the next round.
pub(super) fn round(
    g: &Geometry,
    c: &Cells,
    work: &mut u64,
    cap: u64,
    focus: &mut Vec<usize>,
    chain: &mut Vec<(usize, bool)>,
) -> Result<Option<Cells>, usize> {
    let p = g.p;
    *work += p.len() as u64;
    if *work > cap {
        return Ok(None);
    }
    let mut next = c.clone();
    super::read_square::apply(p, c, &mut next, focus, chain)?;
    super::read_connect::validate(p, c, focus)?;
    let Some(domains) = super::read_room::domains(g, c, work, cap, focus)? else {
        return Ok(None);
    };
    for (r, room) in p.rooms.iter().enumerate() {
        let d = super::read_shape::filter(p, c, r, &domains, focus)?;
        let colors = common(g, c, r, &d)?;
        let mut noted = false;
        for &i in room {
            if colors[i] != c[i] {
                // Once per room: a large room that changes cell after cell would repeat itself.
                if !noted {
                    focus.extend(room);
                    noted = true;
                }
                if next[i].is_some() && next[i] != colors[i] {
                    return Err(SQUARE);
                }
                if next[i].is_none() {
                    chain.push((i, colors[i].unwrap()));
                }
                next[i] = colors[i];
            }
        }
    }
    super::read_square::validate(p, &next, focus)?;
    super::read_connect::validate(p, &next, focus)?;
    Ok(Some(next))
}
