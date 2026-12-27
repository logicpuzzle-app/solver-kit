// ColorBalance.ts
use crate::{num::Num, number_reasons::reason, DIRS, NONE, OPP};
use serde_json::{json, Value};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub dir: usize,
    pub limit: i32,
}
#[derive(Clone, Debug)]
pub(crate) struct Move {
    pub edge: Edge,
    pub min: i32,
    pub max: i32,
    pub checked: Vec<usize>,
    pub crossing: bool,
    pub reasons: Vec<Value>,
}
#[derive(Clone, Copy, Default)]
struct Range {
    min: i32,
    max: i32,
}
pub(crate) fn edge(nums: &[Num], from: usize, dir: usize) -> Edge {
    let a = &nums[from];
    let to = a.adj[dir];
    let b = &nums[to];
    Edge {
        from,
        to,
        dir,
        limit: a.limits[dir]
            .min(b.limits[OPP[dir]])
            .min(a.remain)
            .min(b.remain),
    }
}
fn endpoints(e: &Edge) -> [usize; 2] {
    [e.from, e.to]
}
fn result_reason(e: Edge, min: i32, max: i32) -> Value {
    reason(
        "result",
        json!([min, max]),
        if min > 0 {
            json!({"forced":[endpoints(&e)]})
        } else if max > 0 {
            json!({"candidates":[endpoints(&e)]})
        } else {
            json!({"blocked":[endpoints(&e)]})
        },
    )
}
fn movement(edge: Edge, min: i32, max: i32, checked: &[usize]) -> Move {
    Move {
        edge,
        min,
        max,
        checked: checked.to_vec(),
        crossing: false,
        reasons: vec![],
    }
}
fn balance(b: Range, w: Range, diff: i32) -> Option<[Range; 2]> {
    let min = b.min.max(w.min + diff);
    let max = b.max.min(w.max + diff);
    (min <= max).then_some([
        Range { min, max },
        Range {
            min: min - diff,
            max: max - diff,
        },
    ])
}
fn capacity(edges: &[Edge]) -> i32 {
    edges.iter().map(|e| e.limit).sum()
}
fn restrict(edges: &[Edge], total: Range, checked: &[usize], moves: &mut Vec<Move>) {
    let slack = capacity(edges) - total.min;
    if slack < 0 || total.max < total.min {
        return;
    }
    for &e in edges {
        let min = 0.max(e.limit - slack);
        let max = e.limit.min(total.max);
        if min > 0 || max < e.limit {
            moves.push(movement(e, min, max, checked));
        }
    }
}
fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
pub(crate) fn board_balance(nums: &[Num]) -> Option<Move> {
    if nums.len() < 2 {
        return None;
    }
    let origin = &nums[0];
    let mut sx = 0;
    let mut sy = 0;
    for n in nums {
        sx = gcd(sx, (n.x - origin.x).abs());
        sy = gcd(sy, (n.y - origin.y).abs());
    }
    sx = sx.max(1);
    sy = sy.max(1);
    grid(nums, 1, 1).or_else(|| {
        if sx % 2 != 0 && sy % 2 != 0 {
            None
        } else {
            grid(nums, sx, sy)
        }
    })
}
fn grid(nums: &[Num], sx: i32, sy: i32) -> Option<Move> {
    let origin = &nums[0];
    let color =
        |n: &Num| (((n.x - origin.x).abs() / sx + (n.y - origin.y).abs() / sy) % 2) as usize;
    type HoleGroups = Vec<((i32, i32), Vec<Edge>)>;
    let mut groups: [HoleGroups; 2] = [vec![], vec![]];
    let mut checked = vec![];
    let mut diff = 0;
    for n in nums {
        if n.remain == 0 {
            continue;
        }
        let c = color(n);
        diff += if c == 0 { n.remain } else { -n.remain };
        checked.push(n.id);
        for dir in [2, 3] {
            if n.limits[dir] == 0 {
                continue;
            }
            let e = edge(nums, n.id, dir);
            let other = &nums[e.to];
            if e.limit == 0 || color(other) != c {
                continue;
            }
            let key = (n.x + other.x, n.y + other.y);
            if let Some((_, es)) = groups[c].iter_mut().find(|(k, _)| *k == key) {
                es.push(e);
            } else {
                groups[c].push((key, vec![e]));
            }
        }
    }
    if diff % 2 != 0 {
        return None;
    }
    let max_of = |es: &[Edge]| es.iter().map(|e| e.limit).max().unwrap_or(0);
    let totals = std::array::from_fn::<_, 2, _>(|c| Range {
        min: 0,
        max: groups[c].iter().map(|(_, es)| max_of(es)).sum(),
    });
    let bounds = balance(totals[0], totals[1], diff / 2)?;
    for c in 0..2 {
        let slack = totals[c].max - bounds[c].min;
        for (_, es) in &groups[c] {
            let required = max_of(es) - slack;
            for &e in es {
                let other = es.iter().any(|o| *o != e && o.limit >= required);
                let min = if other { 0 } else { 0.max(required) };
                let max = if e.limit < required {
                    0
                } else {
                    e.limit.min(bounds[c].max)
                };
                if min > 0 || max < e.limit {
                    let blue: Vec<_> = checked
                        .iter()
                        .copied()
                        .filter(|&id| color(&nums[id]) == 0)
                        .collect();
                    let orange: Vec<_> = checked
                        .iter()
                        .copied()
                        .filter(|&id| color(&nums[id]) == 1)
                        .collect();
                    let mut reasons = vec![reason(
                        "grid",
                        json!([sx, sy, diff]),
                        json!({"blue":blue,"orange":orange}),
                    )];
                    for k in 0..2 {
                        if groups[k].is_empty() {
                            continue;
                        }
                        let candidates: Vec<_> = groups[k]
                            .iter()
                            .flat_map(|(_, es)| es.iter().map(endpoints))
                            .collect();
                        reasons.push(reason(
                            "holes",
                            json!([k, totals[k].max, bounds[k].min]),
                            if k == 0 {
                                json!({"blue":blue,"candidates":candidates})
                            } else {
                                json!({"orange":orange,"candidates":candidates})
                            },
                        ));
                    }
                    if required > 0 {
                        reasons.push(reason(
                            "hole",
                            json!([required]),
                            json!({"candidates":es.iter().map(endpoints).collect::<Vec<_>>()}),
                        ));
                    }
                    reasons.push(result_reason(e, min, max));
                    let mut m = movement(e, min, max, &checked);
                    m.reasons = reasons;
                    return Some(m);
                }
            }
        }
    }
    None
}
#[derive(Clone)]
struct Vertex {
    inside: Vec<Edge>,
    outside: Vec<Edge>,
    color: usize,
    remaining: i32,
    exits: Range,
}
fn vertex(inside: Vec<Edge>, outside: Vec<Edge>, color: usize, remaining: i32) -> Vertex {
    let exits = Range {
        min: 0.max(remaining - capacity(&inside)),
        max: remaining.min(capacity(&outside)),
    };
    Vertex {
        inside,
        outside,
        color,
        remaining,
        exits,
    }
}
fn deductions(vertices: &[Vertex], checked: &[usize], needs_exit: bool) -> Option<Vec<Move>> {
    let mut totals = [Range::default(); 2];
    let mut diff = 0;
    for v in vertices {
        if v.exits.min > v.exits.max {
            return None;
        }
        diff += if v.color == 0 {
            v.remaining
        } else {
            -v.remaining
        };
        totals[v.color].min += v.exits.min;
        totals[v.color].max += v.exits.max;
    }
    let mut bounds = balance(totals[0], totals[1], diff)?;
    if needs_exit && diff == 0 {
        if bounds[0].max == 0 {
            return None;
        }
        bounds[0].min = 1.max(bounds[0].min);
        bounds[1].min = bounds[0].min;
    }
    let mut moves = vec![];
    for v in vertices {
        let c = v.color;
        let min = v
            .exits
            .min
            .max(bounds[c].min - (totals[c].max - v.exits.max));
        let max = v
            .exits
            .max
            .min(bounds[c].max - (totals[c].min - v.exits.min));
        for (edges, range, outside) in [
            (&v.outside, Range { min, max }, true),
            (
                &v.inside,
                Range {
                    min: v.remaining - max,
                    max: v.remaining - min,
                },
                false,
            ),
        ] {
            let start = moves.len();
            restrict(edges, range, checked, &mut moves);
            let candidates: Vec<_> = vertices
                .iter()
                .flat_map(|v| v.outside.iter().map(endpoints))
                .collect();
            let blue: Vec<_> = if candidates.is_empty() {
                checked.to_vec()
            } else {
                vertices
                    .iter()
                    .filter(|v| v.color == 0)
                    .flat_map(|v| v.outside.iter().map(|e| e.from))
                    .collect()
            };
            let orange: Vec<_> = vertices
                .iter()
                .filter(|v| v.color == 1)
                .flat_map(|v| v.outside.iter().map(|e| e.from))
                .collect();
            for m in &mut moves[start..] {
                m.reasons = vec![
                    reason(
                        "balance",
                        json!([
                            diff,
                            needs_exit,
                            bounds[0].min,
                            bounds[0].max,
                            bounds[1].min,
                            bounds[1].max
                        ]),
                        json!({"blue":blue,"orange":orange,"candidates":candidates}),
                    ),
                    reason(
                        "vertex",
                        json!([v.remaining, min, max]),
                        json!({"blue":[m.edge.from],"candidates":v.outside.iter().map(endpoints).collect::<Vec<_>>()}),
                    ),
                    reason(
                        "group",
                        json!([
                            outside,
                            range.min,
                            range.max,
                            capacity(edges) - m.edge.limit
                        ]),
                        json!({"blue":[m.edge.from],"candidates":edges.iter().map(endpoints).collect::<Vec<_>>()}),
                    ),
                ];
            }
        }
    }
    Some(moves)
}
fn explain_region(nums: &[Num], vertices: &[Vertex], checked: &[usize], mut m: Move) -> Move {
    let ids = |c| {
        checked
            .iter()
            .zip(vertices)
            .filter_map(|(&id, v)| (v.color == c).then_some(id))
            .collect::<Vec<_>>()
    };
    let blue = ids(0);
    let orange = ids(1);
    let sum = |ids: &[usize]| ids.iter().map(|&id| nums[id].remain).sum::<i32>();
    let mut reasons = vec![reason(
        "colors",
        json!([sum(&blue), sum(&orange)]),
        json!({"blue":blue,"orange":orange}),
    )];
    let white: Vec<_> = vertices
        .iter()
        .flat_map(|v| v.outside.iter())
        .filter(|e| nums[e.to].unknown)
        .collect();
    if !white.is_empty() {
        let positive = white.iter().filter(|e| blue.contains(&e.from)).count();
        reasons.push(reason("whiteExits",json!([positive,white.len()-positive]),json!({"blue":blue,"orange":orange,"candidates":white.iter().map(|e|endpoints(e)).collect::<Vec<_>>()})));
    }
    for color in [0, 1] {
        let side: Vec<_> = vertices.iter().filter(|v| v.color == color).collect();
        let min = side.iter().map(|v| v.exits.min).sum::<i32>();
        let max = side.iter().map(|v| v.exits.max).sum::<i32>();
        let candidates: Vec<_> = side
            .iter()
            .flat_map(|v| v.outside.iter().map(endpoints))
            .collect();
        reasons.push(reason(
            "exits",
            json!([color, min, max]),
            if color == 0 {
                json!({"blue":blue,"candidates":candidates})
            } else {
                json!({"orange":orange,"candidates":candidates})
            },
        ));
    }
    reasons.append(&mut m.reasons);
    reasons.push(result_reason(m.edge, m.min, m.max));
    m.reasons = reasons;
    m
}
pub(crate) fn island_balance(nums: &[Num]) -> Option<Move> {
    let mut colors = vec![NONE; nums.len()];
    let mut active = vec![0; nums.len()];
    for n in nums {
        if n.remain != 0 {
            active[n.parent] += 1;
        }
    }
    for start in nums {
        let root = start.parent;
        if active[root] < 2 || start.remain == 0 || colors[start.id] != NONE {
            continue;
        }
        let mut checked = vec![start.id];
        colors[start.id] = 0;
        let mut vertices = vec![];
        let mut bipartite = true;
        let mut i = 0;
        while i < checked.len() {
            let id = checked[i];
            i += 1;
            let n = &nums[id];
            let color = colors[id];
            let mut inside = vec![];
            let mut outside = vec![];
            for dir in DIRS {
                if n.limits[dir] == 0 {
                    continue;
                }
                let e = edge(nums, id, dir);
                if e.limit == 0 {
                    continue;
                }
                if nums[e.to].parent != root {
                    outside.push(e);
                    continue;
                }
                inside.push(e);
                if colors[e.to] == NONE {
                    colors[e.to] = 1 - color;
                    checked.push(e.to);
                } else if colors[e.to] == color {
                    bipartite = false;
                }
            }
            vertices.push(vertex(inside, outside, color, n.remain));
        }
        if !bipartite || checked.len() < 2 {
            continue;
        }
        let needs_exit =
            checked.len() == active[root] && vertices.iter().any(|v| !v.outside.is_empty());
        if let Some(m) =
            deductions(&vertices, &checked, needs_exit).and_then(|m| m.into_iter().next())
        {
            return Some(explain_region(nums, &vertices, &checked, m));
        }
    }
    None
}
pub(crate) fn region_balance(nums: &[Num], colors: &[(usize, usize)]) -> Option<Move> {
    region_balance_conflict(nums, colors, None)
}
pub(crate) type ExitConflict<'a> = dyn Fn([usize; 2], [usize; 2]) -> Option<Vec<Value>> + 'a;
pub(crate) fn region_balance_conflict(
    nums: &[Num],
    colors: &[(usize, usize)],
    conflict: Option<&ExitConflict<'_>>,
) -> Option<Move> {
    let mut checked: Vec<_> = colors.iter().map(|&(id, _)| id).collect();
    checked.sort_unstable();
    let mut needs_exit = checked.len() < nums.len();
    let mut vertices = vec![];
    for &id in &checked {
        let n = &nums[id];
        let mut inside = vec![];
        let mut outside = vec![];
        for d in DIRS {
            let internal = checked.contains(&n.adj[d]);
            if !internal && n.hands[d] != 0 {
                needs_exit = false;
            }
            if n.limits[d] == 0 {
                continue;
            }
            let e = edge(nums, id, d);
            if e.limit != 0 {
                if internal {
                    inside.push(e);
                } else {
                    outside.push(e);
                }
            }
        }
        vertices.push(vertex(
            inside,
            outside,
            colors.iter().find(|&&(i, _)| i == id)?.1,
            n.remain,
        ));
    }
    if let Some(m) = conflict
        .is_none()
        .then(|| deductions(&vertices, &checked, needs_exit))
        .flatten()
        .and_then(|m| m.into_iter().next())
    {
        return Some(explain_region(nums, &vertices, &checked, m));
    }
    let exits: Vec<_> = vertices
        .iter()
        .flat_map(|v| v.outside.iter().copied())
        .collect();
    let without = |blocked: Edge| {
        let reduced: Vec<_> = vertices
            .iter()
            .map(|v| {
                if v.outside.contains(&blocked) {
                    vertex(
                        v.inside.clone(),
                        v.outside
                            .iter()
                            .filter(|&&e| e != blocked)
                            .copied()
                            .collect(),
                        v.color,
                        v.remaining,
                    )
                } else {
                    v.clone()
                }
            })
            .collect();
        let mut moves = deductions(&reduced, &checked, needs_exit)?;
        moves.push(movement(blocked, 0, 0, &checked));
        Some(moves)
    };
    for &h in exits.iter().filter(|e| e.dir % 2 == 0) {
        let a = &nums[h.from];
        let b = &nums[h.to];
        for &v in exits.iter().filter(|e| e.dir % 2 == 1) {
            let c = &nums[v.from];
            let d = &nums[v.to];
            let support = if let Some(conflict) = conflict {
                let Some(rows) = conflict(endpoints(&h), endpoints(&v)) else {
                    continue;
                };
                Some(rows)
            } else {
                None
            };
            if conflict.is_none()
                && ((a.x - c.x) as i64 * (b.x - c.x) as i64 >= 0
                    || (c.y - a.y) as i64 * (d.y - a.y) as i64 >= 0)
            {
                continue;
            }
            let no_h = without(h);
            let no_v = without(v);
            let cases = |left: Option<&Move>, right: Option<&Move>| {
                let mut reasons = support.clone().unwrap_or_else(|| {
                    vec![reason(
                        "exclusive",
                        json!([]),
                        json!({"candidates":[endpoints(&h),endpoints(&v)]}),
                    )]
                });
                for (e, m) in [(h, left), (v, right)] {
                    reasons.push(reason(
                        "without",
                        json!([m.is_some()]),
                        json!({"blocked":[endpoints(&e)]}),
                    ));
                    if let Some(m) = m {
                        for mut row in m.reasons.clone() {
                            row["blocked"] = json!([endpoints(&e)]);
                            reasons.push(row);
                        }
                        reasons.push(result_reason(m.edge, m.min, m.max));
                    }
                }
                reasons
            };
            let result = match (&no_h, &no_v) {
                (None, None) => None,
                (None, Some(r)) => {
                    let mut m = movement(v, 0, 0, &checked);
                    m.reasons = cases(None, r.last());
                    Some(m)
                }
                (Some(l), None) => {
                    let mut m = movement(h, 0, 0, &checked);
                    m.reasons = cases(l.last(), None);
                    Some(m)
                }
                (Some(l), Some(r)) => l.iter().find_map(|left| {
                    let right = r
                        .iter()
                        .find(|m| m.edge.from == left.edge.from && m.edge.dir == left.edge.dir)?;
                    let min = left.min.min(right.min);
                    let max = left.max.max(right.max);
                    if min > 0 || max < left.edge.limit {
                        let mut m = movement(left.edge, min, max, &checked);
                        m.reasons = cases(Some(left), Some(right));
                        Some(m)
                    } else {
                        None
                    }
                }),
            };
            if let Some(mut m) = result {
                m.crossing = conflict.is_none();
                return Some(explain_region(nums, &vertices, &checked, m));
            }
        }
    }
    None
}
