// TrialOrder.ts
use crate::{
    insert,
    num::Num,
    number_reasons::reason,
    route_capacity::{self, Edge},
    NONE, OPP,
};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrialEdge {
    pub a: usize,
    pub b: usize,
    pub dir: usize,
}
impl TrialEdge {
    fn touches(self, id: usize) -> bool {
        self.a == id || self.b == id
    }
}
struct Open {
    edge: Edge,
    hands: i32,
}
struct Graph {
    edges: Vec<Open>,
    incident: Vec<Vec<usize>>,
    remaining: Vec<i32>,
    white: Vec<bool>,
}
#[derive(Clone)]
pub(crate) struct Ranked {
    pub candidate: TrialEdge,
    pub reasons: Vec<Value>,
}
struct Priority {
    shortage: bool,
    points: i32,
    reasons: Vec<Value>,
}
impl Graph {
    fn pair(&self, i: usize) -> [usize; 2] {
        self.edges[i].edge.pair()
    }
    fn pairs(&self, ids: &[usize]) -> Vec<[usize; 2]> {
        ids.iter().map(|&i| self.pair(i)).collect()
    }
    fn priority(&self, ban: usize, previous: Option<TrialEdge>) -> Priority {
        let e = &self.edges[ban].edge;
        let mut drawn = vec![0; self.edges.len()];
        let mut used = vec![0; self.remaining.len()];
        let mut used_order = vec![];
        let mut affected = vec![e.a, e.b];
        let mut walls = vec![];
        let mut shortage = false;
        let mut reasons = vec![];
        for id in e.pair() {
            if self.white[id] {
                continue;
            }
            let others: Vec<_> = self.incident[id]
                .iter()
                .copied()
                .filter(|&i| i != ban)
                .collect();
            let slack = others
                .iter()
                .map(|&i| self.edges[i].edge.limit)
                .sum::<i32>()
                - self.remaining[id];
            if slack < 0 {
                shortage = true;
                continue;
            }
            for i in others {
                let other = &self.edges[i];
                let count = other.edge.limit - slack;
                if count <= 0 {
                    continue;
                }
                drawn[i] = count;
                if other.hands == 0 {
                    walls.push(i);
                }
                for end in other.edge.pair() {
                    used[end] += count;
                    insert(&mut used_order, end);
                    insert(&mut affected, end);
                }
            }
        }
        let left = |id: usize| self.remaining[id] - used[id];
        let mut blocked = vec![];
        let mut blockers = vec![vec![]; self.remaining.len()];
        for &wall in &walls {
            for &i in &self.edges[wall].edge.crosses {
                if i == ban {
                    continue;
                }
                insert(&mut blocked, i);
                for id in self.pair(i) {
                    insert(&mut affected, id);
                    insert(&mut blockers[id], wall);
                }
            }
        }
        let mut points = (walls.len() + 2 * blocked.len()) as i32;
        if !walls.is_empty() {
            reasons.push(reason(
                "trialBonus",
                json!(["walls", walls.len()]),
                json!({"forced":self.pairs(&walls)}),
            ));
        }
        if !blocked.is_empty() {
            reasons.push(reason(
                "trialBonus",
                json!(["cross", 2 * blocked.len()]),
                json!({"forced":self.pairs(&walls),"blocked":self.pairs(&blocked)}),
            ));
        }
        let mut exhausted = vec![];
        let mut full = vec![];
        let mut ends = vec![];
        let mut near = vec![];
        for &id in &used_order {
            if left(id) != 0 {
                continue;
            }
            full.push(id);
            if e.a == id || e.b == id {
                points += 2;
                ends.push(id);
            } else {
                points += 3;
                near.push(id);
            }
            for &i in &self.incident[id] {
                if i == ban || blocked.contains(&i) || drawn[i] == self.edges[i].edge.limit {
                    continue;
                }
                insert(&mut exhausted, i);
                for other in self.pair(i) {
                    insert(&mut affected, other);
                }
            }
        }
        points += exhausted.len() as i32;
        if !ends.is_empty() {
            reasons.push(reason(
                "trialBonus",
                json!(["end", 2 * ends.len()]),
                json!({"blue":ends}),
            ));
        }
        if !near.is_empty() {
            reasons.push(reason(
                "trialBonus",
                json!(["near", 3 * near.len()]),
                json!({"blue":near}),
            ));
        }
        if !exhausted.is_empty() {
            reasons.push(reason(
                "trialBonus",
                json!(["closed", exhausted.len()]),
                json!({"blue":full,"blocked":self.pairs(&exhausted)}),
            ));
        }
        for id in affected {
            if self.white[id] {
                continue;
            }
            let need = left(id);
            let mut available = 0;
            for &i in &self.incident[id] {
                if i == ban || blocked.contains(&i) {
                    continue;
                }
                let f = &self.edges[i].edge;
                available += (f.limit - drawn[i]).min(left(f.a + f.b - id));
            }
            let slack = available - need;
            if need < 0 || slack < 0 {
                shortage = true;
            }
            if need <= 0 || slack > 1 || blockers[id].is_empty() {
                continue;
            }
            let cuts = &blockers[id];
            if cuts.iter().any(|&h| {
                let h = &self.edges[h].edge;
                h.dir == 2
                    && cuts.iter().any(|&v| {
                        let v = &self.edges[v].edge;
                        v.dir == 3 && [v.a, v.b].iter().any(|id| *id == h.a || *id == h.b)
                    })
            }) {
                let bonus = if slack <= 0 { 5 } else { 2 };
                points += bonus;
                let excluded: Vec<_> = self.incident[id]
                    .iter()
                    .copied()
                    .filter(|i| blocked.contains(i))
                    .collect();
                reasons.push(reason("trialBonus",json!(["corner",bonus,slack]),json!({"orange":[id],"forced":self.pairs(cuts),"blocked":self.pairs(&excluded)})));
            }
        }
        if self.edges[ban].hands == 1 && previous.is_some_and(|p| p.touches(e.a) && p.touches(e.b))
        {
            points += 5;
            reasons.push(reason(
                "trialBonus",
                json!(["second", 5]),
                json!({"candidates":[e.pair()]}),
            ));
        }
        Priority {
            shortage,
            points,
            reasons,
        }
    }
}
pub(crate) fn order(
    nums: &[Num],
    candidates: Vec<TrialEdge>,
    previous: Option<TrialEdge>,
) -> Vec<Ranked> {
    let mut edges = vec![];
    let mut incident = vec![vec![]; nums.len()];
    for n in nums {
        for dir in [2, 3] {
            let b = n.adj[dir];
            if b == NONE {
                continue;
            }
            let limit = n
                .remain
                .min(nums[b].remain)
                .min(n.limits[dir])
                .min(nums[b].limits[OPP[dir]]);
            if limit <= 0 {
                continue;
            }
            incident[n.id].push(edges.len());
            incident[b].push(edges.len());
            edges.push(Edge {
                a: n.id,
                b,
                dir,
                limit,
                crosses: vec![],
            });
        }
    }
    route_capacity::index_crossings(nums, &mut edges);
    let g = Graph {
        edges: edges
            .into_iter()
            .map(|edge| Open {
                hands: nums[edge.a].hands[edge.dir],
                edge,
            })
            .collect(),
        incident,
        remaining: nums.iter().map(|n| n.remain).collect(),
        white: nums.iter().map(|n| n.unknown).collect(),
    };
    let mut ranked: Vec<_> = candidates
        .into_iter()
        .map(|c| {
            let edge = g.incident[c.a]
                .iter()
                .copied()
                .find(|&i| g.pair(i).contains(&c.b));
            let priority = edge.map_or(
                Priority {
                    shortage: false,
                    points: -1,
                    reasons: vec![],
                },
                |i| g.priority(i, previous),
            );
            (c, edge, priority)
        })
        .collect();
    ranked.sort_by_key(|(_, _, p)| std::cmp::Reverse((p.shortage, p.points)));
    ranked
        .iter()
        .enumerate()
        .map(|(i, (candidate, edge, p))| {
            let mut reasons = vec![];
            if let Some(edge) = edge {
                reasons.push(reason(
                    "trialRank",
                    json!([i + 1, ranked.len(), p.points, p.shortage]),
                    json!({"candidates":[g.pair(*edge)]}),
                ));
                reasons.extend(p.reasons.clone());
                let mut other = vec![];
                for j in [0, 1, 2, 3, 4, i.wrapping_sub(1), i + 1] {
                    insert(&mut other, j);
                }
                for j in other {
                    if j == i {
                        continue;
                    }
                    if let Some((_, Some(e), p)) = ranked.get(j) {
                        reasons.push(reason(
                            "trialOther",
                            json!([j + 1, p.points, p.shortage]),
                            json!({"candidates":[g.pair(*e)]}),
                        ));
                    }
                }
            }
            Ranked {
                candidate: *candidate,
                reasons,
            }
        })
        .collect()
}
