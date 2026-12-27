// WhiteHints.ts, WhiteTrialProof.ts (default connectivity, all white hints required)
use crate::{
    num::Num,
    number_reasons::reason,
    route_capacity::{self, Edge},
    NONE, OPP,
};
use serde_json::{json, Value};

#[derive(Clone)]
struct Bounds {
    lo: Vec<i32>,
    hi: Vec<i32>,
}
#[derive(Clone)]
pub(crate) struct Change {
    pub edge: Edge,
    pub add: i32,
    pub max: i32,
    pub code: &'static str,
    pub checked: Vec<usize>,
    pub reasons: Option<Vec<Value>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Unique,
    Multiple,
    Unknown,
    Impossible,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Crossing {
    existing: usize,
    required: usize,
    terminal: &'static str,
}
pub(crate) struct WhiteState {
    pub result: &'static str,
    pub changes: Vec<Change>,
    pub used_depth: u32,
    edges: Vec<Edge>,
    root: Bounds,
    crossing: Option<Crossing>,
}
struct Search<'a> {
    nums: &'a [Num],
    edges: Vec<Edge>,
    incident: Vec<Vec<usize>>,
    changes: Vec<Change>,
    budget: usize,
    used_depth: u32,
    candidates: Vec<usize>,
    crossing: Option<Crossing>,
    accepted: Option<&'a [Change]>,
    cursor: usize,
}
impl Search<'_> {
    fn tighten(
        &mut self,
        s: &mut Bounds,
        i: usize,
        [low, high]: [i32; 2],
        code: &'static str,
        checked: Vec<usize>,
        root: bool,
    ) -> Result<bool, ()> {
        let add = low - s.lo[i];
        if add == 0 && high == s.hi[i] {
            return Ok(false);
        }
        if root {
            let change = Change {
                edge: self.edges[i].clone(),
                add,
                max: high,
                code,
                checked,
                reasons: None,
            };
            if let Some(accepted) = self.accepted {
                if !accepted.get(self.cursor).is_some_and(|e| {
                    e.edge.a == change.edge.a
                        && e.edge.b == change.edge.b
                        && e.add == change.add
                        && e.max == change.max
                        && e.code == change.code
                        && e.checked == change.checked
                }) {
                    return Ok(false);
                }
                self.cursor += 1;
            }
            self.changes.push(change);
        }
        if low > 0 && s.lo[i] == 0 {
            if let Some(&existing) = self.edges[i].crosses.iter().find(|&&j| s.lo[j] > 0) {
                if root {
                    let both = code == "1H02"
                        && self.changes.iter().any(|c| {
                            c.edge.a == self.edges[existing].a
                                && c.edge.b == self.edges[existing].b
                                && c.add > 0
                                && c.code == "1H02"
                        });
                    self.crossing = Some(Crossing {
                        existing,
                        required: i,
                        terminal: if both { "9H1" } else { "9H2" },
                    });
                }
                return Err(());
            }
        }
        s.lo[i] = low;
        s.hi[i] = high;
        Ok(true)
    }
    fn propagate(&mut self, s: &mut Bounds, root: bool) -> Status {
        loop {
            let mut changed = false;
            for n in self.nums {
                if n.unknown {
                    continue;
                }
                let id = n.id;
                let hint = n.original;
                let min: i32 = self.incident[id].iter().map(|&i| s.lo[i]).sum();
                let max: i32 = self.incident[id].iter().map(|&i| s.hi[i]).sum();
                if hint < min || hint > max {
                    return Status::Impossible;
                }
                for i in self.incident[id].clone() {
                    let low = s.lo[i].max(hint - max + s.hi[i]);
                    let high = s.hi[i].min(hint - min + s.lo[i]);
                    let before = s.lo[i];
                    let other = if low > before {
                        max - s.hi[i]
                    } else {
                        min - before
                    };
                    match self.tighten(s, i, [low, high], "1H00", vec![id], root) {
                        Err(()) => return Status::Impossible,
                        Ok(false) => continue,
                        Ok(true) => changed = true,
                    }
                    if root && self.accepted.is_none() {
                        let pair = self.edges[i].pair();
                        let add = low - before;
                        let limit = high - before;
                        let marks = if add > 0 {
                            json!({"forced":[pair]})
                        } else if limit > 0 {
                            json!({"candidates":[pair]})
                        } else {
                            json!({"blocked":[pair]})
                        };
                        self.changes.last_mut().unwrap().reasons = Some(vec![
                            reason(
                                "degree",
                                json!([hint, other, add > 0]),
                                json!({"blue":[id],"candidates":[pair]}),
                            ),
                            reason("result", json!([add, limit]), marks),
                        ]);
                    }
                }
            }
            for i in 0..self.edges.len() {
                if s.lo[i] == 0 {
                    continue;
                }
                let pair = self.edges[i].pair();
                for j in self.edges[i].crosses.clone() {
                    if s.lo[j] > 0 {
                        return Status::Impossible;
                    }
                    changed |= self
                        .tighten(s, j, [0, 0], "1H01", pair.to_vec(), root)
                        .unwrap_or(false);
                }
            }
            if changed {
                continue;
            }
            if !s.hi.iter().any(|&v| v > 0) || self.nums.is_empty() {
                return Status::Impossible;
            }
            let adj: Vec<Vec<usize>> = self
                .incident
                .iter()
                .map(|row| row.iter().copied().filter(|&i| s.hi[i] > 0).collect())
                .collect();
            let links: Vec<_> = self.edges.iter().map(Edge::pair).collect();
            let (order, required) = route_capacity::bridges(&adj, &links, Some(0));
            if order.contains(&0) {
                return Status::Impossible;
            }
            for i in required {
                if s.lo[i] > 0 {
                    continue;
                }
                match self.tighten(s, i, [1, s.hi[i]], "1H02", links[i].to_vec(), root) {
                    Ok(v) => changed |= v,
                    Err(()) => return Status::Impossible,
                }
            }
            if !changed {
                return if s.lo == s.hi {
                    Status::Unique
                } else {
                    Status::Unknown
                };
            }
        }
    }
    fn search(&mut self, s: &mut Bounds, depth: u32, level: u32, root: bool) -> Status {
        let status = self.propagate(s, root);
        if status != Status::Unknown || depth == 0 || self.budget == 0 {
            return status;
        }
        let mut pos = 0;
        while pos < self.candidates.len() {
            let i = self.candidates[pos];
            pos += 1;
            if s.lo[i] == s.hi[i] {
                continue;
            }
            let mut possible = vec![];
            let mut solved = 0;
            for v in s.lo[i]..=s.hi[i] {
                if self.budget == 0 {
                    return Status::Unknown;
                }
                self.budget -= 1;
                self.used_depth = self.used_depth.max(level + 1);
                let mut child = s.clone();
                child.lo[i] = v;
                child.hi[i] = v;
                let result = self.search(&mut child, depth - 1, level + 1, false);
                if result == Status::Impossible {
                    continue;
                }
                if result == Status::Unique {
                    solved += 1;
                }
                if result == Status::Multiple || solved >= 2 {
                    return Status::Multiple;
                }
                possible.push(child);
            }
            if possible.is_empty() {
                return Status::Impossible;
            }
            let mut changed = false;
            for j in 0..self.edges.len() {
                let low = possible.iter().map(|s| s.lo[j]).min().unwrap();
                let high = possible.iter().map(|s| s.hi[j]).max().unwrap();
                match self.tighten(
                    s,
                    j,
                    [low, high],
                    "1H03",
                    self.edges[i].pair().to_vec(),
                    root,
                ) {
                    Ok(v) => changed |= v,
                    Err(()) => return Status::Impossible,
                }
            }
            if changed {
                let after = self.propagate(s, root);
                if after != Status::Unknown {
                    return after;
                }
                pos = 0;
            }
            if depth > 1 && !changed {
                break;
            }
        }
        Status::Unknown
    }
}
pub(crate) fn solve(nums: &[Num], max_depth: u32) -> WhiteState {
    solve_with(nums, max_depth, None, None)
}
fn solve_with(
    nums: &[Num],
    max_depth: u32,
    probe: Option<(usize, bool)>,
    accepted: Option<&[Change]>,
) -> WhiteState {
    let mut edges = vec![];
    let mut incident = vec![vec![]; nums.len()];
    let mut root = Bounds {
        lo: vec![],
        hi: vec![],
    };
    for n in nums {
        for dir in [2, 3] {
            let b = n.adj[dir];
            if b == NONE {
                continue;
            }
            let limit = n.limits[dir]
                .min(nums[b].limits[OPP[dir]])
                .min(n.remain)
                .min(nums[b].remain);
            incident[n.id].push(edges.len());
            incident[b].push(edges.len());
            edges.push(Edge {
                a: n.id,
                b,
                dir,
                limit,
                crosses: vec![],
            });
            root.lo.push(n.hands[dir]);
            root.hi.push(n.hands[dir] + limit);
        }
    }
    route_capacity::index_crossings(nums, &mut edges);
    let mut candidates: Vec<_> = (0..edges.len()).collect();
    candidates.sort_by_key(|&i| {
        let e = &edges[i];
        std::cmp::Reverse(
            (usize::from(!nums[e.a].unknown) + usize::from(!nums[e.b].unknown)) * (edges.len() + 1)
                + e.crosses.len(),
        )
    });
    let budget = 20000.min(2000000 / edges.len().max(1));
    if let Some((i, draw)) = probe {
        if draw {
            root.lo[i] += 1;
        } else {
            root.hi[i] = root.lo[i];
        }
    }
    let mut s = Search {
        nums,
        edges,
        incident,
        changes: vec![],
        budget,
        used_depth: 0,
        candidates,
        crossing: None,
        accepted,
        cursor: 0,
    };
    let mut status = Status::Unknown;
    for d in 0..=max_depth {
        if s.budget == 0 || status != Status::Unknown {
            break;
        }
        status = s.search(&mut root, d, 0, true);
    }
    if status == Status::Impossible && probe.is_none() {
        s.changes.clear();
    }
    WhiteState {
        result: match status {
            Status::Unique => "010",
            Status::Multiple => "093",
            Status::Unknown => "091",
            Status::Impossible => "9H0",
        },
        changes: s.changes,
        used_depth: s.used_depth,
        edges: s.edges,
        root,
        crossing: s.crossing,
    }
}

pub(crate) struct WhiteTrial {
    pub edge: Edge,
    pub draw: bool,
    pub conclusion: crate::board::Log,
    pub proof: Option<crate::thinking_cost::Proof>,
}
pub(crate) fn trial(
    nums: &[Num],
    state: &WhiteState,
    previous: Option<crate::trial_order::TrialEdge>,
) -> Option<WhiteTrial> {
    use crate::{
        blocked,
        board::{Branch, Log},
        insert, one,
        thinking_cost::{self, Proof, ProofStep},
        trial_order::{self, TrialEdge},
    };
    let candidates = state
        .edges
        .iter()
        .enumerate()
        .filter(|(i, _)| state.root.lo[*i] < state.root.hi[*i])
        .map(|(_, e)| TrialEdge {
            a: e.a,
            b: e.b,
            dir: e.dir,
        })
        .collect();
    let mut budget = 20000.min(2000000 / state.edges.len().max(1));
    for ranked in trial_order::order(nums, candidates, previous) {
        let e = ranked.candidate;
        let a = e.a;
        let b = e.b;
        let dir = e.dir;
        let index = state.edges.iter().position(|x| x.a == a && x.b == b)?;
        for draw in [false, true] {
            if budget == 0 {
                return None;
            }
            budget -= 1;
            let probe = Some((index, draw));
            let test = solve_with(nums, 0, probe, None);
            if test.result != "9H0" {
                continue;
            }
            let block = if state.root.lo[index] > 0 {
                vec![[0; 4]]
            } else {
                blocked(dir)
            };
            let assumption = if draw { "1T2S" } else { "1T1S" };
            let mut start = if draw {
                Log::new(assumption, vec![a, b], vec![a], vec![one(dir, 1)])
            } else {
                Log::new(assumption, vec![a, b], vec![a, b], block.clone())
            };
            start.reasons = Some(ranked.reasons.clone());
            let terminal = test.crossing.map_or("9H0", |c| c.terminal);
            let conflict=test.crossing.map(|c|reason("bridgeConflict",json!([terminal=="9H1"]),json!({"forced":[state.edges[c.existing].pair()],"blocked":[state.edges[c.required].pair()]})));
            let logs: Vec<_> = test
                .changes
                .iter()
                .map(|m| {
                    let e = &m.edge;
                    if m.add > 0
                        && test
                            .crossing
                            .is_some_and(|c| state.edges[c.required].pair() == e.pair())
                    {
                        let mut log = Log::new(m.code, m.checked.clone(), vec![e.a], vec![[0; 4]]);
                        log.reasons = conflict.clone().map(|r| vec![r]);
                        return log;
                    }
                    let mut log = if m.add > 0 {
                        Log::new(
                            m.code,
                            m.checked.clone(),
                            vec![e.a],
                            vec![one(e.dir, m.add)],
                        )
                    } else {
                        Log::new(
                            if m.max == 1 { "1H05" } else { m.code },
                            m.checked.clone(),
                            vec![e.a, e.b],
                            if m.max == 0 {
                                blocked(e.dir)
                            } else {
                                vec![[0; 4]]
                            },
                        )
                    };
                    log.reasons = m.reasons.clone();
                    log
                })
                .collect();
            let validate = |indices: &[usize]| {
                let chosen: Vec<_> = indices.iter().map(|&i| test.changes[i].clone()).collect();
                let replay = solve_with(nums, 0, probe, Some(&chosen));
                replay.result == "9H0"
                    && replay.changes.len() == chosen.len()
                    && replay.crossing == test.crossing
            };
            let mut kept: Vec<_> = (0..logs.len()).collect();
            let proof = if validate(&kept) {
                loop {
                    let mut changed = false;
                    for i in kept.clone().into_iter().rev() {
                        let trial: Vec<_> = kept.iter().copied().filter(|&j| i != j).collect();
                        if validate(&trial) {
                            kept = trial;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                let mut touched = if draw { vec![a, b] } else { vec![] };
                let mut steps = vec![];
                for &i in &kept {
                    let l = &logs[i];
                    let mut cost =
                        thinking_cost::hint(nums, l.checked.iter().chain(&l.targets).copied());
                    for &id in &cost.hints {
                        if !nums[id].unknown
                            && touched.contains(&id)
                            && !cost.adjusted.contains(&id)
                        {
                            cost.adjusted.push(id);
                            cost.cost += 1;
                        }
                    }
                    let m = &test.changes[i];
                    if m.add > 0 {
                        insert(&mut touched, m.edge.a);
                        insert(&mut touched, m.edge.b);
                    }
                    steps.push(ProofStep {
                        index: i,
                        cost: cost.cost,
                        hints: cost.hints,
                        adjusted: cost.adjusted,
                        inner: None,
                    });
                }
                let score = steps
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i + 1) as f64 * s.cost as f64)
                    .sum();
                let removed = (0..logs.len()).filter(|i| !kept.contains(i)).collect();
                Some(Proof {
                    origin: a,
                    assumption,
                    direction: start.draws[0],
                    terminal,
                    witness: vec![],
                    steps,
                    removed,
                    nested: false,
                    score,
                })
            } else {
                None
            };
            let mut history = vec![start];
            history.extend(logs);
            if let Some(c) = conflict {
                let mut log = Log::new(terminal, vec![], vec![], vec![]);
                log.reasons = Some(vec![c]);
                history.push(log);
            }
            let branch = Branch {
                logs: history,
                terminal: Some(terminal),
                replay_terminal: Some(terminal),
                closed: vec![],
                continued: false,
            };
            let mut conclusion = if draw {
                Log::new(
                    if state.root.lo[index] > 0 {
                        "1H06"
                    } else {
                        "1T29"
                    },
                    vec![a, b],
                    vec![a, b],
                    block,
                )
            } else {
                Log::new("1T19", vec![a, b], vec![a], vec![one(dir, 1)])
            };
            conclusion.branch = Some(Box::new(branch));
            return Some(WhiteTrial {
                edge: state.edges[index].clone(),
                draw,
                conclusion,
                proof,
            });
        }
    }
    None
}
