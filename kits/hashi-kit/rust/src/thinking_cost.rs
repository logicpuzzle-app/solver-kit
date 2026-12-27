// ThinkingCost.ts, TrialReplay.ts, ProofReduction.ts
use crate::{
    board::{Log, Solver},
    insert,
    num::Num,
    Draw, DIRS, NONE, OPP,
};
#[derive(Clone)]
pub(crate) struct Cost {
    pub hints: Vec<usize>,
    pub adjusted: Vec<usize>,
    pub cost: i32,
}
pub(crate) fn hint(nums: &[Num], ids: impl IntoIterator<Item = usize>) -> Cost {
    let mut hints = vec![];
    for id in ids {
        insert(&mut hints, id);
    }
    let adjusted: Vec<_> = hints
        .iter()
        .filter(|&&i| {
            let n = &nums[i];
            !n.unknown && n.original != n.remain
        })
        .copied()
        .collect();
    let cost = (hints.len() + adjusted.len()) as i32;
    Cost {
        hints,
        adjusted,
        cost,
    }
}
pub(crate) fn island(nums: &[Num], ids: &[usize]) -> Cost {
    hint(nums, ids.iter().filter(|&&i| nums[i].remain > 0).copied())
}
pub(crate) fn local(nums: &[Num], id: usize, draw: Draw, code: &str) -> Cost {
    let num = &nums[id];
    let candidates: Vec<_> = DIRS.into_iter().filter(|&d| num.adj[d] != NONE).collect();
    let mut best = hint(
        nums,
        std::iter::once(id).chain(candidates.iter().map(|&d| num.adj[d])),
    );
    for mask in 0..1 << candidates.len() {
        let keep: Vec<_> = candidates
            .iter()
            .enumerate()
            .filter_map(|(i, &d)| (mask & (1 << i) != 0).then_some(d))
            .collect();
        let cost = hint(
            nums,
            std::iter::once(id).chain(keep.iter().map(|&d| num.adj[d])),
        );
        if cost.hints.len() > best.hints.len()
            || (cost.hints.len() == best.hints.len() && cost.cost >= best.cost)
        {
            continue;
        }
        let mut copy = num.clone();
        for &d in &candidates {
            if !keep.contains(&d) {
                copy.relax(d);
            }
        }
        let slack = copy.limits.iter().sum::<i32>() - copy.remain;
        if !DIRS
            .iter()
            .all(|&d| draw[d] <= 0.max(copy.limits[d] - slack))
        {
            let (forced, code) = copy.preview();
            if !code.starts_with('1') || DIRS.iter().any(|&d| draw[d] > forced[d]) {
                continue;
            }
        }
        best = cost;
    }
    if code == "1X01" {
        best.cost = 1;
    }
    best
}
pub(crate) fn local_basic(nums: &[Num], id: usize, draw: Draw, code: &str) -> Cost {
    let mut best = local(nums, id, draw, code);
    if code != "1X01" {
        best.cost = (best.hints.len()
            + 2 * best
                .adjusted
                .iter()
                .filter(|&&i| i != id && nums[i].remain > 0)
                .count()) as i32;
    }
    best
}
#[derive(Clone)]
pub(crate) struct ProofStep {
    pub index: usize,
    pub cost: i32,
    pub hints: Vec<usize>,
    pub adjusted: Vec<usize>,
    pub inner: Option<Box<Proof>>,
}
#[derive(Clone)]
pub(crate) struct Proof {
    pub origin: usize,
    pub assumption: &'static str,
    pub direction: Draw,
    pub terminal: &'static str,
    pub witness: Vec<usize>,
    pub steps: Vec<ProofStep>,
    pub removed: Vec<usize>,
    pub nested: bool,
    pub score: f64,
}
// The upstream replay closure captures these inputs. Keep them explicit for proof verification.
#[allow(clippy::too_many_arguments)]
fn replay(
    before: &Solver,
    conclusions: &[Log],
    logs: &[Log],
    indices: &[usize],
    witness: &[usize],
    origin: usize,
    direction: Draw,
    assumption: &str,
    terminal: &str,
    target: Option<usize>,
    nested: bool,
    single: bool,
    plans: &mut [Option<Proof>],
    assumption_check: bool,
) -> Option<Vec<ProofStep>> {
    let mut copy = before.snapshot();
    if direction == [0; 4] {
        return None;
    }
    for dir in DIRS {
        if direction[dir] == 0 {
            continue;
        }
        if origin >= copy.nums.len() {
            return None;
        }
        let other = copy.nums[origin].adj[dir];
        if other == NONE {
            return None;
        }
        if assumption == "1T2S" {
            copy.draw_one(origin, 1, dir);
        } else {
            copy.set_pair(origin, other, dir, 0);
        }
    }
    let mut proof = vec![];
    let mut cursor = 0;
    let apply_limits = |copy: &mut Solver, cursor: &mut usize, end: usize| {
        while *cursor <= end {
            let check = if *cursor == 0 {
                assumption_check
            } else {
                logs[*cursor - 1].check_pairs_after
            };
            if check {
                copy.limit_dead_ends();
            }
            *cursor += 1;
        }
    };
    for &index in indices {
        apply_limits(&mut copy, &mut cursor, index);
        let log = logs.get(index)?;
        let code = log.code;
        let targets = &log.targets;
        let id = *targets.first()?;
        let draw = *log.draws.first()?;
        let effort;
        let mut inner = None;
        if nested && matches!(code, "1T19" | "1T29" | "1T39") {
            let side = draw.iter().position(|&d| d != 0)?;
            if copy.nums[id].limits[side] <= 0 {
                return None;
            }
            let other = copy.nums[id].adj[side];
            if other == NONE
                || copy.nums[other].limits[OPP[side]] <= 0
                || (code == "1T29" && copy.nums[id].hands[side] != 0)
            {
                return None;
            }
            let p = explain(
                &copy,
                std::slice::from_ref(log),
                plans[index].as_ref(),
                true,
            )?;
            let draws_bridge = code != "1T29";
            if p.origin != id
                || p.assumption != if draws_bridge { "1T1S" } else { "1T2S" }
                || p.direction[side] != -draw[side]
                || !p.nested
            {
                return None;
            }
            if plans[index].is_none() {
                plans[index] = Some(p.clone());
            }
            effort = Cost {
                hints: vec![],
                adjusted: vec![],
                cost: p.score as i32,
            };
            inner = Some(Box::new(p));
            if draws_bridge {
                copy.draw_one(id, 1, side);
            } else {
                copy.set_pair(id, other, side, 0);
            }
        } else if matches!(code, "1I11" | "1I12" | "1I21") {
            let checked = *log.checked.first()?;
            let isl = &copy.islands[copy.nums[checked].parent];
            let active = isl.active.clone();
            let ids = isl.members.clone();
            if code == "1I21" {
                if ids.len() < 3 || active.len() != 2 || !targets.iter().all(|t| active.contains(t))
                {
                    return None;
                }
                let b = *targets.get(1)?;
                let side = copy.nums[id].adj.iter().position(|&j| j == b)?;
                if !copy.update_pair(id, b, side) {
                    return None;
                }
            } else {
                if ids.len() < 2 || active.len() != 1 {
                    return None;
                }
                let exit = active[0];
                if code == "1I11" {
                    if exit != id || !copy.nums[exit].set_end() {
                        return None;
                    }
                } else {
                    if exit != checked {
                        return None;
                    }
                    let r = copy.nums[exit].remain;
                    for &t in targets {
                        let side = copy.nums[t].adj.iter().position(|&i| i == exit)?;
                        if r > copy.nums[t].limits[side] || !copy.nums[t].set_end_dir(side, r) {
                            return None;
                        }
                    }
                }
            }
            effort = island(&copy.nums, &ids);
        } else {
            if copy.nums[id].preview() != (draw, code) {
                return None;
            }
            effort = local(&copy.nums, id, draw, code);
            copy.draw(id, draw);
        }
        if copy.error {
            return None;
        }
        proof.push(ProofStep {
            index,
            cost: effort.cost,
            hints: effort.hints,
            adjusted: effort.adjusted,
            inner,
        });
    }
    apply_limits(&mut copy, &mut cursor, logs.len());
    if single {
        let exit = &copy.nums[origin];
        let isl = &copy.islands[exit.parent];
        let remain = exit.remain;
        if isl.active != [origin]
            || remain != before.nums[origin].remain
            || isl.members.len() != witness.len()
            || !witness.iter().all(|i| isl.members.contains(i))
        {
            return None;
        }
        for log in conclusions {
            let neighbor = *log.targets.first()?;
            let side = exit.adj.iter().position(|&n| n == neighbor)?;
            if log.code != "1T41"
                || log.checked.first() != Some(&origin)
                || before.nums[neighbor].adj[OPP[side]] != origin
                || before.nums[origin].hands[side] != 0
                || before.nums[origin].limits[side] != remain
                || !before.nums[neighbor].clone().set_end_dir(OPP[side], remain)
            {
                return None;
            }
        }
        let effort = island(&copy.nums, &isl.members);
        proof.push(ProofStep {
            index: logs.len(),
            cost: effort.cost,
            hints: effort.hints,
            adjusted: effort.adjusted,
            inner: None,
        });
    } else if let Some(t) = target {
        if copy.preview(t).1 != terminal {
            return None;
        }
    } else {
        let isl = &copy.islands[copy.nums[*witness.first()?].parent];
        if !isl.active.is_empty()
            || isl.members.len() != witness.len()
            || !witness.iter().all(|id| isl.members.contains(id))
        {
            return None;
        }
    }
    Some(proof)
}
pub(crate) fn explain(
    before: &Solver,
    conclusions: &[Log],
    fixed: Option<&Proof>,
    inside: bool,
) -> Option<Proof> {
    let conclusion = conclusions.first()?;
    let single = conclusion.code == "1T41";
    let nested = conclusion.code == "1T39";
    let branch = conclusion.branch.as_deref()?;
    let assumption = branch.logs.first()?;
    let mut logs = &branch.logs[1..];
    let numeric = logs.last().is_some_and(|l| l.code.starts_with('9'));
    let origin = if single {
        *assumption.checked.first()?
    } else {
        *assumption.targets.first()?
    };
    let terminal = if single {
        "singleExit"
    } else if numeric {
        logs.last()?.code
    } else {
        branch.replay_terminal?
    };
    let target = if numeric {
        Some(*logs.last()?.targets.first()?)
    } else {
        None
    };
    if numeric {
        logs = &logs[..logs.len() - 1];
    }
    if !single && !terminal.starts_with('9') {
        return None;
    }
    let direction = if single {
        DIRS.map(|d| {
            if assumption.targets.contains(&before.nums[origin].adj[d]) {
                -1
            } else {
                0
            }
        })
    } else {
        *assumption.draws.first()?
    };
    if single
        && (assumption.code != "1T4S" || numeric || !branch.continued || !direction.contains(&-1))
    {
        return None;
    }
    let witnesses = if numeric {
        vec![vec![]]
    } else {
        branch.closed.clone()
    };
    let mut plans = vec![None; logs.len()];
    if let Some(f) = fixed {
        for s in &f.steps {
            if let Some(p) = &s.inner {
                if s.index < plans.len() {
                    plans[s.index] = Some(*p.clone());
                }
            }
        }
    }
    let mut best: Option<Proof> = None;
    for witness in witnesses {
        let mut kept: Vec<_> = if let Some(f) = fixed {
            f.steps
                .iter()
                .filter(|s| s.index < logs.len())
                .map(|s| s.index)
                .collect()
        } else {
            (0..logs.len()).collect()
        };
        let mut run = |indices: &[usize]| {
            replay(
                before,
                conclusions,
                logs,
                indices,
                &witness,
                origin,
                direction,
                assumption.code,
                terminal,
                target,
                nested,
                single,
                &mut plans,
                assumption.check_pairs_after,
            )
        };
        let Some(mut steps) = run(&kept) else {
            continue;
        };
        if fixed.is_none() {
            loop {
                let mut changed = false;
                for index in kept.clone().into_iter().rev() {
                    let trial: Vec<_> = kept.iter().filter(|&&i| i != index).copied().collect();
                    if let Some(candidate) = run(&trial) {
                        steps = candidate;
                        kept = trial;
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
        }
        let removed = (0..logs.len()).filter(|i| !kept.contains(i)).collect();
        let multi = nested || inside;
        let score = steps
            .iter()
            .enumerate()
            .map(|(i, s)| s.cost as f64 * if multi { 1. } else { (i + 1) as f64 })
            .sum();
        let p = Proof {
            origin,
            assumption: assumption.code,
            direction,
            terminal,
            witness,
            steps,
            removed,
            nested: multi,
            score,
        };
        if best.as_ref().is_none_or(|b| p.steps.len() < b.steps.len()) {
            best = Some(p);
        }
    }
    best
}
