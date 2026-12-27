// EndEvidence.ts, EndScoring.ts
use crate::{board::Log, insert, num::Num, DIRS, OPP};
use serde::Serialize;

#[derive(Clone)]
struct Notice {
    id: usize,
    dir: usize,
    total: i32,
    source: usize,
}
struct Pair {
    from: usize,
    to: usize,
    dir: usize,
    count: i32,
    sources: [Option<usize>; 2],
}
#[derive(Default)]
pub(crate) struct EndEvidence {
    notices: Vec<Notice>,
    pairs: Vec<Pair>,
    chains: std::collections::BTreeMap<usize, usize>,
}

impl EndEvidence {
    fn find(&self, n: &Num, dir: usize, add: i32) -> Option<usize> {
        let total = n.hands[dir] + add;
        self.notices
            .iter()
            .find(|v| v.id == n.id && v.dir == dir && v.total == total)
            .map(|v| v.source)
    }
    pub fn pair(&mut self, nums: &[Num], from: usize, to: usize, dir: usize, count: i32) {
        let sources = [
            self.find(&nums[from], dir, count),
            self.find(&nums[to], OPP[dir], count),
        ];
        if sources.iter().any(Option::is_some) {
            self.pairs.push(Pair {
                from,
                to,
                dir,
                count,
                sources,
            });
        }
    }
    pub fn proof_sources(
        &mut self,
        before: &crate::board::Solver,
        logs: &[Log],
        proof: &crate::thinking_cost::Proof,
    ) -> Vec<usize> {
        self.notices.retain(|v| {
            let n = &before.nums[v.id];
            let add = v.total - n.hands[v.dir];
            n.remain > 0
                && (0..=2).contains(&add)
                && n.ends[v.dir][add as usize]
                && (if add > 0 {
                    n.limits[v.dir] >= add
                } else {
                    v.total > 0
                })
        });
        let mut sources = vec![];
        for n in &self.notices {
            insert(&mut sources, n.source);
        }
        let mut removed = vec![];
        let mut required = vec![];
        for i in sources {
            removed.push(i);
            let mut copy = before.snapshot();
            for n in &self.notices {
                if removed.contains(&n.source) {
                    let m = &mut copy.nums[n.id];
                    m.ends[n.dir][(n.total - m.hands[n.dir]) as usize] = false;
                }
            }
            if crate::thinking_cost::explain(&copy, logs, Some(proof), false).is_none() {
                required.push(i);
                removed.pop();
            }
        }
        required
    }
    pub fn record(
        &mut self,
        before: &[Num],
        after: &[Num],
        log: &Log,
        source: usize,
        active: &[usize],
    ) -> Vec<usize> {
        self.pairs.retain(|p| {
            before[p.from].remain == p.count
                && before[p.to].remain == p.count
                && before[p.from].limits[p.dir] == p.count - 1
                && before[p.to].limits[OPP[p.dir]] == p.count - 1
        });
        self.notices.retain(|v| {
            let n = &before[v.id];
            let add = v.total - n.hands[v.dir];
            n.remain > 0
                && (0..=2).contains(&add)
                && n.ends[v.dir][add as usize]
                && if add > 0 {
                    n.limits[v.dir] >= add
                } else {
                    v.total > 0
                }
        });
        let mut deps = vec![];
        let mut needed = active.to_vec();
        for &island in active {
            needed.retain(|&a| a != island);
            let same = match log.code {
                "1G01" => crate::cut_edges::cuts_with_ends(before, 1, &needed)
                    .iter()
                    .any(|e| e.from == log.checked[0] && e.to == log.checked[1]),
                "1G14" => {
                    let from = log.targets[0];
                    let dir = log.draws[0].iter().position(|&n| n > 0).unwrap();
                    crate::route_capacity::route_capacity(
                        before,
                        &needed,
                        Some([from, before[from].adj[dir]]),
                    )
                    .is_some()
                }
                "1G02" => crate::cut_edges::cut_ends(before, &needed).is_some_and(|g| {
                    g.checked[0] == log.checked[0]
                        && log
                            .targets
                            .iter()
                            .all(|&id| g.targets.iter().any(|&(t, _)| t == id))
                }),
                _ => true,
            };
            if !same {
                needed.push(island);
            }
        }
        for a in needed {
            if let Some(&index) = self.chains.get(&a) {
                insert(&mut deps, index);
            }
        }
        if log.code == "1I31" {
            self.chains.insert(before[log.checked[0]].parent, source);
        }
        if matches!(log.code.as_bytes(), [b'1', b'0'..=b'9', ..])
            || matches!(log.code, "1B00" | "1X01")
        {
            let id = log.checked[0];
            let n = &before[id];
            for p in &self.pairs {
                if p.from != id && p.to != id {
                    continue;
                }
                let side = if p.from == id { p.dir } else { OPP[p.dir] };
                if !DIRS.into_iter().any(|d| d != side && log.draws[0][d] != 0) {
                    continue;
                }
                let own = p.sources[usize::from(p.from != id)];
                let both = DIRS.into_iter().any(|d| d != side && n.exit(d, 0));
                for i in if both { p.sources } else { [own, None] }
                    .into_iter()
                    .flatten()
                {
                    insert(&mut deps, i);
                }
            }
        }
        for &(id, dir, add) in &log.end_reads {
            if let Some(i) = self.find(&before[id], dir, add) {
                insert(&mut deps, i);
            }
        }
        if matches!(
            log.code,
            "1I11" | "1I12" | "1I21" | "1I31" | "1G02" | "1T41"
        ) {
            for &id in &log.targets {
                let n = &after[id];
                for d in DIRS {
                    if !log.checked.contains(&n.adj[d]) {
                        continue;
                    }
                    for add in 0..=2 {
                        if (add == 0) != (log.code == "1I11")
                            || before[id].ends[d][add]
                            || !n.ends[d][add]
                        {
                            continue;
                        }
                        let total = add as i32 + n.hands[d];
                        if total != 0 && self.find(n, d, add as i32).is_none() {
                            self.notices.push(Notice {
                                id,
                                dir: d,
                                total,
                                source,
                            });
                        }
                    }
                }
            }
        }
        deps.sort_unstable();
        deps
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EndSource {
    pub step: usize,
    pub depth: usize,
    pub score: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EndComparison {
    pub sources: Vec<EndSource>,
    pub totals: [Option<f64>; 3],
}

pub(crate) fn comparison(history: &[crate::rating::History], index: usize) -> EndComparison {
    fn visit(
        history: &[crate::rating::History],
        i: usize,
        depth: usize,
        depths: &mut [Option<usize>],
    ) {
        if depths[i].is_some_and(|d| d >= depth) {
            return;
        }
        depths[i] = Some(depth);
        for &parent in &history[i].end_dependencies {
            if parent < i {
                visit(history, parent, depth + 1, depths);
            }
        }
    }
    let mut depths = vec![None; history.len()];
    visit(history, index, 0, &mut depths);
    let sources: Vec<_> = depths
        .into_iter()
        .enumerate()
        .filter_map(|(step, d)| {
            Some(EndSource {
                step,
                depth: d?,
                score: history[step].base_score,
            })
        })
        .collect();
    let totals = [1.0_f64, 1.3, 1.5].map(|factor| {
        sources.iter().try_fold(0., |sum, s| {
            Some(sum + s.score? * factor.powi(s.depth as i32))
        })
    });
    EndComparison { sources, totals }
}

pub(crate) fn inherited(c: &EndComparison) -> Option<(usize, f64)> {
    let mut depth = 0;
    let mut sum = 0.;
    for s in &c.sources {
        let score = s.score?;
        depth = depth.max(s.depth);
        let cost = if score <= 9. {
            score
        } else {
            9. + 2. * (score / 9.).log2()
        };
        sum += if s.depth == 0 {
            score
        } else {
            cost * 1.3_f64.powi(s.depth as i32)
        };
    }
    Some((depth, (sum * 100. + 0.5).floor() / 100.))
}
