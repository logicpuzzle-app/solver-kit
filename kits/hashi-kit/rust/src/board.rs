// HashiBoard.ts, ResultLog.ts
use crate::{
    ab, blocked,
    color_balance::{self, Move},
    cut_edges, insert,
    island::Component,
    num::Num,
    one, parity_chain, spanning_tree, Board, Bridge, Draw, DIRS, NEXT, NONE, OPP, PREV,
};
use std::rc::Rc;
#[derive(Clone, Debug)]
pub(crate) struct Log {
    pub code: &'static str,
    pub checked: Vec<usize>,
    pub targets: Vec<usize>,
    pub draws: Vec<Draw>,
    pub branch: Option<Box<Branch>>,
    pub crossing: bool,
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
        } else if self.has_unknown
            && self.nums.iter().any(|n| {
                (n.unknown && n.remain == 0 && n.hands == [0; 4])
                    || (!n.unknown && n.remain > n.limits.iter().sum())
            })
        {
            "901"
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
    // Mixed boards keep both ends of each capacity in sync. A free island's
    // remaining capacity can reach zero even when no bridge has been added.
    fn reduce_mixed_limit(&mut self, id: usize, d: usize, max: i32) {
        let was_open = self.nums[id].remain > 0;
        if self.nums[id].set_limit(d, max) {
            self.stack.push(id);
            if was_open && self.nums[id].remain == 0 {
                self.inactivate(id);
            }
        }
    }
    fn draw_mixed(&mut self, id: usize, draw: Draw) {
        if DIRS
            .iter()
            .any(|&d| draw[d] < 0 || draw[d] > self.nums[id].limits[d])
            || draw.iter().sum::<i32>() > self.nums[id].remain
        {
            self.error = true;
            return;
        }
        let mut changed = vec![id];
        for d in DIRS {
            let h = draw[d];
            if h == 0 {
                continue;
            }
            let to = self.nums[id].adj[d];
            self.nums[id].draw_single(d, h);
            self.nums[to].draw_single(OPP[d], h);
            self.merge(self.nums[id].parent, self.nums[to].parent);
            changed.push(to);
            for (target, dir) in self.crossing_limits(id, d) {
                let other = self.nums[target].adj[dir];
                if other != NONE {
                    self.set_pair(target, other, dir, 0);
                }
            }
        }
        for &n in &changed {
            if self.nums[n].remain == 0 && self.islands[self.nums[n].parent].active.contains(&n) {
                self.inactivate(n);
            }
            for d in DIRS {
                let to = self.nums[n].adj[d];
                if to != NONE {
                    let max = self.nums[n]
                        .remain
                        .min(self.nums[to].remain)
                        .min(self.nums[n].limits[d])
                        .min(self.nums[to].limits[OPP[d]]);
                    self.set_pair(n, to, d, max);
                }
            }
        }
        self.stack.extend(changed);
    }
    pub fn draw(&mut self, id: usize, draw: Draw) {
        if self.has_unknown {
            self.draw_mixed(id, draw);
            return;
        }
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
        if self.has_unknown {
            self.draw_mixed(id, one(dir, hon));
            return;
        }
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
        if self.has_unknown {
            self.reduce_mixed_limit(a, d, max);
            self.reduce_mixed_limit(b, OPP[d], max);
        } else {
            self.nums[a].set_limit(d, max);
            self.nums[b].set_limit(OPP[d], max);
        }
    }
    pub fn limit_dead_ends(&mut self) {
        for (from, to, dir) in cut_edges::dead_end_pairs(&self.nums) {
            if self.nums[from].limits[dir] < 2 || self.nums[to].limits[OPP[dir]] < 2 {
                continue;
            }
            self.set_pair(from, to, dir, 1);
            self.stack.extend([from, to]);
        }
    }
    pub fn update_pair(&mut self, a: usize, b: usize, dir: usize) -> bool {
        if self.nums[a].unknown || self.nums[b].unknown {
            return false;
        }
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
                if active.len() == 1 && members.len() > 1 {
                    let id = active[0];
                    let r = self.nums[id].remain;
                    if self.nums[id].set_end() {
                        result = true;
                        self.logs
                            .push(Log::new("1I11", members, vec![id], vec![[0; 4]]));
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
                        self.logs
                            .push(Log::new("1I12", vec![id], targets, vec![[0; 4]]));
                    }
                } else if active.len() == 2 && members.len() > 2 {
                    let (a, b) = (active[0], active[1]);
                    if let Some(d) = self.nums[a].adj.iter().position(|&id| id == b) {
                        if self.update_pair(a, b, d) {
                            self.stack.extend([a, b]);
                            self.logs
                                .push(Log::new("1I21", members, active, vec![[0; 4]]));
                            result = true;
                        }
                    }
                }
            }
            self.islands[i].checked = true;
        }
        result
    }
    pub fn cut(&mut self, mode: i32) -> bool {
        let Some(e) = cut_edges::cuts(&self.nums, mode).first().copied() else {
            return false;
        };
        let draw = one(e.dir, 1);
        self.draw(e.from, draw);
        for id in [e.from, e.to] {
            self.nums[id].checked = false;
            self.stack.push(id);
        }
        self.logs.push(Log::new(
            if mode == 0 { "1G00" } else { "1G01" },
            vec![e.from, e.to],
            vec![e.from],
            vec![draw],
        ));
        true
    }
    pub fn cut_end(&mut self) -> bool {
        let Some(cut_edges::CutEnd {
            count,
            targets: ts,
            checked,
        }) = cut_edges::cut_ends(&self.nums)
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
        self.logs.push(Log::new("1G02", checked, targets, draws));
        true
    }
    pub fn one_edge(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let Some((e, checked, total, add)) = cut_edges::one_edge(&self.nums) else {
            return false;
        };
        let code = if total == 1 { "1G05" } else { "1G06" };
        if add != 0 {
            let draw = one(e.dir, add);
            self.draw(e.from, draw);
            self.logs
                .push(Log::new(code, checked, vec![e.from], vec![draw]));
        } else {
            self.logs
                .push(Log::new(code, checked, vec![e.from, e.to], blocked(e.dir)));
        }
        self.set_pair(e.from, e.to, e.dir, 0);
        self.stack.extend([e.from, e.to]);
        true
    }
    pub fn two_edge(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let Some((e, checked)) = cut_edges::two_edge(&self.nums) else {
            return false;
        };
        let draw = one(e.dir, 1);
        self.draw(e.from, draw);
        self.stack.extend([e.from, e.to]);
        self.logs
            .push(Log::new("1G03", checked, vec![e.from], vec![draw]));
        true
    }
    pub fn tree(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        let changes = spanning_tree::limits(&self.nums);
        if changes.is_empty() {
            return false;
        }
        let mut targets = vec![];
        let mut draws = vec![];
        for (a, b, d, max) in changes {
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
        self.logs.push(Log::new("1G04", checked, targets, draws));
        true
    }
    pub fn parity(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        for isl in &self.islands {
            if isl.members.len() == self.nums.len() {
                continue;
            }
            let Some(path) = parity_chain::path(&self.nums, &isl.active) else {
                continue;
            };
            if path.len() % 2 == 1 {
                let mut targets = vec![];
                for id in [path[0], *path.last().unwrap()] {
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
                        }
                    }
                }
                if targets.is_empty() {
                    continue;
                }
                self.stack.extend(&targets);
                let draws = vec![[0; 4]; targets.len()];
                self.logs.push(Log::new("1I31", path, targets, draws));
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
                self.logs
                    .push(Log::new("1I32", path, vec![from], vec![draw]));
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
        if self.has_unknown {
            return false;
        }
        ab::balance(&self.nums).is_some_and(|(m, k)| self.apply_balance(m, k))
    }
    fn find_chain(&self, id: usize, area: usize) -> Option<Vec<usize>> {
        let next = NEXT[area];
        let candidates = self.board.crossings(id, area, next);
        if candidates.is_empty() {
            return None;
        }
        for other in self.board.crossings(id, next, area) {
            if !candidates.contains(&other) {
                continue;
            }
            match self.nums[other].min1(OPP[area]) {
                2 | 3 => return Some(vec![other, id]),
                1 => {
                    if let Some(mut chain) = self.find_chain(other, area) {
                        chain.push(id);
                        return Some(chain);
                    }
                }
                _ => {}
            }
        }
        None
    }
    pub fn chain(&mut self) -> bool {
        if self.has_unknown {
            return false;
        }
        for _ in 0..self.nums.len() {
            let id = self.current;
            self.current = (id + 1) % self.nums.len();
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
                let Some(mut chain) = self.find_chain(id, area) else {
                    continue;
                };
                self.draw(id, draw);
                chain.reverse();
                self.logs
                    .push(Log::new("1M00", chain, vec![id], vec![draw]));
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
                        let Some(reason) = self.pinch_conflict(id, along, side) else {
                            continue;
                        };
                        let draw = one(along, 1);
                        self.draw(from, draw);
                        for end in [from, to] {
                            self.nums[end].checked = false;
                            self.stack.push(end);
                        }
                        let mut checked = vec![from, to];
                        checked.extend(reason);
                        self.logs
                            .push(Log::new("1W00", checked, vec![from], vec![draw]));
                        return true;
                    }
                }
            }
        }
        false
    }
    // End markers can survive a component merge. On a mixed board, an
    // apparent dead end may now connect the last two components. Check local
    // assignments that would refute such a deduction against the current
    // bridge capacities and connectivity before using it.
    pub fn preview(&self, id: usize) -> crate::num::Logic {
        let n = &self.nums[id];
        let mut proposed = n.preview();
        // "Isolated" is wrong when the number can join every island at once.
        if proposed.1.starts_with('9') && proposed.1 != "901" && self.can_join_all(id) {
            proposed = ([0; 4], "000");
        }
        if !self.has_unknown || n.unknown || n.remain == 0 {
            return proposed;
        }
        let (draw, code) = proposed;
        if !code.starts_with('1') && !code.starts_with('9') {
            return proposed;
        }
        let slack = n.limits.iter().sum::<i32>() - n.remain;
        if slack < 0 {
            return ([0; 4], "901");
        }
        let minimum = n.limits.map(|limit| (limit - slack).max(0));
        if code.starts_with('1') && DIRS.iter().all(|&d| draw[d] <= minimum[d]) {
            return proposed;
        }
        for a in 0..=n.limits[0] {
            for b in 0..=n.limits[1] {
                for c in 0..=n.limits[2] {
                    let d = n.remain - a - b - c;
                    if !(0..=n.limits[3]).contains(&d) {
                        continue;
                    }
                    let assignment = [a, b, c, d];
                    if code.starts_with('1') && DIRS.iter().all(|&i| assignment[i] >= draw[i]) {
                        continue;
                    }
                    let mut copy = self.snapshot();
                    copy.draw_mixed(id, assignment);
                    if !copy.error && !copy.result().starts_with('9') && copy.possibly_connected() {
                        return if minimum.contains(&1) || minimum.contains(&2) {
                            (minimum, "1B00")
                        } else {
                            ([0; 4], "000")
                        };
                    }
                }
            }
        }
        proposed
    }
    fn possibly_connected(&self) -> bool {
        if self.nums.is_empty() {
            return true;
        }
        let mut seen = vec![false; self.nums.len()];
        seen[0] = true;
        let mut reached = vec![0];
        let mut i = 0;
        while i < reached.len() {
            let n = &self.nums[reached[i]];
            i += 1;
            for d in DIRS {
                let to = n.adj[d];
                if to != NONE && !seen[to] && (n.hands[d] > 0 || n.limits[d] > 0) {
                    seen[to] = true;
                    reached.push(to);
                }
            }
        }
        reached.len() == self.nums.len()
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
                self.logs.push(Log::local(code, id, draw));
                if self.has_unknown {
                    self.draw_mixed(id, draw);
                    if self.error {
                        return "ERR";
                    }
                    continue;
                }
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
            gates: self.gates.clone(),
        }
    }
    fn trial_copy(&mut self) -> Self {
        let mut trial = self.snapshot();
        trial.stack = std::mem::take(&mut self.stack);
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
        let mut id = self.current;
        for _ in 0..self.nums.len() {
            if self.nums[id].remain > 0 {
                for d in [0, 1] {
                    if self.nums[id].limits[d] > 0 && self.try_dir(depth, max_depth, id, d) {
                        return true;
                    }
                    if self.error {
                        return false;
                    }
                }
            }
            id = (id + 1) % self.nums.len();
        }
        false
    }
    fn try_dir(&mut self, depth: u32, max_depth: u32, id: usize, d: usize) -> bool {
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
        // A free endpoint can also change connectivity when removal closes it,
        // even if its own preview has no bridge to add. Other exclusions keep
        // the upstream rule of starting from a local consequence.
        if a.starts_with('1')
            || b.starts_with('1')
            || (self.has_unknown
                && (a.starts_with('9')
                    || b.starts_with('9')
                    || (self.nums[id].unknown && self.nums[id].remain == self.nums[id].limits[d])
                    || (self.nums[to].unknown
                        && self.nums[to].remain == self.nums[to].limits[back])))
        {
            let mut trial = self.trial_copy();
            if trial.has_unknown {
                trial.set_pair(id, to, d, 0);
            } else {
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
                log.branch = Some(Box::new(trial.branch(Some(result), false)));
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
                log.branch = Some(Box::new(trial.branch(Some(result), false)));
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
                            let mut log = Log::new("1T41", vec![id], vec![to], vec![one(d, -1)]);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_closes_when_last_capacity_is_blocked() {
        let mut b = Solver::new(Board::parse("hashi/3/1/1.1").unwrap());
        b.draw_one(0, 1, 2);
        assert_eq!(b.nums[1].remain, 1);
        b.set_pair(1, 2, 2, 0);
        assert_eq!(b.nums[1].remain, 0);
        assert!(b.islands[b.nums[1].parent].active.is_empty());
        assert_eq!(b.result(), "901");
    }

    #[test]
    fn crossing_closes_unconnected_unknowns() {
        let mut b = Solver::new(Board::parse("hashi/3/3/g.g1g1g.g").unwrap());
        b.draw_one(1, 1, 2);
        for id in [0, 3] {
            assert_eq!(b.nums[id].limits, [0; 4]);
            assert_eq!(b.nums[id].remain, 0);
            assert!(b.islands[b.nums[id].parent].active.is_empty());
        }
        assert_eq!(b.result(), "901");
    }

    #[test]
    fn mixed_end_markers_do_not_prevent_connecting_all_islands() {
        let mut b = Solver::new(Board::parse("hashi/3/3/g1g.2.2g2").unwrap());
        b.draw_one(2, 1, 1);
        // The remaining islands can form a path connecting both sides.
        // A previously recorded dead-end marker on either side is insufficient
        // to declare a contradiction after the upper island has been joined.
        b.nums[2].set_end_dir(0, 1);
        b.nums[2].set_end_dir(2, 1);
        assert_eq!(b.nums[2].preview().1, "9121");
        assert_eq!(b.preview(2).1, "000");
    }
}
