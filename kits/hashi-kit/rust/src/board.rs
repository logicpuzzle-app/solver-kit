// HashiBoard.ts, ResultLog.ts, SolveHistory.ts, ChainReasons.ts
use crate::{
    ab, blocked,
    color_balance::{self, Move},
    cut_edges, insert,
    island::Component,
    num::Num,
    number_reasons::reason,
    one, parity_chain, spanning_tree, Board, Bridge, Draw, DIRS, NEXT, NONE, OPP, PREV,
};
use serde_json::json;
use std::rc::Rc;
#[derive(Clone, Debug)]
pub(crate) struct Log {
    pub code: &'static str,
    pub checked: Vec<usize>,
    pub targets: Vec<usize>,
    pub draws: Vec<Draw>,
    pub branch: Option<Box<Branch>>,
    pub crossing: bool,
    pub reasons: Option<Vec<serde_json::Value>>,
    pub end_reads: Vec<(usize, usize, i32)>,
    pub check_pairs_after: bool,
}
impl Log {
    pub fn new(
        code: &'static str,
        checked: Vec<usize>,
        targets: Vec<usize>,
        draws: Vec<Draw>,
    ) -> Self {
        Self {
            code,
            checked,
            targets,
            draws,
            branch: None,
            crossing: false,
            reasons: None,
            end_reads: vec![],
            check_pairs_after: false,
        }
    }
    pub fn local(code: &'static str, id: usize, draw: Draw) -> Self {
        Self::new(code, vec![id], vec![id], vec![draw])
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Branch {
    pub logs: Vec<Log>,
    pub terminal: Option<&'static str>,
    // 1T49 stores the trial result for proof replay, but the original log has no terminal.
    pub replay_terminal: Option<&'static str>,
    pub closed: Vec<Vec<usize>>,
    pub continued: bool,
}
#[derive(Clone)]
pub(crate) struct Solver {
    pub board: Rc<Board>,
    pub nums: Vec<Num>,
    pub islands: Vec<Component>,
    pub stack: Vec<usize>,
    pub logs: Vec<Log>,
    pub current: usize,
    pub error: bool,
    pub has_unknown: bool,
    previous_trial: Option<crate::trial_order::TrialEdge>,
    in_trial: bool,
    odd_chains: Vec<(Vec<usize>, usize, bool)>,
    /// 1G02 notices still in force: the notified number, the direction of the gate, and the
    /// numbers (the gate and those behind it) that would be closed off.
    gates: Vec<(usize, usize, Rc<[usize]>)>,
}
impl Solver {
    pub fn new(board: Board) -> Self {
        let n = board.islands.len();
        let nums = (0..n).map(|i| Num::new(&board, i)).collect();
        let has_unknown = board.islands.iter().any(|n| n.number.is_none());
        Self {
            board: Rc::new(board),
            nums,
            islands: (0..n).map(Component::new).collect(),
            stack: (0..n).collect(),
            logs: vec![],
            current: 0,
            error: false,
            has_unknown,
            previous_trial: None,
            in_trial: false,
            odd_chains: vec![],
            gates: vec![],
        }
    }
    pub fn result(&self) -> &'static str {
        let total = self
            .islands
            .iter()
            .filter(|i| !i.members.is_empty())
            .count();
        let active = self.islands.iter().filter(|i| !i.active.is_empty()).count();
        if self.error {
            "ERR"
        } else if active > 0 {
            if active < total {
                "902"
            } else {
                "091"
            }
        } else if total > 1 {
            "903"
        } else {
            "010"
        }
    }
    pub fn bridges(&self) -> Vec<Bridge> {
        self.nums
            .iter()
            .flat_map(|n| {
                [2, 3].into_iter().filter_map(move |d| {
                    (n.hands[d] > 0 && n.adj[d] != NONE).then_some(Bridge {
                        from: n.id,
                        to: n.adj[d],
                        count: n.hands[d] as u8,
                    })
                })
            })
            .collect()
    }
    pub fn notify(&mut self, id: usize, remain: i32) {
        for d in DIRS {
            let to = self.nums[id].adj[d];
            if to != NONE && self.nums[to].remain > 0 && self.nums[to].set_limit(OPP[d], remain) {
                self.stack.push(to);
            }
        }
    }
    fn inactivate(&mut self, id: usize) {
        self.islands[self.nums[id].parent].inactivate(id);
    }
    fn merge(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        let members = std::mem::take(&mut self.islands[b].members);
        let active = std::mem::take(&mut self.islands[b].active);
        for &id in &members {
            self.nums[id].parent = a;
        }
        self.islands[a].members.extend(members);
        self.islands[a].active.extend(active);
        self.islands[a].checked = false;
        self.clear_last_dead_ends();
        self.clear_covering_gates(a);
    }
    /// A 1G02 notice says that using up the gate closes off the numbers behind it. Once the
    /// island of the notified number and those numbers make up the whole board, nothing is left
    /// outside, so the notice is withdrawn.
    fn clear_covering_gates(&mut self, island: usize) {
        let mut i = 0;
        while i < self.gates.len() {
            let (id, d, closed) = &self.gates[i];
            let (id, d) = (*id, *d);
            let outside = closed
                .iter()
                .filter(|&&c| self.nums[c].parent != island)
                .count();
            if self.nums[id].parent != island
                || self.islands[island].members.len() + outside < self.nums.len()
            {
                i += 1;
                continue;
            }
            self.gates.remove(i);
            if self.nums[id].clear_dead_end(d) | self.nums[id].clear_entered_dead_end(d) {
                self.stack.push(id);
            }
        }
    }
    /// Whether some way of placing the remaining bridges of `id` joins every number into one
    /// island. A contradiction that says the number gets isolated cannot hold then.
    fn can_join_all(&self, id: usize) -> bool {
        let n = &self.nums[id];
        let cap = DIRS.map(|d| match n.adj[d] {
            NONE => 0,
            to => n.limits[d].min(self.nums[to].remain),
        });
        for a in 0..=cap[0] {
            for b in 0..=cap[1] {
                for c in 0..=cap[2] {
                    let last = n.remain - a - b - c;
                    if !(0..=cap[3]).contains(&last) {
                        continue;
                    }
                    let mut islands = vec![n.parent];
                    for d in DIRS {
                        if [a, b, c, last][d] > 0 {
                            insert(&mut islands, self.nums[n.adj[d]].parent);
                        }
                    }
                    let joined: usize =
                        islands.iter().map(|&i| self.islands[i].members.len()).sum();
                    if joined == self.nums.len() {
                        return true;
                    }
                }
            }
        }
        false
    }
    /// Whether the islands of `a` and `b` together hold every number. Entering a dead end between
    /// them then connects the whole board instead of isolating a part of it.
    fn covers_board(&self, a: usize, b: usize) -> bool {
        let (pa, pb) = (self.nums[a].parent, self.nums[b].parent);
        let other = if pa == pb {
            0
        } else {
            self.islands[pb].members.len()
        };
        self.islands[pa].members.len() + other == self.nums.len()
    }
    /// Once only two islands remain, a dead-end notice towards the other island no longer means
    /// isolation, so notices given while there were more islands are withdrawn.
    fn clear_last_dead_ends(&mut self) {
        if self
            .islands
            .iter()
            .filter(|i| !i.members.is_empty())
            .count()
            > 2
        {
            return;
        }
        for id in 0..self.nums.len() {
            for d in DIRS {
                let to = self.nums[id].adj[d];
                if to != NONE
                    && self.nums[to].parent != self.nums[id].parent
                    && self.nums[id].clear_dead_end(d)
                {
                    self.stack.push(id);
                }
            }
        }
    }
    fn crossing_limits(&self, id: usize, dir: usize) -> Vec<(usize, usize)> {
        let across = if dir.is_multiple_of(2) {
            [1, 3]
        } else {
            [0, 2]
        };
        let n = &self.board.islands[id];
        let (mut x, mut y) = (n.x, n.y);
        let mut targets = vec![];
        // Empty cells are visited in distance order, then in direction order.
        while let Some((nx, ny)) = self.board.step(x, y, dir) {
            if self.board.cells[ny * self.board.width + nx] != NONE {
                break;
            }
            for side in across {
                let target = self.board.ray(nx, ny, side);
                if target != NONE {
                    targets.push((target, OPP[side]));
                }
            }
            (x, y) = (nx, ny);
        }
        targets
    }
    fn line(&mut self, id: usize, remain: i32, hon: i32, dir: usize) {
        let to = self.nums[id].adj[dir];
        if hon > 0 {
            if to == NONE {
                self.error = true;
                return;
            }
            for (target, side) in self.crossing_limits(id, dir) {
                if self.nums[target].remain > 0 && self.nums[target].set_limit(side, 0) {
                    self.stack.push(target);
                }
            }
            self.nums[to].draw_to(OPP[dir], hon, remain);
            let r = self.nums[to].remain;
            if r < 2 {
                self.notify(to, r);
                if r == 0 {
                    self.inactivate(to);
                }
            }
            self.merge(self.nums[id].parent, self.nums[to].parent);
        } else if remain < 2
            && to != NONE
            && self.nums[to].remain > 0
            && self.nums[to].set_limit(OPP[dir], remain)
        {
            self.stack.push(to);
        }
    }
    pub fn draw(&mut self, id: usize, draw: Draw) {
        self.nums[id].draw_self(draw);
        let r = self.nums[id].remain;
        for d in DIRS {
            self.line(id, r, draw[d], d);
        }
        if r == 0 {
            self.inactivate(id);
        }
    }
    pub fn draw_one(&mut self, id: usize, hon: i32, dir: usize) {
        self.nums[id].draw_single(dir, hon);
        let r = self.nums[id].remain;
        self.line(id, r, hon, dir);
        if r == 0 {
            self.inactivate(id);
        }
        if r <= 2 {
            self.notify(id, r);
        }
    }
    pub fn set_pair(&mut self, a: usize, b: usize, d: usize, max: i32) {
        self.nums[a].set_limit(d, max);
        self.nums[b].set_limit(OPP[d], max);
    }
    pub fn limit_dead_ends(&mut self) {
        if self.in_trial {
            if let Some(log) = self.logs.last_mut() {
                log.check_pairs_after = true;
            }
        }
        for (from, to, dir, max) in cut_edges::dead_end_pairs(&self.nums) {
            if self.nums[from].limits[dir] <= max || self.nums[to].limits[OPP[dir]] <= max {
                continue;
            }
            self.set_pair(from, to, dir, max);
            self.stack.extend([from, to]);
        }
    }
    pub fn update_pair(&mut self, a: usize, b: usize, dir: usize) -> bool {
        let back = OPP[dir];
        let limit = self.nums[a].limits[dir].min(self.nums[b].limits[back]);
        let ra = self.nums[a].remain;
        let rb = self.nums[b].remain;
        let x = rb <= limit && self.nums[a].set_end_dir(dir, rb);
        let y = ra <= limit && self.nums[b].set_end_dir(back, ra);
        x || y
    }
    pub fn end_islands(&mut self) -> bool {
        let mut result = false;
        for i in 0..self.islands.len() {
            let isl = &self.islands[i];
            if !isl.checked && (!self.has_unknown || isl.members.len() < self.nums.len()) {
                let active = isl.active.clone();
                let members = isl.members.clone();
                let active_reason = reason(
                    "activeHints",
                    json!([active.len()]),
                    json!({"blue":members.iter().filter(|m|!active.contains(m)).collect::<Vec<_>>(),"orange":active}),
                );
                if active.len() == 1 && members.len() > 1 && !self.nums[active[0]].unknown {
                    let id = active[0];
                    let r = self.nums[id].remain;
                    if self.nums[id].set_end() {
                        result = true;
                        let mut log = Log::new("1I11", members, vec![id], vec![[0; 4]]);
                        log.reasons = (!self.in_trial).then(|| {
                            vec![
                                active_reason.clone(),
                                reason("onlyExit", json!([r]), json!({"orange":[id]})),
                            ]
                        });
                        self.logs.push(log);
                    }
                    self.stack.push(id);
                    let mut targets = vec![];
                    for d in DIRS {
                        let to = self.nums[id].adj[d];
                        if to != NONE
                            && !self.nums[id].unknown
                            && r <= 2
                            && !self.covers_board(id, to)
                            && r <= self.nums[to].limits[OPP[d]]
                            && self.nums[to].set_end_dir(OPP[d], r)
                        {
                            targets.push(to);
                            result = true;
                        }
                    }
                    if !targets.is_empty() {
                        let mut log = Log::new("1I12", vec![id], targets, vec![[0; 4]]);
                        log.reasons = (!self.in_trial).then(||vec![active_reason,reason("notifyEnd",json!([r]),json!({"orange":[id],"blue":log.targets,"candidates":log.targets.iter().map(|&x|[x,id]).collect::<Vec<_>>()}))]);
                        self.logs.push(log);
                    }
                } else if active.len() == 2 && members.len() > 2 {
                    let (a, b) = (active[0], active[1]);
                    if let Some(d) = self.nums[a].adj.iter().position(|&id| id == b) {
                        let before = [self.nums[a].clone(), self.nums[b].clone()];
                        if self.update_pair(a, b, d) {
                            self.stack.extend([a, b]);
                            let mut reasons = vec![active_reason];
                            for (n, m, side) in [(0, 1, d), (1, 0, OPP[d])] {
                                let count = before[m].remain;
                                if (0..=2).contains(&count)
                                    && !before[n].ends[side][count as usize]
                                    && self.nums[before[n].id].ends[side][count as usize]
                                {
                                    reasons.push(reason("pairEnd",json!([count]),json!({"blue":[before[n].id],"orange":[before[m].id],"candidates":[[a,b]]})));
                                }
                            }
                            let mut log = Log::new("1I21", members, active, vec![[0; 4]]);
                            log.reasons = (!self.in_trial).then_some(reasons);
                            self.logs.push(log);
                            result = true;
                        }
                    }
                }
            }
            self.islands[i].checked = true;
        }
        result
    }
    pub fn chain_ends(&self, gate: bool) -> Vec<usize> {
        let mut ends = vec![];
        let mut budget = None;
        for (path, size, whole) in &self.odd_chains {
            let island = self.nums[path[0]].parent;
            if self.islands[island].members.len() != *size
                || !path.iter().all(|&id| self.nums[id].remain == 1)
            {
                continue;
            }
            if !whole {
                if gate {
                    continue;
                }
                let upper =
                    budget.get_or_insert_with(|| cut_edges::island_budgets(&self.nums, false));
                let through = self.nums.iter().any(|n| {
                    n.parent == island
                        && !path.contains(&n.id)
                        && DIRS.into_iter().any(|d| {
                            if n.limits[d] == 0 {
                                return false;
                            }
                            let e = color_balance::edge(&self.nums, n.id, d);
                            e.limit > 0
                                && self.nums[e.to].parent != island
                                && upper[self.nums[e.to].parent] >= 2
                        })
                });
                if through {
                    continue;
                }
            }
            insert(&mut ends, island);
        }
        ends
    }
    pub fn cut(&mut self, mode: i32) -> bool {
        let ends = if mode == 1 {
            self.chain_ends(false)
        } else {
            vec![]
        };
        let Some(e) = cut_edges::cuts_with_ends(&self.nums, mode, &ends)
            .first()
            .copied()
        else {
            return false;
        };
        let reasons = cut_edges::cut_reasons(&self.nums, mode, e, &ends);
        let draw = one(e.dir, 1);
        self.draw(e.from, draw);
        for id in [e.from, e.to] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        let mut log = Log::new(
            if mode == 0 { "1G00" } else { "1G01" },
            vec![e.from, e.to],
            vec![e.from],
            vec![draw],
        );
        log.reasons = Some(reasons);
        self.logs.push(log);
        true
    }
    pub fn cut_end(&mut self) -> bool {
        let Some(cut_edges::CutEnd {
            count,
            targets: ts,
            checked,
        }) = cut_edges::cut_ends(&self.nums, &self.chain_ends(true))
        else {
            return false;
        };
        let closed: Rc<[usize]> = checked.as_slice().into();
        let mut targets = vec![];
        for (id, d) in ts {
            if self.nums[id].set_end_dir(d, count) {
                targets.push(id);
                self.gates.push((id, d, Rc::clone(&closed)));
            }
        }
        if targets.is_empty() {
            return false;
        }
        self.stack.extend(&targets);
        let draws = vec![[0; 4]; targets.len()];
        let gate = checked[0];
        let candidates = targets.iter().map(|&id| [id, gate]).collect::<Vec<_>>();
        let reasons = vec![
            reason(
                "rear",
                json!([]),
                json!({"blue":&checked[1..],"orange":[gate]}),
            ),
            reason(
                "gate",
                json!([count]),
                json!({"orange":[gate],"candidates":candidates}),
            ),
            reason(
                "notifyEnd",
                json!([count]),
                json!({"blue":targets,"candidates":candidates}),
            ),
        ];
        let mut log = Log::new("1G02", checked, targets, draws);
        log.reasons = Some(reasons);
        self.logs.push(log);
        true
    }
    pub fn one_edge(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let Some(cut_edges::OneCut {
            edge: e,
            checked,
            region,
            total,
            add,
        }) = cut_edges::one_edge(&self.nums)
        else {
            return false;
        };
        let code = if total == 1 { "1G05" } else { "1G06" };
        let reasons = vec![
            reason(
                "cutSum",
                json!([region.iter().map(|&id| self.nums[id].original).sum::<i32>()]),
                json!({"blue":region,"candidates":[[e.from,e.to]]}),
            ),
            reason(
                "parityOne",
                json!([total, total - add]),
                if add > 0 {
                    json!({"forced":[[e.from,e.to]]})
                } else {
                    json!({"blocked":[[e.from,e.to]]})
                },
            ),
        ];
        let mut log = if add != 0 {
            let draw = one(e.dir, add);
            self.draw(e.from, draw);
            Log::new(code, checked, vec![e.from], vec![draw])
        } else {
            Log::new(code, checked, vec![e.from, e.to], blocked(e.dir))
        };
        log.reasons = Some(reasons);
        self.logs.push(log);
        self.set_pair(e.from, e.to, e.dir, 0);
        self.stack.extend([e.from, e.to]);
        true
    }
    pub fn two_edge(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let Some(cut_edges::TwoCut {
            edge: e,
            other,
            checked,
            region,
            extra,
        }) = cut_edges::two_edge(&self.nums)
        else {
            return false;
        };
        if let Some(extra) = extra {
            let pairs = extra.bounds.map(|(e, _, _, _)| [e.from, e.to]);
            let sum = region.iter().map(|&id| self.nums[id].remain).sum::<i32>();
            let mut reasons = vec![reason(
                "cutOptions",
                json!([sum, extra.bounds[0].3, extra.bounds[1].3]),
                json!({"blue":region,"candidates":pairs}),
            )];
            reasons.extend(extra.rejected);
            let mut targets = vec![];
            let mut draws = vec![];
            for (e, min, max, limit) in extra.bounds {
                if min == 0 && max == limit {
                    continue;
                }
                if min > 0 {
                    let draw = one(e.dir, min);
                    self.draw(e.from, draw);
                    targets.push(e.from);
                    draws.push(draw);
                } else {
                    targets.extend([e.from, e.to]);
                    draws.extend(if max == 0 {
                        blocked(e.dir)
                    } else {
                        vec![[0; 4]; 2]
                    });
                }
                self.set_pair(e.from, e.to, e.dir, max - min);
                for id in [e.from, e.to] {
                    self.nums[id].checked = false;
                    self.stack.push(id);
                }
                reasons.push(reason(
                    "cutBound",
                    json!([min, max]),
                    if min > 0 {
                        json!({"forced":[[e.from,e.to]]})
                    } else if max > 0 {
                        json!({"candidates":[[e.from,e.to]]})
                    } else {
                        json!({"blocked":[[e.from,e.to]]})
                    },
                ));
            }
            let mut log = Log::new("1G15", checked, targets, draws);
            log.reasons = Some(reasons);
            self.logs.push(log);
            return true;
        }
        let reasons = vec![
            reason(
                "parityTwo",
                json!([region.iter().map(|&id| self.nums[id].remain).sum::<i32>()]),
                json!({"blue":region,"candidates":[[e.from,e.to],[other.from,other.to]]}),
            ),
            reason(
                "smaller",
                json!([]),
                json!({"candidates":[[other.from,other.to]]}),
            ),
            reason("add", json!([1]), json!({"forced":[[e.from,e.to]]})),
        ];
        let draw = one(e.dir, 1);
        self.draw(e.from, draw);
        self.stack.extend([e.from, e.to]);
        let mut log = Log::new("1G03", checked, vec![e.from], vec![draw]);
        log.reasons = Some(reasons);
        self.logs.push(log);
        true
    }
    pub fn gate_move(&mut self, single: bool) -> bool {
        let m = if single {
            cut_edges::single_gate(&self.nums)
        } else {
            cut_edges::exit_pair(&self.nums)
        };
        let Some(m) = m else {
            return false;
        };
        let (targets, draws, code) = if m.draw {
            let draw = one(m.dir, 1);
            self.draw(m.from, draw);
            (vec![m.from], vec![draw], "1G12")
        } else {
            let pair = self.nums[m.from].hands[m.dir] > 0 || m.max > 0;
            self.set_pair(m.from, m.to, m.dir, m.max);
            let draws = if pair {
                vec![[0; 4]; if single { 2 } else { 1 }]
            } else {
                blocked(m.dir)
            };
            (
                vec![m.from, m.to],
                draws,
                if single { "1G13" } else { "1G07" },
            )
        };
        self.stack.extend([m.from, m.to]);
        let mut log = Log::new(code, m.checked, targets, draws);
        log.reasons = Some(m.reasons);
        self.logs.push(log);
        true
    }
    pub fn route_capacity(&mut self) -> bool {
        let Some(m) =
            crate::route_capacity::route_capacity(&self.nums, &self.chain_ends(false), None)
        else {
            return false;
        };
        let e = m.edge;
        let (code, targets, draws) = if m.draw {
            let draw = one(e.dir, 1);
            self.draw(e.a, draw);
            (
                if m.extended { "1G14" } else { "1G10" },
                vec![e.a],
                vec![draw],
            )
        } else {
            let draws = if self.nums[e.a].hands[e.dir] > 0 {
                vec![[0; 4]]
            } else {
                blocked(e.dir)
            };
            self.set_pair(e.a, e.b, e.dir, 0);
            ("1G11", vec![e.a, e.b], draws)
        };
        for id in [e.a, e.b] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        let mut log = Log::new(code, m.checked, targets, draws);
        log.reasons = Some(m.reasons);
        self.logs.push(log);
        true
    }
    pub fn tree(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let Some(plan) = spanning_tree::plan(&self.nums) else {
            return false;
        };
        let mut targets = vec![];
        let mut draws = vec![];
        for (a, b, d, max) in plan.changes {
            self.set_pair(a, b, d, max);
            targets.extend([a, b]);
            draws.extend(if max == 0 {
                blocked(d)
            } else {
                vec![[0; 4]; 2]
            });
        }
        let mut unique = vec![];
        for &id in &targets {
            insert(&mut unique, id);
        }
        self.stack.extend(unique);
        let checked = self
            .nums
            .iter()
            .filter(|n| n.remain > 0)
            .map(|n| n.id)
            .collect();
        let mut log = Log::new(
            if plan.reserve { "1G17" } else { "1G04" },
            checked,
            targets,
            draws,
        );
        log.reasons = Some(plan.reasons);
        self.logs.push(log);
        true
    }
    pub fn three_edge(&mut self) -> bool {
        let Some(m) = crate::three_edge_cut::three_edge(&self.nums) else {
            return false;
        };
        self.set_pair(m.from, m.to, m.dir, m.max);
        for id in [m.from, m.to] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        let mut log = Log::new(
            "1G18",
            m.checked,
            vec![m.from, m.to],
            if m.max == 0 {
                blocked(m.dir)
            } else {
                vec![[0; 4]; 2]
            },
        );
        log.reasons = Some(m.reasons);
        self.logs.push(log);
        true
    }
    pub fn loop_capacity(&mut self) -> bool {
        let Some(m) = crate::route_capacity::loop_capacity(&self.nums) else {
            return false;
        };
        let e = m.edge;
        let draw = one(e.dir, 1);
        self.draw(e.a, draw);
        for id in [e.a, e.b] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        let mut log = Log::new("1G16", m.checked, vec![e.a], vec![draw]);
        log.reasons = Some(m.reasons);
        self.logs.push(log);
        true
    }
    pub fn crossing_tree(&mut self) -> bool {
        let Some(plan) = spanning_tree::crossing_tree(&self.nums) else {
            return false;
        };
        let mut targets = vec![];
        let mut draws = vec![];
        for e in plan.edges {
            let draw = one(e.dir, 1);
            self.draw(e.a, draw);
            targets.push(e.a);
            draws.push(draw);
            for id in [e.a, e.b] {
                self.nums[id].checked = false;
                self.stack.push(id);
            }
        }
        let mut log = Log::new(
            if plan.cycles > 0 { "1G09" } else { "1G08" },
            (0..self.nums.len()).collect(),
            targets,
            draws,
        );
        log.reasons = Some(plan.reasons);
        self.logs.push(log);
        true
    }
    pub fn parity(&mut self) -> bool {
        for isl in &self.islands {
            if isl.members.len() == self.nums.len() {
                continue;
            }
            if isl.active.len() < 3 {
                continue;
            }
            let whole = if isl.members.iter().any(|&id| self.nums[id].unknown) {
                None
            } else {
                parity_chain::path(&self.nums, &isl.active)
            };
            let Some(path) = whole
                .clone()
                .or_else(|| parity_chain::partial(&self.nums, &isl.members))
            else {
                continue;
            };
            let outside = whole.is_none().then(|| {
                isl.active
                    .iter()
                    .copied()
                    .filter(|id| !path.contains(id))
                    .collect::<Vec<_>>()
            });
            let ends = [path[0], *path.last().unwrap()];
            let mut reasons = vec![reason(
                "path",
                json!([path.len()]),
                json!({"blue":path,"orange":ends,"candidates":path.windows(2).collect::<Vec<_>>()}),
            )];
            if let Some(outside) = &outside {
                reasons.push(reason(
                    "partial",
                    json!([]),
                    json!({"blue":path,"orange":outside}),
                ));
            }
            if path.len() % 2 == 1 {
                let mut targets = vec![];
                let mut candidates = vec![];
                for id in ends {
                    for dir in DIRS {
                        if self.nums[id].limits[dir] == 0 {
                            continue;
                        }
                        let to = self.nums[id].adj[dir];
                        if self.nums[to].parent == self.nums[id].parent || self.covers_board(id, to)
                        {
                            continue;
                        }
                        if self.nums[to].set_end_dir(OPP[dir], 1) {
                            insert(&mut targets, to);
                            candidates.push([id, to]);
                        }
                    }
                }
                if targets.is_empty() {
                    continue;
                }
                self.stack.extend(&targets);
                let draws = vec![[0; 4]; targets.len()];
                reasons.push(reason("odd", json!([]), json!({"orange":ends})));
                reasons.push(reason(
                    "notifyEnd",
                    json!([1]),
                    json!({"blue":targets,"candidates":candidates}),
                ));
                self.odd_chains
                    .push((path.clone(), isl.members.len(), whole.is_some()));
                let mut log = Log::new("1I31", path, targets, draws);
                if let Some(outside) = outside {
                    for id in outside {
                        let n = &self.nums[id];
                        for d in DIRS {
                            let to = n.adj[d];
                            if to == NONE || self.nums[to].parent == n.parent {
                                continue;
                            }
                            let max = color_balance::edge(&self.nums, id, d).limit;
                            for add in 1..=max {
                                log.end_reads.push((id, d, add));
                            }
                        }
                    }
                }
                log.reasons = Some(reasons);
                self.logs.push(log);
            } else {
                let from = path[1];
                let to = path[2];
                let Some(dir) = self.nums[from].adj.iter().position(|&i| i == to) else {
                    self.error = true;
                    return false;
                };
                let draw = one(dir, 1);
                self.draw(from, draw);
                self.stack.extend([from, to]);
                reasons.push(reason("even",json!([]),json!({"orange":ends,"blocked":[[path[0],path[1]],[path[path.len()-1],path[path.len()-2]]]})));
                reasons.push(reason("add", json!([1]), json!({"forced":[[from,to]]})));
                let mut log = Log::new("1I32", path, vec![from], vec![draw]);
                log.reasons = Some(reasons);
                self.logs.push(log);
            }
            return true;
        }
        false
    }
    fn apply_balance(&mut self, m: Move, kind: usize) -> bool {
        const CODES: [[&str; 3]; 7] = [
            ["1C00", "1C01", "1C02"],
            ["1C10", "1C11", "1C12"],
            ["1C20", "1C21", "1C22"],
            ["1C30", "1C31", "1C32"],
            ["1C40", "1C41", "1C42"],
            ["1C50", "1C51", "1C52"],
            ["1C60", "1C61", "1C62"],
        ];
        let e = m.edge;
        let mut log;
        if m.min > 0 {
            let draw = one(e.dir, m.min);
            self.draw(e.from, draw);
            log = Log::new(CODES[kind][0], m.checked, vec![e.from], vec![draw]);
        } else {
            self.set_pair(e.from, e.to, e.dir, m.max);
            log = Log::new(
                CODES[kind][if m.max == 0 { 1 } else { 2 }],
                m.checked,
                vec![e.from, e.to],
                if m.max == 0 {
                    blocked(e.dir)
                } else {
                    vec![[0; 4]]
                },
            );
        }
        log.crossing = m.crossing;
        log.reasons = Some(m.reasons);
        for id in [e.from, e.to] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        self.logs.push(log);
        true
    }
    pub fn board_balance(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        color_balance::board_balance(&self.nums).is_some_and(|m| self.apply_balance(m, 0))
    }
    pub fn island_balance(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        color_balance::island_balance(&self.nums).is_some_and(|m| self.apply_balance(m, 1))
    }
    pub fn ab(&mut self) -> bool {
        ab::balance(&self.nums).is_some_and(|(m, k)| self.apply_balance(m, k))
    }
    fn find_chain(
        &self,
        id: usize,
        area: usize,
        graph: Option<&crate::diagonal_ab::Diagonal<'_>>,
    ) -> Option<(Vec<usize>, Option<Vec<serde_json::Value>>)> {
        let next = NEXT[area];
        if let Some(graph) = graph {
            let adj = self.nums[id].adj;
            if let Some(support) = graph.conflict([id, adj[area]], [id, adj[next]]) {
                if support.iter().any(|row| row["kind"] == "diagonalAB") {
                    return Some((vec![id], Some(support)));
                }
            }
        }
        let candidates = self.board.crossings(id, area, next);
        if candidates.is_empty() {
            return None;
        }
        for other in self.board.crossings(id, next, area) {
            if !candidates.contains(&other) {
                continue;
            }
            match self.nums[other].min1(OPP[area]) {
                2 | 3 => {
                    if graph.is_none() {
                        return Some((vec![other, id], None));
                    }
                }
                1 => {
                    if let Some((mut chain, support)) = self.find_chain(other, area, graph) {
                        chain.push(id);
                        return Some((chain, support));
                    }
                }
                _ => {}
            }
        }
        None
    }
    pub fn chain(&mut self) -> bool {
        self.minimum_chain(false)
    }
    pub fn ab_chain(&mut self) -> bool {
        self.minimum_chain(true)
    }
    fn minimum_chain(&mut self, ab: bool) -> bool {
        let source = if ab { self.nums.clone() } else { vec![] };
        let graph = if ab {
            let Some(g) = crate::diagonal_ab::Diagonal::new(&source, &ab::adjacency(&source))
            else {
                return false;
            };
            Some(g)
        } else {
            None
        };
        for _ in 0..self.nums.len() {
            let id = self.current;
            self.current = (id + 1) % self.nums.len();
            if self.nums[id].unknown || self.nums[id].remain <= 2 {
                continue;
            }
            for area in DIRS {
                let n = &self.nums[id];
                if n.limits[OPP[area]] == 0 && n.limits[PREV[area]] == 0 {
                    continue;
                }
                if n.min1(area) != 2 {
                    continue;
                }
                let draw = n.min_draw(area);
                if !draw.iter().any(|&d| d > 0) {
                    continue;
                }
                let Some((chain, support)) = self.find_chain(id, area, graph.as_ref()) else {
                    continue;
                };
                let mut log = Log::new(
                    "1M00",
                    chain.iter().rev().copied().collect(),
                    vec![id],
                    vec![draw],
                );
                let mut reasons = support.clone().unwrap_or_default();
                for row in &reasons {
                    for key in ["blue", "orange", "candidates", "blocked"] {
                        if let Some(values) = row[key].as_array() {
                            for v in values {
                                if let Some(ids) = v.as_array() {
                                    for id in ids {
                                        insert(&mut log.checked, id.as_u64().unwrap() as usize);
                                    }
                                } else {
                                    insert(&mut log.checked, v.as_u64().unwrap() as usize);
                                }
                            }
                        }
                    }
                }
                log.crossing = reasons.iter().any(|r| r["kind"] == "exclusive");
                let forward = [area, NEXT[area]];
                let back = [OPP[area], PREV[area]];
                for (i, &node) in chain.iter().enumerate() {
                    let n = &self.nums[node];
                    let lines = |dirs: [usize; 2]| {
                        dirs.into_iter()
                            .filter(|&d| n.limits[d] > 0 || n.hands[d] > 0)
                            .map(|d| [node, n.adj[d]])
                            .collect::<Vec<_>>()
                    };
                    let maximum = n.limits[forward[0]].max(n.limits[forward[1]]);
                    if i == 0 && support.is_none() {
                        let drawn = back.iter().any(|&d| n.hands[d] > 0);
                        let minimum = n.remain - n.limits[forward[0]] - n.limits[forward[1]];
                        if !drawn && minimum <= 0 {
                            for dir in DIRS {
                                if n.adj[dir] == NONE || (back.contains(&dir) && n.limits[dir] > 0)
                                {
                                    continue;
                                }
                                if let Some(add) = n.ends[dir].iter().position(|&v| v) {
                                    log.end_reads.push((node, dir, add as i32));
                                }
                            }
                        }
                        reasons.push(reason(
                            "diagonal",
                            json!([drawn, minimum]),
                            json!({"blue":[node],"candidates":lines(back)}),
                        ));
                    } else if i < chain.len() - 1 {
                        reasons.push(reason("relay",json!([n.remain,maximum]),json!({"orange":[node],"blocked":lines(forward),"candidates":lines(back)})));
                    } else {
                        reasons.push(reason(
                            "diagonalLimit",
                            json!([n.remain, maximum]),
                            json!({"blue":[node],"candidates":lines(forward)}),
                        ));
                        for d in back {
                            if draw[d] > 0 {
                                reasons.push(reason(
                                    "add",
                                    json!([draw[d]]),
                                    json!({"forced":[[node,n.adj[d]]]}),
                                ));
                            }
                        }
                    }
                }
                self.draw(id, draw);
                if ab && self.stack.is_empty() {
                    self.nums[id].checked = false;
                    self.stack.push(id);
                }
                log.reasons = Some(reasons);
                self.logs.push(log);
                return true;
            }
        }
        false
    }
    fn pinch_conflict(&self, id: usize, along: usize, side: usize) -> Option<Vec<usize>> {
        let n = &self.nums[id];
        let limits = n.limits;
        let need = n.remain;
        if need == 0 || limits[along] == 0 || limits[OPP[along]] == 0 {
            return None;
        }
        let across = OPP[side];
        if limits[side] + limits[across] < need {
            return Some(vec![id]);
        }
        if limits[side] != 0 && limits[across] != 0 {
            return None;
        }
        let dir = if limits[side] != 0 { side } else { across };
        let other = n.adj[dir];
        if other == NONE || self.nums[other].remain != need {
            return None;
        }
        let a = &self.islands[n.parent];
        let b = &self.islands[self.nums[other].parent];
        if n.parent == self.nums[other].parent
            || a.active.len() != 1
            || b.active.len() != 1
            || a.members.len() + b.members.len() == self.nums.len()
        {
            return None;
        }
        Some(vec![id, other])
    }
    pub fn wall(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        for from in 0..self.nums.len() {
            if self.nums[from].remain == 0 {
                continue;
            }
            for along in [2, 3] {
                let a = &self.nums[from];
                if a.limits[along] == 0 {
                    continue;
                }
                let to = a.adj[along];
                let b = &self.nums[to];
                let back = OPP[along];
                if b.limits[back] == 0 {
                    continue;
                }
                for side in [NEXT[along], PREV[along]] {
                    let across = OPP[side];
                    if a.limits[side] == 0
                        || b.limits[side] == 0
                        || a.remain <= a.limits[back] + a.limits[across]
                        || b.remain <= b.limits[along] + b.limits[across]
                    {
                        continue;
                    }
                    let first = self.board.crossings(from, side, along);
                    if first.is_empty() {
                        continue;
                    }
                    for id in self.board.crossings(to, side, back) {
                        if !first.contains(&id) {
                            continue;
                        }
                        let Some(ids) = self.pinch_conflict(id, along, side) else {
                            continue;
                        };
                        let middle = &self.nums[id];
                        let blocked_edges = [[id, middle.adj[along]], [id, middle.adj[back]]];
                        let reasons = vec![
                            reason(
                                "pinch",
                                json!([
                                    a.remain - a.limits[back] - a.limits[across],
                                    b.remain - b.limits[along] - b.limits[across]
                                ]),
                                json!({"blocked":[[from,to]],"candidates":[[from,a.adj[side]],[to,b.adj[side]]]}),
                            ),
                            if ids.len() == 1 {
                                reason(
                                    "pinched",
                                    json!([
                                        middle.remain,
                                        middle.limits[side] + middle.limits[across]
                                    ]),
                                    json!({"orange":ids,"blocked":blocked_edges}),
                                )
                            } else {
                                reason(
                                    "isolated",
                                    json!([]),
                                    json!({"orange":ids,"blocked":blocked_edges,"candidates":[[id,ids[1]]]}),
                                )
                            },
                            reason("add", json!([1]), json!({"forced":[[from,to]]})),
                        ];
                        let draw = one(along, 1);
                        self.draw(from, draw);
                        for end in [from, to] {
                            self.nums[end].checked = false;
                            self.stack.push(end);
                        }
                        let mut checked = vec![from, to];
                        checked.extend(ids);
                        let mut log = Log::new("1W00", checked, vec![from], vec![draw]);
                        log.reasons = Some(reasons);
                        self.logs.push(log);
                        return true;
                    }
                }
            }
        }
        false
    }
    pub fn preview(&self, id: usize) -> crate::num::Logic {
        let proposed = self.nums[id].preview();
        if proposed.1.starts_with('9') && proposed.1 != "901" && self.can_join_all(id) {
            ([0; 4], "000")
        } else {
            proposed
        }
    }
    pub fn inactivate_white_exits(&mut self) {
        for n in &self.nums {
            if !n.unknown {
                continue;
            }
            let external = DIRS.into_iter().any(|d| {
                n.adj[d] != NONE
                    && self.nums[n.adj[d]].parent != n.parent
                    && color_balance::edge(&self.nums, n.id, d).limit > 0
            });
            if !external && self.islands[n.parent].active.contains(&n.id) {
                self.islands[n.parent].inactivate(n.id);
            }
        }
    }
    pub fn apply_white(&mut self, m: crate::white_hints::Change) {
        let e = m.edge;
        let (code, targets, draws) = if m.add > 0 {
            let draw = one(e.dir, m.add);
            self.draw(e.a, draw);
            (m.code, vec![e.a], vec![draw])
        } else {
            (
                if m.max > 0 && m.code == "1H00" {
                    "1H05"
                } else {
                    m.code
                },
                vec![e.a, e.b],
                if m.max > 0 {
                    vec![[0; 4]]
                } else {
                    blocked(e.dir)
                },
            )
        };
        let limit = m.max - self.nums[e.a].hands[e.dir];
        self.set_pair(e.a, e.b, e.dir, limit);
        let mut log = Log::new(code, m.checked, targets, draws);
        log.reasons = m.reasons;
        self.logs.push(log);
    }
    fn logic_solve(&mut self) -> &'static str {
        self.limit_dead_ends();
        loop {
            while let Some(id) = self.stack.pop() {
                if self.nums[id].checked {
                    continue;
                }
                let (draw, code) = self.preview(id);
                if code == "ERR" {
                    self.error = true;
                    return "ERR";
                }
                if code.starts_with('9') {
                    self.logs.push(Log::local(code, id, draw));
                    return code;
                }
                if code.starts_with('0') {
                    self.nums[id].checked = true;
                    continue;
                }
                self.logs.push(crate::number_reasons::number_log(
                    &self.nums[id],
                    draw,
                    code,
                ));
                // The origin is marked checked before notifying the other ends.
                self.nums[id].draw_self(draw);
                self.nums[id].checked = true;
                let r = self.nums[id].remain;
                for d in DIRS {
                    self.line(id, r, draw[d], d);
                }
                if r == 0 {
                    self.inactivate(id);
                }
                if self.error {
                    return "ERR";
                }
            }
            let changed = self.end_islands();
            self.limit_dead_ends();
            if !changed && self.stack.is_empty() {
                break;
            }
        }
        self.result()
    }
    pub fn snapshot(&self) -> Self {
        Self {
            board: Rc::clone(&self.board),
            nums: self.nums.clone(),
            islands: self.islands.clone(),
            stack: Vec::new(),
            logs: Vec::new(),
            current: self.current,
            error: self.error,
            has_unknown: self.has_unknown,
            previous_trial: self.previous_trial,
            in_trial: self.in_trial,
            odd_chains: self.odd_chains.clone(),
            gates: self.gates.clone(),
        }
    }
    fn trial_copy(&mut self) -> Self {
        let mut trial = self.snapshot();
        trial.stack = std::mem::take(&mut self.stack);
        trial.previous_trial = None;
        trial.in_trial = true;
        trial
    }
    fn return_trial(&mut self, trial: &mut Self) {
        self.stack = std::mem::take(&mut trial.stack);
        self.error |= trial.error;
    }
    fn branch(&self, terminal: Option<&'static str>, continued: bool) -> Branch {
        let closed = if matches!(terminal, Some("902" | "903")) {
            self.closed()
        } else {
            vec![]
        };
        Branch {
            logs: self.logs.clone(),
            terminal,
            replay_terminal: terminal,
            closed,
            continued,
        }
    }
    pub fn closed(&self) -> Vec<Vec<usize>> {
        self.islands
            .iter()
            .filter(|i| {
                i.active.is_empty() && !i.members.is_empty() && i.members.len() < self.nums.len()
            })
            .map(|i| i.members.clone())
            .collect()
    }
    pub fn trial_solve(&mut self, depth: u32, max_depth: u32) -> bool {
        use crate::trial_order::{self, TrialEdge};
        let mut candidates = vec![];
        for i in 0..self.nums.len() {
            let a = (self.current + i) % self.nums.len();
            if self.nums[a].remain <= 0 {
                continue;
            }
            for dir in [0, 1] {
                if self.nums[a].limits[dir] > 0 {
                    candidates.push(TrialEdge {
                        a,
                        b: self.nums[a].adj[dir],
                        dir,
                    });
                }
            }
        }
        for ranked in trial_order::order(&self.nums, candidates, self.previous_trial) {
            let e = ranked.candidate;
            let before = self.nums[e.a].hands[e.dir];
            if self.try_dir(depth, max_depth, e.a, e.dir, &ranked.reasons) {
                self.previous_trial =
                    (before == 0 && self.nums[e.a].hands[e.dir] == 1).then_some(e);
                return true;
            }
            if self.error {
                return false;
            }
        }
        false
    }
    fn try_dir(
        &mut self,
        depth: u32,
        max_depth: u32,
        id: usize,
        d: usize,
        reasons: &[serde_json::Value],
    ) -> bool {
        let to = self.nums[id].adj[d];
        let back = OPP[d];
        let mut check = |i: usize, dir: usize| {
            let mut n = self.nums[i].clone();
            let changed = n.set_limit(dir, 0);
            if changed {
                self.nums[i].checked = false;
            }
            if n.checked {
                "001"
            } else {
                n.preview().1
            }
        };
        let a = check(id, d);
        let b = check(to, back);
        if a == "ERR" || b == "ERR" {
            self.error = true;
            return false;
        }
        if a.starts_with('1') || b.starts_with('1') {
            let mut trial = self.trial_copy();
            {
                if trial.nums[id].set_limit(d, 0) {
                    trial.stack.push(id);
                }
                if trial.nums[to].set_limit(back, 0) {
                    trial.stack.push(to);
                }
            }
            trial
                .logs
                .push(Log::new("1T1S", vec![], vec![id, to], blocked(d)));
            let mut result = trial.logic_solve();
            let mut code = "1T19";
            let mut checked = vec![id];
            if result == "091" && depth < max_depth {
                while trial.trial_solve(depth + 1, max_depth) {
                    result = trial.logic_solve();
                    if result.starts_with('9') {
                        code = "1T39";
                        checked.clear();
                        break;
                    }
                    if result != "091" {
                        break;
                    }
                }
            }
            self.return_trial(&mut trial);
            if result.starts_with('9') {
                let mut log = Log::new(code, checked, vec![id], vec![one(d, 1)]);
                let mut branch = trial.branch(Some(result), false);
                branch.logs[0].reasons = Some(reasons.to_vec());
                log.branch = Some(Box::new(branch));
                self.logs.push(log);
                self.draw_one(id, 1, d);
                return true;
            }
            if result == "010" || self.error {
                return false;
            }
        }
        if self.nums[id].hands[d] == 0 {
            let mut trial = self.trial_copy();
            trial.draw_one(id, 1, d);
            trial
                .logs
                .push(Log::new("1T2S", vec![], vec![id], vec![one(d, 1)]));
            let result = trial.logic_solve();
            self.return_trial(&mut trial);
            if result.starts_with('9') {
                let mut log = Log::new("1T29", vec![id], vec![id, to], blocked(d));
                let mut branch = trial.branch(Some(result), false);
                branch.logs[0].reasons = Some(reasons.to_vec());
                log.branch = Some(Box::new(branch));
                self.logs.push(log);
                self.set_pair(id, to, d, 0);
                self.stack.extend([id, to]);
                return true;
            }
        }
        false
    }
    pub fn try_remain0(&mut self, id: usize) -> bool {
        let n = self.nums[id].clone();
        let remain = n.remain;
        if n.unknown
            || !(1..=2).contains(&remain)
            || self.islands[n.parent].active.len() == 1
            || !n.limits.contains(&remain)
        {
            return false;
        }
        let mut trial = self.trial_copy();
        let mut targets = vec![];
        let mut draws = vec![];
        let mut dir = 0;
        for d in DIRS {
            if n.limits[d] > 0 && (n.hands[d] > 0 || n.limits[d] != remain) {
                let to = n.adj[d];
                trial.set_pair(id, to, d, 0);
                trial.stack.push(to);
                targets.push(to);
                draws.push(one(OPP[d], -1));
                dir = d;
            }
        }
        if targets.is_empty() {
            self.return_trial(&mut trial);
            return false;
        }
        trial.stack.push(id);
        trial
            .logs
            .push(Log::new("1T4S", vec![id], targets.clone(), draws));
        let result = trial.logic_solve();
        self.return_trial(&mut trial);
        if result.starts_with('9') {
            if targets.len() == 1 {
                self.draw_one(id, 1, dir);
                let mut log = Log::local("1T49", id, one(dir, 1));
                let mut branch = trial.branch(Some(result), false);
                branch.terminal = None;
                log.branch = Some(Box::new(branch));
                self.logs.push(log);
                return true;
            }
        } else if !self.error {
            let t = &trial.nums[id];
            let isl = &trial.islands[t.parent];
            if t.hands == n.hands && isl.active.len() == usize::from(t.remain > 0) {
                let mut changed = false;
                for d in DIRS {
                    if n.hands[d] == 0 && n.limits[d] == remain {
                        let to = n.adj[d];
                        if !trial.covers_board(id, to) && self.nums[to].set_end_dir(OPP[d], remain)
                        {
                            self.stack.push(to);
                            changed = true;
                            let mut log = Log::new("1T41", vec![id], vec![to], vec![[0; 4]]);
                            log.reasons = Some(vec![reason(
                                "notifyEnd",
                                json!([remain]),
                                json!({"blue":[to],"orange":[id],"candidates":[[to,id]]}),
                            )]);
                            let mut branch = trial.branch(None, true);
                            branch.closed = vec![isl.members.clone()];
                            log.branch = Some(Box::new(branch));
                            self.logs.push(log);
                        }
                    }
                }
                return changed;
            }
        }
        false
    }
}
