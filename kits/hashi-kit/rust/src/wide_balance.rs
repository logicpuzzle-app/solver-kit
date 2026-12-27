// WideBalance.ts
use crate::{
    color_balance::{edge, Edge, Move},
    insert,
    num::Num,
    number_reasons::reason,
    NONE,
};
use serde_json::{json, Value};
struct Network {
    arcs: Vec<Vec<usize>>,
    to: Vec<usize>,
    cap: Vec<i32>,
    prev: Vec<usize>,
    source: usize,
    sink: usize,
    total: i32,
    failed: Vec<i32>,
    end: usize,
    receive: Vec<usize>,
}
impl Network {
    fn new(nums: &[Num], links: &[Edge]) -> Self {
        let n = nums.len();
        let mut net = Self {
            arcs: vec![vec![]; 2 * n + 2],
            to: vec![],
            cap: vec![],
            prev: vec![NONE; 2 * n + 2],
            source: 2 * n,
            sink: 2 * n + 1,
            total: 0,
            failed: vec![],
            end: 0,
            receive: nums
                .iter()
                .map(|num| if num.unknown { num.id } else { n + num.id })
                .collect(),
        };
        for e in links {
            net.add(e.from, net.receive[e.to], e.limit);
            net.add(e.to, net.receive[e.from], e.limit);
        }
        for num in nums {
            if !num.unknown && num.remain != 0 {
                net.total += num.remain;
                net.add(net.source, num.id, num.remain);
                net.add(n + num.id, net.sink, num.remain);
            }
        }
        net
    }
    fn add(&mut self, u: usize, v: usize, cap: i32) {
        self.arcs[u].push(self.to.len());
        self.arcs[v].push(self.to.len() + 1);
        self.to.extend([v, u]);
        self.cap.extend([cap, 0]);
    }
    fn augment(&mut self, res: &mut [i32], start: usize, end: usize) -> bool {
        self.prev.fill(NONE);
        self.prev[start] = NONE - 1;
        let mut q = vec![start];
        let mut i = 0;
        while i < q.len() {
            let u = q[i];
            i += 1;
            for &a in &self.arcs[u] {
                let v = self.to[a];
                if res[a] == 0 || self.prev[v] != NONE {
                    continue;
                }
                self.prev[v] = a;
                if v == end {
                    let mut j = end;
                    while j != start {
                        let k = self.prev[j];
                        res[k] -= 1;
                        res[k ^ 1] += 1;
                        j = self.to[k ^ 1];
                    }
                    return true;
                }
                q.push(v);
            }
        }
        self.failed = res.to_vec();
        self.end = end;
        false
    }
    fn boundary_sides(&self) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let n = self.source / 2;
        let hints: Vec<_> = (0..n)
            .filter(|&i| (self.prev[i] != NONE) != (self.prev[self.receive[i]] != NONE))
            .collect();
        let mut seen = vec![false; self.arcs.len()];
        let mut q = vec![self.end];
        seen[self.end] = true;
        let mut i = 0;
        while i < q.len() {
            let u = q[i];
            i += 1;
            for &a in &self.arcs[u] {
                let v = self.to[a];
                if self.failed[a ^ 1] != 0 && !seen[v] {
                    seen[v] = true;
                    q.push(v);
                }
            }
        }
        let other: Vec<_> = (0..n)
            .filter(|&i| seen[i] != seen[self.receive[i]])
            .collect();
        let reverse = other.len() < hints.len();
        let ids = if reverse { other } else { hints };
        let mut blue = vec![];
        let mut orange = vec![];
        for &id in &ids {
            if if reverse {
                !seen[id]
            } else {
                self.prev[id] != NONE
            } {
                blue.push(id);
            } else {
                orange.push(id);
            }
        }
        (ids, blue, orange)
    }
    fn boundary(&self) -> Vec<usize> {
        self.boundary_sides().0
    }
    fn distribute(&mut self, blocked: &[usize]) -> Option<Vec<i32>> {
        let mut res = self.cap.clone();
        for &i in blocked {
            res[4 * i] = 0;
            res[4 * i + 2] = 0;
        }
        for _ in 0..self.total {
            if !self.augment(&mut res, self.source, self.sink) {
                return None;
            }
        }
        Some(res)
    }
    fn allows(&mut self, base: &[i32], i: usize, count: i32) -> bool {
        let mut res = base.to_vec();
        for a in [4 * i, 4 * i + 2] {
            let delta = count - res[a + 1];
            res[a] = 0;
            res[a + 1] = 0;
            let k = if delta > 0 { a } else { a + 1 };
            for _ in 0..delta.abs() {
                if !self.augment(&mut res, self.to[k], self.to[k ^ 1]) {
                    return false;
                }
            }
        }
        true
    }
}
#[derive(Clone)]
struct Bounds {
    min: i32,
    max: i32,
    hints: Option<Vec<usize>>,
}
type Ranges = (Vec<usize>, Option<Vec<Bounds>>, Vec<Value>);
fn ranges(net: &mut Network, links: &[Edge], cross: &[Vec<usize>], excluded: &[usize]) -> Ranges {
    let mut blocked = excluded.to_vec();
    let mut support = vec![];
    let mut transitions = vec![];
    fn include(s: &mut Vec<usize>, e: Edge) {
        insert(s, e.from);
        insert(s, e.to);
    }
    for &i in excluded {
        include(&mut support, links[i]);
    }
    loop {
        let Some(base) = net.distribute(&blocked) else {
            for id in net.boundary() {
                insert(&mut support, id);
            }
            return (support, None, transitions);
        };
        let mut bounds = vec![];
        let mut changed = false;
        for (i, &e) in links.iter().enumerate() {
            if blocked.contains(&i) {
                bounds.push(Bounds {
                    min: 0,
                    max: 0,
                    hints: None,
                });
                continue;
            }
            let min = i32::from(!net.allows(&base, i, 0));
            let hints = (min != 0).then(|| net.boundary());
            let max = if net.allows(&base, i, e.limit) {
                e.limit
            } else {
                e.limit - 1
            };
            let mut evidence = hints.clone();
            if max < e.limit {
                evidence.get_or_insert_with(Vec::new).extend(net.boundary());
            }
            if min > max {
                include(&mut support, e);
                for id in evidence.into_iter().flatten() {
                    insert(&mut support, id);
                }
                return (support, None, transitions);
            }
            bounds.push(Bounds {
                min,
                max,
                hints: evidence,
            });
            if min != 0 {
                for &j in &cross[i] {
                    if blocked.contains(&j) {
                        continue;
                    }
                    blocked.push(j);
                    include(&mut support, e);
                    include(&mut support, links[j]);
                    transitions.push(reason("propagation",json!([]),json!({"forced":[[e.from,e.to]],"blocked":[[links[j].from,links[j].to]],"blue":hints.clone().unwrap_or_default()})));
                    for &id in hints.iter().flatten() {
                        insert(&mut support, id);
                    }
                    changed = true;
                }
            }
            if changed {
                break;
            }
        }
        if !changed {
            return (support, Some(bounds), transitions);
        }
    }
}
pub(crate) fn balance(nums: &[Num], adj: &[[usize; 4]]) -> Option<(Move, usize)> {
    let mut links = vec![];
    for n in nums {
        for d in [2, 3] {
            if adj[n.id][d] != NONE && !(n.unknown && nums[adj[n.id][d]].unknown) {
                links.push(edge(nums, n.id, d));
            }
        }
    }
    if links.is_empty() {
        return None;
    }
    let mut net = Network::new(nums, &links);
    let base = net.distribute(&[])?;
    let movement = |i: usize,
                    min: i32,
                    max: i32,
                    kind,
                    hints: Vec<usize>,
                    mut reasons: Vec<Value>,
                    net: &Network| {
        let e = links[i];
        let mut checked = vec![e.from, e.to];
        checked.extend(&hints);
        checked.sort_unstable();
        checked.dedup();
        let pair = |i: usize| [links[i].from, links[i].to];
        if kind == 5 {
            let rejected = if min > 0 { 0 } else { links[i].limit };
            reasons.push(reason(
                "allocation",
                json!([rejected]),
                json!({"candidates":[pair(i)],"blue":hints}),
            ));
            let (_, blue, orange) = net.boundary_sides();
            let mut sign = vec![0; nums.len()];
            for &id in &blue {
                sign[id] = 1;
            }
            for &id in &orange {
                sign[id] = -1;
            }
            let sum = |ids: &[usize]| ids.iter().map(|&id| nums[id].remain).sum::<i32>();
            let mut maximum = 0;
            let mut candidates = vec![];
            for (k, link) in links.iter().enumerate() {
                let weight = sign[link.from] + sign[link.to];
                maximum += if k == i {
                    weight * rejected
                } else {
                    weight.max(0) * link.limit
                };
                if weight > 0 && k != i {
                    candidates.push(pair(k));
                }
            }
            let white: Vec<_> = links
                .iter()
                .filter(|e| {
                    (nums[e.from].unknown || nums[e.to].unknown)
                        && (sign[e.from] != 0 || sign[e.to] != 0)
                })
                .collect();
            if !white.is_empty() {
                let positive = white
                    .iter()
                    .filter(|e| sign[e.from] + sign[e.to] > 0)
                    .count();
                reasons.push(reason("whiteExits",json!([positive,white.len()-positive]),json!({"blue":blue,"orange":orange,"candidates":white.iter().map(|e|[e.from,e.to]).collect::<Vec<_>>()})));
            }
            if sum(&blue) - sum(&orange) > maximum {
                reasons.push(reason("shortage",json!([sum(&blue),sum(&orange),maximum]),if rejected>0{json!({"blue":blue,"orange":orange,"candidates":candidates,"forced":[pair(i)]})}else{json!({"blue":blue,"orange":orange,"candidates":candidates,"blocked":[pair(i)]})}));
            }
        }
        reasons.push(reason(
            "result",
            json!([min, max]),
            if min > 0 {
                json!({"forced":[pair(i)]})
            } else if max > 0 {
                json!({"candidates":[pair(i)]})
            } else {
                json!({"blocked":[pair(i)]})
            },
        ));
        (
            Move {
                edge: e,
                min,
                max,
                checked,
                crossing: false,
                reasons,
            },
            kind,
        )
    };
    for (i, e) in links.iter().enumerate() {
        if !net.allows(&base, i, 0) {
            return Some(movement(i, 1, e.limit, 5, net.boundary(), vec![], &net));
        }
        if !net.allows(&base, i, e.limit) {
            return Some(movement(i, 0, e.limit - 1, 5, net.boundary(), vec![], &net));
        }
    }
    let cross = intersections(nums, &links);
    let mut cache: Vec<(Vec<usize>, Ranges)> = vec![];
    let mut excluding = |indices: &[usize]| {
        if let Some((_, r)) = cache.iter().find(|(k, _)| k == indices) {
            return r.clone();
        }
        let r = ranges(&mut net, &links, &cross, indices);
        cache.push((indices.to_vec(), r.clone()));
        r
    };
    for (i, others) in cross.iter().enumerate() {
        if others.is_empty() || (others.len() == 1 && others[0] < i && cross[others[0]].len() == 1)
        {
            continue;
        }
        let (sa, a, ta) = excluding(&[i]);
        let (sb, b, tb) = excluding(others);
        if a.is_none() && b.is_none() {
            return None;
        }
        for (j, e) in links.iter().enumerate() {
            let l = a.as_ref().map(|v| &v[j]);
            let r = b.as_ref().map(|v| &v[j]);
            let min = l
                .map_or(i32::MAX, |v| v.min)
                .min(r.map_or(i32::MAX, |v| v.min));
            let max = l.map_or(-1, |v| v.max).max(r.map_or(-1, |v| v.max));
            if min != 0 || max < e.limit {
                let mut hints = sa.clone();
                hints.extend(&sb);
                if let Some(l) = l {
                    hints.extend(l.hints.iter().flatten());
                }
                if let Some(r) = r {
                    hints.extend(r.hints.iter().flatten());
                }
                let pair = |i: usize| [links[i].from, links[i].to];
                let mut reasons = vec![reason(
                    "alternatives",
                    json!([]),
                    json!({"candidates":[pair(i)],"blocked":others.iter().map(|&j|pair(j)).collect::<Vec<_>>()}),
                )];
                for (excluded, support, transitions, bound) in
                    [(vec![i], sa, ta, l), (others.clone(), sb, tb, r)]
                {
                    reasons.push(reason("omit",json!([bound.is_some()]),json!({"blocked":excluded.iter().map(|&i|pair(i)).collect::<Vec<_>>(),"blue":support})));
                    reasons.extend(transitions);
                    if let Some(b) = bound {
                        reasons.push(reason(
                            "interval",
                            json!([b.min, b.max]),
                            if let Some(h) = &b.hints {
                                json!({"candidates":[pair(j)],"blue":h})
                            } else {
                                json!({"candidates":[pair(j)]})
                            },
                        ));
                    }
                }
                return Some(movement(j, min, max, 6, hints, reasons, &net));
            }
        }
    }
    None
}

pub(crate) fn intersections(nums: &[Num], links: &[Edge]) -> Vec<Vec<usize>> {
    let mut cross = vec![vec![]; links.len()];
    for (i, h) in links.iter().enumerate().filter(|(_, e)| e.dir == 2) {
        let a = &nums[h.from];
        let b = &nums[h.to];
        for (j, v) in links.iter().enumerate().filter(|(_, e)| e.dir == 3) {
            let c = &nums[v.from];
            let d = &nums[v.to];
            if a.x < c.x && c.x < b.x && c.y < a.y && a.y < d.y {
                cross[i].push(j);
                cross[j].push(i);
            }
        }
    }
    cross
}
