//! Conflict-driven search for exact covers. At-most-one constraints are
//! propagated directly from their incidence lists, avoiding quadratic clauses.
use std::collections::BinaryHeap;

type Lit = usize;
const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
enum Reason {
    Decision,
    Clause(usize),
    Excluded(usize),
    Upper(usize),
    Lower(usize),
    Connectivity(usize),
}

pub(super) struct Cardinality {
    pub vars: Vec<usize>,
    pub root: usize,
    pub min: usize,
    pub max: usize,
    pub links: Vec<u128>,
}

pub(super) struct Sat {
    clauses: Vec<Vec<Lit>>,
    watches: Vec<Vec<usize>>,
    groups: Vec<Vec<usize>>,
    memberships: Vec<Vec<usize>>,
    cards: Vec<Cardinality>,
    card_of: Vec<usize>,
    card_counts: Vec<[usize; 2]>,
    card_masks: Vec<[u128; 2]>,
    reachable_cache: Vec<Option<(u128, u128)>>,
    card_slot: Vec<usize>,
    group_counts: Vec<[usize; 2]>,
    position: Vec<usize>,
    phase: Vec<usize>,
    values: Vec<i8>,
    levels: Vec<usize>,
    reasons: Vec<Reason>,
    trail: Vec<Lit>,
    boundaries: Vec<usize>,
    head: usize,
    activity: Vec<u64>,
    heap: BinaryHeap<(u64, std::cmp::Reverse<usize>)>,
    heap_score: Vec<u64>,
    bump: u64,
    seen: Vec<bool>,
    preferred: usize,
    pub work: u64,
    pub nodes: u64,
    pub depth: u32,
}

pub(super) enum Outcome {
    Model(Vec<usize>),
    Unsat,
    Unknown,
}

impl Sat {
    pub fn new(variables: usize, groups: Vec<Vec<usize>>) -> Self {
        let mut memberships = vec![Vec::new(); variables];
        for (i, group) in groups.iter().enumerate() {
            for &v in group {
                memberships[v].push(i);
            }
        }
        let group_counts = groups.iter().map(|g| [g.len(), 0]).collect();
        Self {
            clauses: Vec::new(),
            watches: vec![Vec::new(); variables * 2],
            groups,
            memberships,
            cards: Vec::new(),
            card_of: vec![NONE; variables],
            card_counts: Vec::new(),
            card_masks: Vec::new(),
            reachable_cache: Vec::new(),
            card_slot: vec![0; variables],
            group_counts,
            position: vec![0; variables],
            phase: vec![0; variables],
            values: vec![0; variables],
            levels: vec![0; variables],
            reasons: vec![Reason::Decision; variables],
            trail: Vec::new(),
            boundaries: Vec::new(),
            head: 0,
            activity: vec![0; variables],
            heap: BinaryHeap::new(),
            heap_score: vec![0; variables],
            bump: 32,
            seen: vec![false; variables],
            preferred: 0,
            work: 0,
            nodes: 0,
            depth: 0,
        }
    }

    fn value(&self, lit: Lit) -> i8 {
        if lit & 1 == 0 {
            self.values[lit / 2]
        } else {
            -self.values[lit / 2]
        }
    }

    fn assign(&mut self, lit: Lit, reason: Reason) -> bool {
        let value = self.value(lit);
        if value != 0 {
            return value > 0;
        }
        let v = lit / 2;
        self.values[v] = if lit & 1 == 0 { 1 } else { -1 };
        self.levels[v] = self.boundaries.len();
        self.reasons[v] = reason;
        self.position[v] = self.trail.len();
        self.phase[v] = lit & 1;
        if self.preferred != 0 {
            for &group in &self.memberships[v] {
                self.group_counts[group][0] -= 1;
                self.group_counts[group][1] += usize::from(lit & 1 == 0);
            }
        }
        self.work += self.memberships[v].len() as u64;
        if self.card_of[v] != NONE {
            self.card_counts[self.card_of[v]][lit & 1] += 1;
            self.card_masks[self.card_of[v]][lit & 1] |= 1 << self.card_slot[v];
            self.work += 1;
        }
        self.trail.push(lit);
        self.work += 1;
        true
    }

    // Clauses are supplied at the root or with their first literal
    // asserting after a backjump.
    pub fn add(&mut self, clause: Vec<Lit>) -> bool {
        let id = self.clauses.len();
        self.work += clause.len() as u64;
        if clause.is_empty() {
            return false;
        }
        self.watches[clause[0]].push(id);
        if clause.len() > 1 {
            self.watches[clause[1]].push(id);
        }
        let unit = clause.len() == 1;
        let first = clause[0];
        self.clauses.push(clause);
        !unit || self.assign(first, Reason::Clause(id))
    }

    pub fn initialize(&mut self) -> bool {
        for i in 0..self.groups.len() {
            let clause = self.groups[i].iter().map(|&v| v * 2).collect();
            if !self.add(clause) {
                return false;
            }
        }
        true
    }

    pub fn cardinalities(&mut self, cards: Vec<Cardinality>) {
        for (k, card) in cards.iter().enumerate() {
            for (i, &v) in card.vars.iter().enumerate() {
                self.card_of[v] = k;
                self.card_slot[v] = i;
            }
        }
        self.card_counts = vec![[0; 2]; cards.len()];
        self.card_masks = vec![[0; 2]; cards.len()];
        self.reachable_cache = vec![None; cards.len()];
        self.cards = cards;
    }

    fn card_reason(&self, k: usize, upper: bool, pivot: Lit) -> Vec<Lit> {
        let card = &self.cards[k];
        let mut clause = vec![pivot];
        if !upper {
            clause.push(card.root * 2 + 1);
        }
        let count = if upper {
            card.max
        } else {
            card.vars.len() - card.min
        };
        let value = if upper { 1 } else { -1 };
        clause.extend(
            card.vars
                .iter()
                .copied()
                .filter(|&v| self.values[v] == value && self.position[v] < self.position[pivot / 2])
                .take(count)
                .map(|v| v * 2 + usize::from(upper)),
        );
        clause
    }

    fn connected(links: &[u128], root: u128, allowed: u128) -> u128 {
        let mut reached = root;
        let mut wave = root;
        while wave != 0 {
            let i = wave.trailing_zeros() as usize;
            wave &= wave - 1;
            let next = links[i] & allowed & !reached;
            reached |= next;
            wave |= next;
        }
        reached
    }

    fn connectivity_reason(&self, k: usize, pivot: Lit, earlier_only: bool) -> Vec<Lit> {
        let card = &self.cards[k];
        let v = pivot / 2;
        let mut allowed = u128::MAX >> (128 - card.vars.len());
        for (i, &j) in card.vars.iter().enumerate() {
            if self.values[j] < 0 && (!earlier_only || self.position[j] < self.position[v]) {
                allowed &= !(1 << i);
            }
        }
        let mut component = Self::connected(&card.links, 1 << self.card_slot[v], allowed);
        let mut frontier = 0;
        let mask = component;
        while component != 0 {
            let i = component.trailing_zeros() as usize;
            component &= component - 1;
            frontier |= card.links[i];
        }
        let mut clause = vec![pivot];
        frontier &= !mask;
        while frontier != 0 {
            let i = frontier.trailing_zeros() as usize;
            frontier &= frontier - 1;
            clause.push(card.vars[i] * 2);
        }
        clause
    }

    fn propagate_connectivity(&mut self, k: usize) -> Option<Vec<Lit>> {
        let card = &self.cards[k];
        if card.links.is_empty() || self.values[card.root] != 1 {
            return None;
        }
        let allowed = (u128::MAX >> (128 - card.vars.len())) & !self.card_masks[k][1];
        let reachable = match self.reachable_cache[k] {
            Some((prior, reachable)) if prior == allowed => reachable,
            _ => {
                let reachable =
                    Self::connected(&card.links, 1 << self.card_slot[card.root], allowed);
                self.work += reachable.count_ones() as u64;
                self.reachable_cache[k] = Some((allowed, reachable));
                reachable
            }
        };
        let mut excluded = allowed & !reachable;
        if excluded & self.card_masks[k][0] != 0 {
            let i = (excluded & self.card_masks[k][0]).trailing_zeros() as usize;
            return Some(self.connectivity_reason(k, card.vars[i] * 2 + 1, false));
        }
        if excluded != 0 {
            // Removing unreachable members does not change the reachable
            // component. The next propagation can reuse that component.
            self.reachable_cache[k] = Some((reachable, reachable));
        }
        while excluded != 0 {
            let i = excluded.trailing_zeros() as usize;
            excluded &= excluded - 1;
            let v = self.cards[k].vars[i];
            self.assign(v * 2 + 1, Reason::Connectivity(k));
        }
        None
    }

    pub fn prefer_edges(&mut self, edges: usize) {
        self.preferred = edges;
    }

    fn propagate_card(&mut self, k: usize) -> Option<Vec<Lit>> {
        let card = &self.cards[k];
        // Every selected member implies the root. Until it is true,
        // size constraints are dormant and will run when that root
        // is propagated.
        if self.values[card.root] != 1 {
            return None;
        }
        let [yes, no] = self.card_counts[k];
        let root = card.root;
        let max = card.max;
        let allowed_no = card.vars.len() - card.min;
        self.work += 1;
        if yes > max {
            self.work += card.vars.len() as u64;
            return Some(
                card.vars
                    .iter()
                    .copied()
                    .filter(|&v| self.values[v] == 1)
                    .take(max + 1)
                    .map(|v| v * 2 + 1)
                    .collect(),
            );
        }
        if no > allowed_no {
            self.work += card.vars.len() as u64;
            let mut clause = vec![root * 2 + 1];
            clause.extend(
                card.vars
                    .iter()
                    .copied()
                    .filter(|&v| self.values[v] == -1)
                    .take(allowed_no + 1)
                    .map(|v| v * 2),
            );
            return Some(clause);
        }
        let upper = yes == max;
        let lower = no == allowed_no;
        if (upper || lower) && yes + no < card.vars.len() {
            let mut undecided = (u128::MAX >> (128 - card.vars.len()))
                & !(self.card_masks[k][0] | self.card_masks[k][1]);
            while undecided != 0 {
                let i = undecided.trailing_zeros() as usize;
                undecided &= undecided - 1;
                let v = self.cards[k].vars[i];
                self.work += 1;
                if upper {
                    self.assign(v * 2 + 1, Reason::Upper(k));
                } else {
                    self.assign(v * 2, Reason::Lower(k));
                }
            }
        }
        None
    }

    fn propagate(&mut self, cap: u64) -> Result<Option<Vec<Lit>>, ()> {
        while self.head < self.trail.len() {
            if self.work >= cap {
                return Err(());
            }
            let lit = self.trail[self.head];
            self.head += 1;
            if lit & 1 == 0 {
                let v = lit / 2;
                for i in 0..self.memberships[v].len() {
                    let group = self.memberships[v][i];
                    // The symbolic solver already maintains these counts.
                    // A group with one selected member and no unassigned
                    // members cannot propagate or conflict.
                    if self.preferred != 0 && self.group_counts[group] == [0, 1] {
                        self.work += 1;
                        continue;
                    }
                    for j in 0..self.groups[group].len() {
                        self.work += 1;
                        let other = self.groups[group][j];
                        if other != v
                            && self.values[other] >= 0
                            && !self.assign(other * 2 + 1, Reason::Excluded(v))
                        {
                            return Ok(Some(vec![lit ^ 1, other * 2 + 1]));
                        }
                    }
                }
            }
            let card = self.card_of[lit / 2];
            if card != NONE {
                if let Some(conflict) = self.propagate_connectivity(card) {
                    return Ok(Some(conflict));
                }
                if let Some(conflict) = self.propagate_card(card) {
                    return Ok(Some(conflict));
                }
            }
            let false_lit = lit ^ 1;
            let mut watching = std::mem::take(&mut self.watches[false_lit]);
            let mut kept = 0;
            let mut conflict = None;
            for pos in 0..watching.len() {
                let id = watching[pos];
                self.work += 1;
                let clause = &mut self.clauses[id];
                if clause[0] == false_lit && clause.len() > 1 {
                    clause.swap(0, 1);
                }
                let first = clause[0];
                if self.values[first / 2] * if first & 1 == 0 { 1 } else { -1 } > 0 {
                    watching[kept] = id;
                    kept += 1;
                    continue;
                }
                let mut replacement = None;
                for (i, &candidate) in clause.iter().enumerate().skip(2) {
                    self.work += 1;
                    if self.values[candidate / 2] * if candidate & 1 == 0 { 1 } else { -1 } >= 0 {
                        replacement = Some(i);
                        break;
                    }
                }
                if let Some(i) = replacement {
                    clause.swap(1, i);
                    self.watches[clause[1]].push(id);
                } else {
                    watching[kept] = id;
                    kept += 1;
                    if !self.assign(first, Reason::Clause(id)) {
                        conflict = Some(self.clauses[id].clone());
                        watching.copy_within(pos + 1.., kept);
                        kept += watching.len() - pos - 1;
                        break;
                    }
                }
            }
            watching.truncate(kept);
            self.watches[false_lit] = watching;
            if conflict.is_some() {
                return Ok(conflict);
            }
        }
        Ok(None)
    }

    fn backtrack(&mut self, level: usize) {
        if self.boundaries.len() <= level {
            return;
        }
        let start = self.boundaries[level];
        for lit in self.trail.drain(start..) {
            let v = lit / 2;
            self.values[v] = 0;
            if self.preferred != 0 {
                for &group in &self.memberships[v] {
                    self.group_counts[group][0] += 1;
                    self.group_counts[group][1] -= usize::from(lit & 1 == 0);
                }
            }
            self.work += self.memberships[v].len() as u64;
            if self.card_of[v] != NONE {
                self.card_counts[self.card_of[v]][lit & 1] -= 1;
                self.card_masks[self.card_of[v]][lit & 1] &= !(1 << self.card_slot[v]);
                self.work += 1;
            }
            if self.preferred == 0 {
                if self.activity[v] > 0 {
                    self.heap.push((self.activity[v], std::cmp::Reverse(v)));
                }
            } else if self.activity[v] > self.heap_score[v] {
                self.heap_score[v] = self.activity[v];
                self.heap.push((self.activity[v], std::cmp::Reverse(v)));
            }
        }
        self.boundaries.truncate(level);
        self.head = self.head.min(start);
    }

    fn analyze(&mut self, mut conflict: Vec<Lit>) -> (Vec<Lit>, usize) {
        let level = self.boundaries.len();
        let mut learned = vec![0];
        let mut pending = 0;
        let mut pos = self.trail.len();
        let mut resolved = NONE;
        let mut reason_clause = None;
        loop {
            let literals = match reason_clause {
                Some(id) => &self.clauses[id],
                None => &conflict,
            };
            for &lit in literals {
                let v = lit / 2;
                if v == resolved || self.seen[v] || self.levels[v] == 0 {
                    continue;
                }
                self.work += 1;
                self.seen[v] = true;
                self.activity[v] = self.activity[v].saturating_add(self.bump);
                if self.levels[v] == level {
                    pending += 1;
                } else {
                    learned.push(lit);
                }
            }
            let pivot = loop {
                pos -= 1;
                let lit = self.trail[pos];
                if self.seen[lit / 2] {
                    break lit;
                }
            };
            resolved = pivot / 2;
            self.seen[resolved] = false;
            pending -= 1;
            if pending == 0 {
                learned[0] = pivot ^ 1;
                break;
            }
            reason_clause = None;
            match self.reasons[resolved] {
                Reason::Clause(id) => {
                    reason_clause = Some(id);
                    self.work += self.clauses[id].len() as u64;
                    continue;
                }
                Reason::Excluded(other) => {
                    conflict.clear();
                    conflict.extend([other * 2 + 1, pivot]);
                }
                Reason::Upper(k) => conflict = self.card_reason(k, true, pivot),
                Reason::Lower(k) => conflict = self.card_reason(k, false, pivot),
                Reason::Connectivity(k) => conflict = self.connectivity_reason(k, pivot, true),
                Reason::Decision => unreachable!("last decision is the UIP"),
            }
            self.work += conflict.len() as u64;
        }
        for &lit in &learned {
            self.seen[lit / 2] = false;
        }
        let mut back = 0;
        if learned.len() > 1 {
            let index = (1..learned.len())
                .max_by_key(|&i| self.levels[learned[i] / 2])
                .unwrap();
            learned.swap(1, index);
            back = self.levels[learned[1] / 2];
        }
        self.bump = self.bump.saturating_add(self.bump / 16 + 1);
        if self.bump >= 1 << 55 {
            self.bump >>= 20;
            for a in &mut self.activity {
                *a >>= 20;
            }
            self.heap.clear();
            self.heap_score.fill(0);
        }
        (learned, back)
    }

    fn choose_cover(&mut self) -> Option<Lit> {
        while let Some((score, std::cmp::Reverse(v))) = self.heap.pop() {
            if self.values[v] == 0 && self.activity[v] == score {
                return Some(v * 2);
            }
        }
        let mut best = None;
        let mut minimum = usize::MAX;
        for group in &self.groups {
            let mut candidate = None;
            let mut count = 0;
            for &v in group {
                self.work += 1;
                if self.values[v] > 0 || count >= minimum {
                    candidate = None;
                    break;
                }
                if self.values[v] == 0 {
                    count += 1;
                    if candidate.is_none_or(|old| self.activity[v] > self.activity[old]) {
                        candidate = Some(v);
                    }
                }
            }
            if candidate.is_some() && count < minimum {
                minimum = count;
                best = candidate;
            }
        }
        best.or_else(|| self.values.iter().position(|&v| v == 0))
            .map(|v| v * 2)
    }

    fn choose(&mut self) -> Option<Lit> {
        if self.preferred == 0 {
            return self.choose_cover();
        }
        self.work += self.preferred as u64;
        if let Some(v) = (0..self.preferred)
            .filter(|&v| self.values[v] == 0)
            .max_by_key(|&v| (self.activity[v], std::cmp::Reverse(v)))
        {
            return Some(v * 2 + self.phase[v]);
        }
        while let Some((score, std::cmp::Reverse(v))) = self.heap.pop() {
            self.work += 1;
            if self.heap_score[v] == score {
                self.heap_score[v] = 0;
                if self.values[v] == 0 && self.activity[v] == score {
                    return Some(v * 2 + self.phase[v]);
                }
            }
        }
        self.work += self.groups.len() as u64;
        if let Some((k, _)) = self
            .group_counts
            .iter()
            .enumerate()
            .filter(|(_, &[remaining, satisfied])| remaining > 0 && satisfied == 0)
            .min_by_key(|(i, counts)| (counts[0], *i))
        {
            self.work += self.groups[k].len() as u64;
            if let Some(v) = self.groups[k]
                .iter()
                .copied()
                .filter(|&v| self.values[v] == 0)
                .max_by_key(|&v| (self.activity[v], std::cmp::Reverse(v)))
            {
                return Some(v * 2);
            }
        }
        self.work += self.values.len() as u64;
        self.values
            .iter()
            .position(|&v| v == 0)
            .map(|v| v * 2 + self.phase[v])
    }

    pub fn solve(&mut self, node_cap: u64, work_cap: u64) -> Outcome {
        let mut since_restart = 0;
        let mut restart = 100;
        loop {
            if self.nodes >= node_cap || self.work >= work_cap {
                return Outcome::Unknown;
            }
            match self.propagate(work_cap) {
                Err(()) => return Outcome::Unknown,
                Ok(Some(conflict)) => {
                    if self.boundaries.is_empty() {
                        return Outcome::Unsat;
                    }
                    self.nodes += 1;
                    since_restart += 1;
                    let (learned, back) = self.analyze(conflict);
                    self.backtrack(back);
                    let asserting = learned[0];
                    let id = self.clauses.len();
                    if !self.add(learned) || !self.assign(asserting, Reason::Clause(id)) {
                        return Outcome::Unsat;
                    }
                    if since_restart >= restart {
                        self.backtrack(0);
                        since_restart = 0;
                        restart += restart / 2;
                    }
                }
                Ok(None) => {
                    let Some(lit) = self.choose() else {
                        return Outcome::Model(
                            self.values
                                .iter()
                                .enumerate()
                                .filter_map(|(i, &v)| (v > 0).then_some(i))
                                .collect(),
                        );
                    };
                    self.nodes += 1;
                    self.boundaries.push(self.trail.len());
                    self.depth = self.depth.max(self.boundaries.len() as u32);
                    self.assign(lit, Reason::Decision);
                }
            }
        }
    }

    pub fn exclude_model(&mut self, selected: &[usize]) -> bool {
        self.add_at_root(selected.iter().map(|&v| v * 2 + 1).collect())
    }

    pub fn add_at_root(&mut self, mut clause: Vec<Lit>) -> bool {
        self.backtrack(0);
        if clause.iter().any(|&lit| self.value(lit) > 0) {
            return true;
        }
        clause.retain(|&lit| self.value(lit) == 0);
        self.add(clause)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_group_restores_unassigned_members_after_excluding_models() {
        let mut sat = Sat::new(70, vec![(0..70).collect()]);
        sat.prefer_edges(1);
        assert!(sat.initialize());
        for v in 1..69 {
            assert!(sat.add(vec![v * 2 + 1]));
        }
        let mut models = Vec::new();
        while let Outcome::Model(model) = sat.solve(1000, u64::MAX) {
            models.push(model.clone());
            if !sat.exclude_model(&model) {
                break;
            }
        }
        models.sort();
        assert_eq!(models, vec![vec![0], vec![69]]);
    }

    #[test]
    fn cached_connectivity_follows_the_remaining_members_after_backtrack() {
        let mut sat = Sat::new(3, Vec::new());
        sat.cardinalities(vec![Cardinality {
            vars: vec![0, 1, 2],
            root: 0,
            min: 1,
            max: 3,
            links: vec![2, 5, 2],
        }]);
        assert!(sat.add(vec![0]));
        assert!(matches!(sat.propagate(u64::MAX), Ok(None)));
        sat.boundaries.push(sat.trail.len());
        assert!(sat.assign(3, Reason::Decision));
        assert!(matches!(sat.propagate(u64::MAX), Ok(None)));
        assert_eq!(sat.values[2], -1);
        sat.backtrack(0);
        assert_eq!(sat.values, vec![1, 0, 0]);
        sat.boundaries.push(sat.trail.len());
        assert!(sat.assign(2, Reason::Decision));
        assert!(sat.assign(4, Reason::Decision));
        assert!(matches!(sat.propagate(u64::MAX), Ok(None)));
        assert_eq!(sat.values, vec![1, 1, 1]);
    }
}
