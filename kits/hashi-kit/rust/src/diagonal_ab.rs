// DiagonalAB.ts
use crate::{
    color_balance::{self, Move},
    insert,
    num::Num,
    number_reasons::reason,
    wide_balance, DIRS, NEXT, NONE, OPP,
};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Arm {
    index: usize,
    to: usize,
    limit: i32,
}
struct Region {
    donors: Vec<usize>,
    need: i32,
    arms: Vec<Arm>,
}
struct Proof {
    parents: Vec<usize>,
    rows: Vec<Value>,
}
pub(crate) struct Diagonal<'a> {
    nums: &'a [Num],
    pub links: Vec<color_balance::Edge>,
    pub cross: Vec<Vec<usize>>,
    arms: Vec<Vec<Arm>>,
    regions: Vec<Region>,
    proofs: Vec<Proof>,
    bans: HashMap<usize, usize>,
    required: HashMap<usize, usize>,
    destinations: HashMap<usize, Vec<[usize; 2]>>,
    opposite: Vec<(usize, [usize; 2])>,
}
impl<'a> Diagonal<'a> {
    fn key(&self, i: usize, j: usize) -> usize {
        i.min(j) * self.links.len() + i.max(j)
    }
    fn pair(&self, i: usize) -> [usize; 2] {
        [self.links[i].from, self.links[i].to]
    }
    fn pair_key(&self, k: usize) -> [[usize; 2]; 2] {
        [
            self.pair(k / self.links.len()),
            self.pair(k % self.links.len()),
        ]
    }
    fn add_proof(&mut self, p: Proof) -> usize {
        let id = self.proofs.len();
        self.proofs.push(p);
        id
    }
    fn require_pair(&mut self, i: usize, j: usize, p: Proof) {
        let k = self.key(i, j);
        if self.required.contains_key(&k) {
            return;
        }
        let proof = self.add_proof(p);
        self.required.insert(k, proof);
        for [x, y] in self.destinations.get(&k).cloned().unwrap_or_default() {
            let key = self.key(x, y);
            if self.bans.contains_key(&key) {
                continue;
            }
            let row = reason(
                "diagonalPair",
                json!([]),
                json!({"candidates":[self.pair(i),self.pair(j)],"blocked":[self.pair(x),self.pair(y)]}),
            );
            let id = self.add_proof(Proof {
                parents: vec![proof],
                rows: vec![row],
            });
            self.bans.insert(key, id);
        }
    }
    pub fn new(nums: &'a [Num], adj: &[[usize; 4]]) -> Option<Self> {
        let mut links = vec![];
        let mut arms = vec![vec![]; nums.len()];
        for n in nums {
            for dir in [2, 3] {
                if adj[n.id][dir] == NONE {
                    continue;
                }
                let e = color_balance::edge(nums, n.id, dir);
                let index = links.len();
                links.push(e);
                arms[n.id].push(Arm {
                    index,
                    to: e.to,
                    limit: e.limit,
                });
                arms[e.to].push(Arm {
                    index,
                    to: n.id,
                    limit: e.limit,
                });
            }
        }
        let cross = wide_balance::intersections(nums, &links);
        if cross.iter().all(Vec::is_empty) {
            return None;
        }
        let key = |i: usize, j: usize| i.min(j) * links.len() + i.max(j);
        let mut destinations: HashMap<usize, Vec<[usize; 2]>> = HashMap::new();
        for list in &arms {
            for a in list {
                for b in list {
                    let i = a.index;
                    let j = b.index;
                    if links[i].dir != 2 || links[j].dir != 3 {
                        continue;
                    }
                    for &a in &cross[i] {
                        for &b in &cross[j] {
                            destinations.entry(key(a, b)).or_default().push([i, j]);
                        }
                    }
                }
            }
        }
        if destinations.is_empty() {
            return None;
        }
        let mut opposite = vec![];
        for list in &arms {
            if list.len() != 4 {
                continue;
            }
            for a in list {
                for b in list {
                    let i = a.index;
                    let j = b.index;
                    if links[i].dir != 2 || links[j].dir != 3 {
                        continue;
                    }
                    let rest: Vec<_> = list
                        .iter()
                        .filter(|a| a.index != i && a.index != j)
                        .map(|a| a.index)
                        .collect();
                    opposite.push((key(i, j), [rest[0], rest[1]]));
                }
            }
        }
        let mut g = Self {
            nums,
            links,
            cross,
            arms,
            regions: vec![],
            proofs: vec![],
            bans: HashMap::new(),
            required: HashMap::new(),
            destinations,
            opposite,
        };
        for n in nums {
            if n.unknown || n.remain == 0 {
                continue;
            }
            let id = n.id;
            g.regions.push(Region {
                donors: vec![id],
                need: n.remain,
                arms: g.arms[id].clone(),
            });
            for d in DIRS {
                if n.min1(d) != 2 {
                    continue;
                }
                let a = g.arms[id].iter().find(|a| a.to == adj[id][d]);
                let b = g.arms[id].iter().find(|a| a.to == adj[id][NEXT[d]]);
                let (Some(a), Some(b)) = (a, b) else {
                    continue;
                };
                let min = n.remain - n.limits[OPP[d]] - n.limits[NEXT[OPP[d]]];
                if min <= 0 {
                    continue;
                }
                let (i, j) = (a.index, b.index);
                g.require_pair(
                    i,
                    j,
                    Proof {
                        parents: vec![],
                        rows: vec![reason(
                            "diagonal",
                            json!([false, min]),
                            json!({"blue":[id],"candidates":[g.pair(i),g.pair(j)]}),
                        )],
                    },
                );
            }
        }
        for n in nums {
            if n.unknown || n.remain == 0 {
                continue;
            }
            let id = n.id;
            let mut others = vec![];
            for a in &g.arms[id] {
                for b in &g.arms[a.to] {
                    let to = b.to;
                    if to > id && !nums[to].unknown && !adj[id].contains(&to) {
                        insert(&mut others, to);
                    }
                }
            }
            for j in others {
                let mut arms = g.arms[id].clone();
                arms.extend(&g.arms[j]);
                g.regions.push(Region {
                    donors: vec![id, j],
                    need: n.remain + nums[j].remain,
                    arms,
                });
            }
        }
        loop {
            let previous = g.bans.len();
            for r in 0..g.regions.len() {
                let list = g.regions[r].arms.clone();
                for (i, a) in list.iter().enumerate() {
                    for b in &list[..i] {
                        let k = g.key(a.index, b.index);
                        if g.required.contains_key(&k)
                            || (!g.destinations.contains_key(&k)
                                && !g.opposite.iter().any(|(id, _)| *id == k))
                        {
                            continue;
                        }
                        if let Some(p) = g.shortage(&g.regions[r], &[a.index, b.index], true) {
                            g.require_pair(a.index, b.index, p);
                        }
                    }
                }
            }
            for (k, [x, y]) in g.opposite.clone() {
                let Some(&source) = g.required.get(&k) else {
                    continue;
                };
                let key = g.key(x, y);
                if g.bans.contains_key(&key) {
                    continue;
                }
                let i = k / g.links.len();
                let j = k % g.links.len();
                for (a, b) in [(x, y), (y, x)] {
                    let (Some(&first), Some(&second)) =
                        (g.bans.get(&g.key(i, a)), g.bans.get(&g.key(j, b)))
                    else {
                        continue;
                    };
                    let row = reason(
                        "diagonalMerge",
                        json!([]),
                        json!({"candidates":[g.pair(i),g.pair(j)],"blocked":[g.pair(a),g.pair(b)]}),
                    );
                    let proof = g.add_proof(Proof {
                        parents: vec![source, first, second],
                        rows: vec![row],
                    });
                    g.bans.insert(key, proof);
                    break;
                }
            }
            if previous == g.bans.len() {
                break;
            }
        }
        Some(g)
    }
    fn shortage(&self, r: &Region, omitted: &[usize], use_bans: bool) -> Option<Proof> {
        let rest: Vec<_> = r
            .arms
            .iter()
            .copied()
            .filter(|a| !omitted.contains(&a.index))
            .collect();
        let mut receivers = vec![];
        for a in &rest {
            insert(&mut receivers, a.to);
        }
        let mut c = Capacity {
            graph: self,
            region: r,
            rest: &rest,
            parents: vec![],
            physical: vec![],
            tight: false,
            use_bans,
        };
        let max = c.capacity((1 << rest.len()) - 1);
        if max >= r.need {
            return None;
        }
        let mut rows: Vec<_> = c
            .physical
            .iter()
            .map(|&k| {
                reason(
                    "exclusive",
                    json!([]),
                    json!({"candidates":self.pair_key(k)}),
                )
            })
            .collect();
        rows.push(reason("diagonalAB",json!([r.need,max,c.tight]),json!({"blue":r.donors,"orange":receivers,"candidates":omitted.iter().map(|&i|self.pair(i)).collect::<Vec<_>>()})));
        Some(Proof {
            parents: c.parents,
            rows,
        })
    }
    fn explain(&self, p: &Proof) -> Vec<Value> {
        fn append(
            g: &Diagonal,
            p: &Proof,
            depths: &mut [Option<usize>],
            reasons: &mut Vec<Value>,
        ) -> usize {
            let mut parents = vec![];
            for &id in &p.parents {
                insert(&mut parents, id);
            }
            let mut prior = 0;
            for id in parents.iter().copied() {
                let depth = if let Some(v) = depths[id] {
                    v
                } else {
                    let v = append(g, &g.proofs[id], depths, reasons);
                    depths[id] = Some(v);
                    v
                };
                prior = prior.max(depth);
            }
            let mut rows = p.rows.clone();
            let row = rows.last_mut().unwrap();
            let pair = row["kind"] == "diagonalPair";
            let depth = if pair { prior } else { prior + 1 };
            if depth > 1 && !pair {
                row["derivation"] = json!({"depth":depth,"merged":parents.len()>=2});
            }
            reasons.extend(rows);
            depth
        }
        let mut reasons = vec![];
        append(self, p, &mut vec![None; self.proofs.len()], &mut reasons);
        reasons
    }
    pub fn conflict(&self, [a, b]: [usize; 2], [c, d]: [usize; 2]) -> Option<Vec<Value>> {
        let i = self.arms.get(a)?.iter().find(|e| e.to == b)?.index;
        let j = self.arms.get(c)?.iter().find(|e| e.to == d)?.index;
        let p = *self.bans.get(&self.key(i, j))?;
        Some(self.explain(&self.proofs[p]))
    }
    pub fn movement(&self, regions_ab: &[Vec<(usize, usize)>]) -> Option<Move> {
        for r in &self.regions {
            if !r.arms.iter().any(|a| {
                r.arms
                    .iter()
                    .any(|b| self.bans.contains_key(&self.key(a.index, b.index)))
            }) {
                continue;
            }
            for a in &r.arms {
                let index = a.index;
                let Some(proof) = self.shortage(r, &[index], true) else {
                    continue;
                };
                if proof.parents.is_empty() || self.shortage(r, &[index], false).is_some() {
                    continue;
                }
                let mut reasons = self.explain(&proof);
                reasons.push(reason(
                    "result",
                    json!([1, self.links[index].limit]),
                    json!({"forced":[self.pair(index)]}),
                ));
                return Some(with_support(Move {
                    edge: self.links[index],
                    min: 1,
                    max: self.links[index].limit,
                    checked: vec![],
                    crossing: false,
                    reasons,
                }));
            }
        }
        if !self.bans.is_empty() {
            for colors in regions_ab {
                if let Some(m) = color_balance::region_balance_conflict(
                    self.nums,
                    colors,
                    Some(&|a, b| self.conflict(a, b)),
                ) {
                    return Some(with_support(m));
                }
            }
        }
        None
    }
}
pub(crate) fn with_support(mut m: Move) -> Move {
    for row in &m.reasons {
        for key in ["blue", "orange", "candidates", "blocked"] {
            if let Some(values) = row[key].as_array() {
                for v in values {
                    if let Some(ids) = v.as_array() {
                        for id in ids {
                            insert(&mut m.checked, id.as_u64().unwrap() as usize);
                        }
                    } else {
                        insert(&mut m.checked, v.as_u64().unwrap() as usize);
                    }
                }
            }
        }
    }
    m.checked.sort_unstable();
    m.crossing = m.reasons.iter().any(|r| r["kind"] == "exclusive");
    m
}
struct Capacity<'a, 'b> {
    graph: &'a Diagonal<'b>,
    region: &'a Region,
    rest: &'a [Arm],
    parents: Vec<usize>,
    physical: Vec<usize>,
    tight: bool,
    use_bans: bool,
}
impl Capacity<'_, '_> {
    fn capacity(&mut self, mask: usize) -> i32 {
        let mut incoming: Vec<(usize, i32)> = vec![];
        for (i, a) in self.rest.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            for (j, b) in self.rest[..i].iter().enumerate() {
                if mask & (1 << j) == 0 {
                    continue;
                }
                let k = self.graph.key(a.index, b.index);
                if let Some(&p) = self.graph.bans.get(&k).filter(|_| self.use_bans) {
                    insert(&mut self.parents, p);
                } else if self.graph.cross[a.index].contains(&b.index) {
                    insert(&mut self.physical, k);
                } else {
                    continue;
                }
                let left = self.capacity(mask ^ (1 << i));
                if left >= self.region.need {
                    return left;
                }
                return left.max(self.capacity(mask ^ (1 << j)));
            }
            if let Some((_, count)) = incoming.iter_mut().find(|(id, _)| *id == a.to) {
                *count += a.limit;
            } else {
                incoming.push((a.to, a.limit));
            }
        }
        let nums = self.graph.nums;
        let mut sum = 0;
        let mut full = true;
        for &(id, count) in &incoming {
            sum += nums[id].remain.min(count);
            full &= count >= nums[id].remain;
        }
        if sum == self.region.need && full {
            let mut inside = self.region.donors.clone();
            for &(id, _) in &incoming {
                insert(&mut inside, id);
            }
            if inside.len() < nums.len()
                && inside.iter().all(|&id| {
                    DIRS.into_iter()
                        .all(|d| nums[id].hands[d] == 0 || inside.contains(&nums[id].adj[d]))
                })
            {
                self.tight = true;
                return sum - 1;
            }
        }
        sum
    }
}
