//! Bounded, simultaneous propagation with a dependency history for each mark.
use super::*;
use crate::End;
use std::{borrow::Cow, cell::Cell};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rule {
    DeadEnd(usize),
    Square(usize),
    Sight(usize),
    ThreeSquare(usize),
}

pub(super) struct Conflict {
    pub(super) end: End,
    pub(super) reasons: Vec<usize>,
    pub(super) place: Vec<usize>,
}

pub(super) struct Forced {
    pub(super) mark: Mark,
    pub(super) reasons: Vec<usize>,
}

struct Proof {
    rounds: u8,
    conflict: Conflict,
    chain: Vec<Forced>,
}

// At the entrance to a read all these rules are already at a fixed point.
// Only rules touching a changed cell can give a new deduction or contradiction.
pub(super) struct Reader<'a, 'p> {
    g: &'a Geometry<'p>,
    base: &'a [u8],
    initial: Vec<[bool; 3]>,
    local_black: Vec<bool>,
    rays: Vec<[Option<&'a Pattern>; 4]>,
    work: Cell<u64>,
    limit: u64,
    track: bool,
    allowed: Option<Vec<bool>>,
}

pub(crate) fn affected_rules(g: &Geometry<'_>) -> Vec<Vec<Rule>> {
    let mut affected = vec![Vec::new(); g.p.len()];
    for i in 0..g.p.len() {
        if g.p.clues()[i] == Clue::None {
            for j in std::iter::once(i).chain(g.neighbours[i].into_iter().flatten()) {
                affected[j].push(Rule::DeadEnd(i));
            }
        }
    }
    for (s, square) in g.squares.iter().enumerate() {
        for (&i, &j) in square.iter().zip(square.iter().rev()) {
            affected[i].push(Rule::Square(s));
            // A newly white diagonal can close both extensions of the opposite cell.
            if !g.extensions.is_empty()
                && g.p.clues()[i] == Clue::None
                && g.p.clues()[j] == Clue::None
            {
                affected[i].push(Rule::DeadEnd(j));
            }
        }
    }
    for (i, rules) in affected.iter_mut().enumerate() {
        if !g.extensions.is_empty() {
            rules.sort_unstable();
        }
        rules.extend(g.rays_at[i].iter().copied().map(Rule::Sight));
    }
    affected
}

impl<'a, 'p> Reader<'a, 'p> {
    pub(super) fn new(g: &'a Geometry<'p>, base: &'a [u8]) -> Self {
        // An assumption that cannot change even one rule in the first
        // round cannot lead to a contradiction in later rounds.
        let mut initial = vec![[false; 3]; g.p.len()];
        if g.circles.is_empty() {
            initial.fill([true; 3]);
        } else {
            for i in 0..g.p.len() {
                if g.p.clues()[i] != Clue::None || base[i] == BLACK {
                    continue;
                }
                let possible = g.neighbours[i]
                    .into_iter()
                    .flatten()
                    .filter(|&j| base[j] != BLACK)
                    .count();
                if let Some(corners) = g.extensions.get(i) {
                    for c in corners {
                        let mut free = c
                            .outside
                            .into_iter()
                            .flatten()
                            .filter(|&k| base[k] != BLACK);
                        match (free.next(), free.next()) {
                            (None, _) if base[i] == OPEN => {
                                initial[c.diagonal][WHITE as usize] = true
                            }
                            (Some(k), None) if base[i] == OPEN && base[c.diagonal] == WHITE => {
                                initial[k][BLACK as usize] = true
                            }
                            _ => {}
                        }
                        if g.p.clues()[c.diagonal] != Clue::None {
                            if base[i] == WHITE {
                                for k in c.outside.into_iter().flatten() {
                                    initial[k][BLACK as usize] = true;
                                }
                            } else if c.outside.iter().any(|k| k.is_none_or(|j| base[j] == BLACK)) {
                                initial[i][WHITE as usize] = true;
                            }
                        }
                    }
                }
                if base[i] == OPEN && possible <= 2 {
                    initial[i][WHITE as usize] = true;
                }
                if possible <= if base[i] == WHITE { 3 } else { 2 } {
                    for j in g.neighbours[i].into_iter().flatten() {
                        initial[j][BLACK as usize] = true;
                    }
                }
            }
            // An open endpoint with three possible exits normally does not
            // react to one black mark. It can still close a width-two pocket.
            for (i, holes) in g.holes.iter().enumerate() {
                if base[i] != OPEN {
                    continue;
                }
                for hole in holes {
                    if i >= hole.other || base[hole.other] != OPEN {
                        continue;
                    }
                    let mut missing = hole.sides().filter(|&k| base[k] != BLACK);
                    if let (Some(k), None) = (missing.next(), missing.next()) {
                        if base[k] == OPEN {
                            initial[k][BLACK as usize] = true;
                        }
                    }
                }
            }
            for square in &g.squares {
                let mut counts = [0; 3];
                for &i in square {
                    counts[base[i] as usize] += 1;
                }
                for &i in square {
                    for color in [WHITE, BLACK] {
                        if counts[color as usize] >= 2 {
                            initial[i][color as usize] = true;
                        }
                    }
                }
            }
        }
        let local_black = initial
            .iter()
            .map(|colors| colors[BLACK as usize])
            .collect();
        let rays: Vec<_> = g
            .rays
            .iter()
            .map(|rays| {
                let mut ways = [None; 4];
                for (slot, ray) in ways
                    .iter_mut()
                    .zip(rays.iter().filter(|ray| compatible(base, ray)))
                {
                    *slot = Some(ray);
                }
                ways
            })
            .collect();
        for &(i, color) in rays.iter().flatten().flatten().flat_map(|ray| ray.iter()) {
            initial[i][(3 - color) as usize] = true;
        }
        Self {
            g,
            base,
            initial,
            local_black,
            rays,
            work: Cell::new(0),
            limit: u64::MAX,
            track: true,
            allowed: None,
        }
    }

    pub(super) fn activity(&self, i: usize) -> usize {
        usize::from(self.initial[i][BLACK as usize]) + usize::from(self.initial[i][WHITE as usize])
    }

    pub(super) fn without_history(mut self) -> Self {
        self.track = false;
        self
    }

    pub(super) fn dirty(&self, marks: &[Mark]) -> Vec<Rule> {
        let mut rules = Vec::new();
        for &(i, color) in marks {
            rules.extend_from_slice(&self.g.read_rules[i]);
            // A second white cell on a circle-free board rules out a
            // singleton white area, even away from the changed cell.
            if self.g.circles.is_empty() && color == WHITE {
                rules.extend((0..self.g.p.len()).map(Rule::DeadEnd));
            }
        }
        rules.sort_unstable();
        rules.dedup();
        rules
    }

    pub(super) fn scan(
        &self,
        cells: &[u8],
        rules: &[Rule],
        pending: &mut Vec<Forced>,
        force: bool,
    ) -> Result<(), Conflict> {
        self.work
            .set(self.work.get().saturating_add(rules.len() as u64));
        let g = self.g;
        let mut white_square = None;
        for &rule in rules {
            match rule {
                Rule::DeadEnd(i) => {
                    if cells[i] == BLACK {
                        continue;
                    }
                    let neighbours = g.neighbours[i];
                    let mut white = 0;
                    let mut possible = 0;
                    for j in neighbours.into_iter().flatten() {
                        white += usize::from(cells[j] == WHITE);
                        possible += usize::from(cells[j] != BLACK);
                    }
                    let witness = if g.circles.is_empty() {
                        cells
                            .iter()
                            .enumerate()
                            .position(|(j, &c)| j != i && c == WHITE)
                    } else {
                        g.circles.first().copied()
                    };
                    let must_connect = witness.is_some();
                    let invalid = must_connect && possible < 2 || white == 1 && possible == 1;
                    let reasons = || {
                        if !self.track {
                            return Vec::new();
                        }
                        let mut reason: Vec<_> = neighbours
                            .into_iter()
                            .flatten()
                            .filter(|&j| cells[j] == BLACK || (!must_connect && cells[j] == WHITE))
                            .collect();
                        if cells[i] == WHITE {
                            reason.push(i);
                        }
                        if let Some(j) = witness {
                            if g.circles.is_empty() {
                                reason.push(j);
                            }
                        }
                        reason
                    };
                    if cells[i] == WHITE && invalid {
                        return Err(Conflict {
                            end: End::DeadEnd,
                            reasons: reasons(),
                            place: std::iter::once(i)
                                .chain(neighbours.into_iter().flatten())
                                .collect(),
                        });
                    }
                    if !force {
                        continue;
                    }
                    if !g.holes.is_empty() && cells[i] == OPEN && must_connect && possible == 2 {
                        for h in &g.holes[i] {
                            if h.closed(cells) {
                                for k in [i, h.other] {
                                    let mut reasons = Vec::new();
                                    if self.track {
                                        reasons.extend(h.sides());
                                        if g.circles.is_empty() {
                                            reasons.extend(witness);
                                        }
                                    }
                                    pending.push(Forced {
                                        mark: (k, BLACK),
                                        reasons,
                                    });
                                }
                            }
                        }
                    }
                    if !g.extensions.is_empty()
                        && (possible <= 2 || (cells[i] == WHITE && possible == 3))
                    {
                        for corner in &g.extensions[i] {
                            if let Some((_, marks)) = corner.deduction(cells, i) {
                                for k in marks.into_iter().flatten() {
                                    pending.push(Forced {
                                        mark: (k, BLACK),
                                        reasons: if self.track {
                                            corner.reasons(cells, i)
                                        } else {
                                            vec![]
                                        },
                                    });
                                }
                            }
                        }
                    }
                    if cells[i] == OPEN && invalid {
                        pending.push(Forced {
                            mark: (i, BLACK),
                            reasons: reasons(),
                        });
                    } else if cells[i] == WHITE {
                        let color = if (must_connect || white == 1) && possible == 2 {
                            WHITE
                        } else if !must_connect && white == 0 && possible == 1 {
                            BLACK
                        } else {
                            continue;
                        };
                        for j in neighbours
                            .into_iter()
                            .flatten()
                            .filter(|&j| cells[j] == OPEN)
                        {
                            pending.push(Forced {
                                mark: (j, color),
                                reasons: reasons(),
                            });
                        }
                    }
                }
                Rule::Square(s) => {
                    let square = g.squares[s];
                    let mut counts = [0; 3];
                    for i in square {
                        counts[cells[i] as usize] += 1;
                    }
                    if counts[1] == 4 || counts[2] == 4 {
                        let conflict = Conflict {
                            end: if counts[BLACK as usize] == 4 {
                                End::BlackSquare
                            } else {
                                End::WhiteSquare
                            },
                            reasons: square.to_vec(),
                            place: square.to_vec(),
                        };
                        if conflict.end == End::BlackSquare {
                            return Err(conflict);
                        }
                        // Black squares have priority over white squares anywhere
                        // in the same round, regardless of their positions.
                        white_square.get_or_insert(conflict);
                    }
                    if force && counts[0] == 1 && (counts[1] == 3 || counts[2] == 3) {
                        let i = square.into_iter().find(|&i| cells[i] == OPEN).unwrap();
                        let color = if counts[1] == 3 { BLACK } else { WHITE };
                        pending.push(Forced {
                            mark: (i, color),
                            reasons: if self.track {
                                square.into_iter().filter(|&j| j != i).collect()
                            } else {
                                Vec::new()
                            },
                        });
                    }
                }
                Rule::ThreeSquare(k) => {
                    let shape = &g.three_squares[k];
                    let (side, source) = match shape.excluded(cells) {
                        [None, None] => continue,
                        [Some(i), Some(j)] => {
                            return Err(Conflict {
                                end: End::Cape,
                                reasons: shape.capes.into_iter().chain([i, j]).collect(),
                                place: vec![i, j],
                            })
                        }
                        [Some(i), None] => (1, i),
                        [None, Some(i)] => (0, i),
                    };
                    if force {
                        for &mark in &shape.sides[side] {
                            if cells[mark.0] == OPEN {
                                pending.push(Forced {
                                    mark,
                                    reasons: if self.track {
                                        shape.capes.into_iter().chain([source]).collect()
                                    } else {
                                        Vec::new()
                                    },
                                });
                            }
                        }
                    }
                }
                Rule::Sight(a) => {
                    if let Some(conflict) = white_square {
                        return Err(conflict);
                    }
                    let i = g.circles[a];
                    let rays = &g.rays[a];
                    let mut ways = self.rays[a]
                        .iter()
                        .flatten()
                        .copied()
                        .filter(|p| compatible(cells, p));
                    let first = ways.next();
                    let reasons = |mark: Option<Mark>| {
                        if !self.track {
                            return Vec::new();
                        }
                        // One conflicting fixed colour per discarded direction is
                        // enough. Directions already containing the conclusion
                        // need not be ruled out to justify it.
                        let mut reason = vec![i];
                        for ray in rays {
                            if mark.is_some_and(|m| ray.contains(&m)) {
                                continue;
                            }
                            if let Some(&(j, _)) = ray
                                .iter()
                                .find(|&&(j, c)| self.base[j] != OPEN && self.base[j] != c)
                                .or_else(|| {
                                    ray.iter()
                                        .find(|&&(j, c)| cells[j] != OPEN && cells[j] != c)
                                })
                            {
                                reason.push(j);
                            }
                        }
                        reason
                    };
                    let Some(first) = first else {
                        return Err(Conflict {
                            end: End::Cape,
                            reasons: reasons(None),
                            place: std::iter::once(i)
                                .chain(g.neighbours[i].into_iter().flatten())
                                .collect(),
                        });
                    };
                    if !force {
                        continue;
                    }
                    let mut remaining = [None; 3];
                    for (slot, way) in remaining.iter_mut().zip(ways) {
                        *slot = Some(way);
                    }
                    for &mark in first {
                        if cells[mark.0] == OPEN
                            && remaining.iter().flatten().all(|way| way.contains(&mark))
                        {
                            pending.push(Forced {
                                mark,
                                reasons: reasons(Some(mark)),
                            });
                        }
                    }
                }
            }
        }
        white_square.map_or(Ok(()), Err)
    }

    fn assume(&self, cells: &mut [u8], assumed: &[Mark], limit: u8) -> Option<Proof> {
        for &(i, color) in assumed {
            cells[i] = color;
        }
        let mut dirty = match assumed {
            &[(i, color)] if !self.g.circles.is_empty() || color == BLACK => {
                Cow::Borrowed(self.g.read_rules[i].as_slice())
            }
            _ => Cow::Owned(self.dirty(assumed)),
        };
        let mut chain = Vec::new();
        let mut pending = Vec::new();
        let mut failure = None;
        for round in 0..=limit {
            if let Err(conflict) = self.scan(cells, &dirty, &mut pending, round < limit) {
                failure = Some((round.max(1), conflict));
                break;
            }
            if round == limit || pending.is_empty() {
                break;
            }
            // All deductions used the same pre-round colours. If two rules
            // request opposite colours, choosing the first exposes the other
            // rule's contradiction in the next scan.
            pending.sort_by_key(|f| f.mark.0);
            let mut changed = Vec::new();
            for forced in pending.drain(..) {
                let (i, color) = forced.mark;
                if cells[i] == OPEN {
                    cells[i] = color;
                    changed.push(forced.mark);
                    chain.push(forced);
                }
            }
            dirty = Cow::Owned(self.dirty(&changed));
        }
        for &(i, _) in assumed {
            cells[i] = OPEN;
        }
        for forced in &chain {
            cells[forced.mark.0] = OPEN;
        }
        failure.map(|(rounds, conflict)| Proof {
            rounds,
            conflict,
            chain,
        })
    }
}

struct Deduction {
    assumed: Vec<Mark>,
    marks: Vec<Mark>,
    pivot: Option<usize>,
    proof: Proof,
}

impl Reader<'_, '_> {
    fn single(&self, cells: &mut [u8], min: u8, limit: u8) -> Option<Deduction> {
        // Remember the first longer proof while looking for a shorter one.
        let mut best = None;
        let mut limit = limit;
        for i in 0..cells.len() {
            if self.work.get() >= self.limit {
                break;
            }
            if cells[i] != OPEN || self.allowed.as_ref().is_some_and(|allowed| !allowed[i]) {
                continue;
            }
            for color in [BLACK, WHITE] {
                if !self.initial[i][color as usize] {
                    continue;
                }
                let assumed = [(i, color)];
                if let Some(proof) = self.assume(cells, &assumed, limit) {
                    let rounds = proof.rounds;
                    best = Some(Deduction {
                        assumed: assumed.to_vec(),
                        marks: vec![(i, 3 - color)],
                        pivot: None,
                        proof,
                    });
                    if rounds <= min {
                        return best;
                    }
                    limit = rounds - 1;
                }
            }
        }
        best
    }

    // With four compatible directions, eliminating two at the pivot
    // contributes no new common marks. Only try the pair if another
    // constraint can react in the first round.
    fn pair_can_change_rule(&self, circle: usize, i: usize, j: usize, b: usize) -> bool {
        if self.rays[circle].iter().flatten().count() < 4
            || [i, j]
                .into_iter()
                .any(|k| self.local_black[k] || self.g.rays_at[k].iter().any(|&a| a != circle))
        {
            return true;
        }
        // Adjacent directions also share the diagonal cell. Two black
        // assumptions may together restrict its exits even when neither
        // makes a deduction on its own. Their shared square contains the
        // white pivot, so it cannot gain a black-square deduction.
        if let Some(k) = self.g.neighbours[i][b] {
            if k != self.g.circles[circle] && self.g.neighbours[j].contains(&Some(k)) {
                return self.base[k] == WHITE
                    || self.base[k] == OPEN
                        && self.g.neighbours[k]
                            .into_iter()
                            .any(|n| n.is_none_or(|n| self.base[n] == BLACK));
            }
        }
        false
    }

    fn pair(&self, cells: &mut [u8], min: u8, limit: u8) -> Option<Deduction> {
        let mut best = None;
        let mut limit = limit;
        for (circle, &pivot) in self.g.circles.iter().enumerate() {
            if self.work.get() >= self.limit {
                break;
            }
            let neighbours = self.g.neighbours[pivot];
            if self.allowed.as_ref().is_some_and(|allowed| {
                !allowed[pivot] && !neighbours.iter().flatten().any(|&i| allowed[i])
            }) {
                continue;
            }
            if neighbours.iter().flatten().any(|&i| cells[i] == WHITE) {
                continue;
            }
            // Direction indices are north, east, south, west.
            for a in 0..4 {
                for b in a + 1..4 {
                    let (Some(i), Some(j)) = (neighbours[a], neighbours[b]) else {
                        continue;
                    };
                    if cells[i] != OPEN || cells[j] != OPEN {
                        continue;
                    }
                    let complement = || {
                        neighbours.iter().enumerate().filter_map(|(d, &k)| {
                            k.filter(|&k| d != a && d != b && self.base[k] == OPEN)
                                .map(|k| (k, BLACK))
                        })
                    };
                    if complement().next().is_none() || !self.pair_can_change_rule(circle, i, j, b)
                    {
                        continue;
                    }
                    let assumed = [(i, BLACK), (j, BLACK)];
                    if self.work.get() >= self.limit {
                        return best;
                    }
                    if let Some(proof) = self.assume(cells, &assumed, limit) {
                        let rounds = proof.rounds;
                        best = Some(Deduction {
                            assumed: assumed.to_vec(),
                            marks: complement().collect(),
                            pivot: Some(pivot),
                            proof,
                        });
                        if rounds <= min {
                            return best;
                        }
                        limit = rounds - 1;
                    }
                }
            }
        }
        best
    }
}

fn apply(g: &Geometry<'_>, ctx: &mut Context<'_>, min: u8, limit: u8) -> Scan {
    let reader = Reader::new(g, ctx.cells);
    let mut cells = ctx.cells.to_vec();
    let single = reader.single(&mut cells, min, limit);
    let pair_limit = single.as_ref().map_or(limit, |d| d.proof.rounds - 1);
    let deduction = if pair_limit >= min {
        reader.pair(&mut cells, min, pair_limit).or(single)
    } else {
        single
    };
    if let Some(deduction) = deduction {
        deduction.emit(ctx)?;
    }
    Ok(())
}

impl Deduction {
    fn emit(self, ctx: &mut Context<'_>) -> Scan {
        let end = self.proof.conflict.end;
        ctx.index = if self.proof.rounds > 1 {
            15
        } else if self.pivot.is_some() {
            14
        } else {
            match end {
                End::DeadEnd => 10,
                End::BlackSquare => 11,
                End::WhiteSquare => 12,
                End::Cape => 13,
                End::Split | End::NoBlack => unreachable!(),
            }
        };
        let (focus, chain) = explanation(
            &self.assumed,
            self.pivot,
            self.proof.conflict,
            self.proof.chain,
            ctx.cells.len(),
        );
        ctx.emit(&self.marks, &focus)?;
        if let Some(step) = &mut ctx.step {
            step.assumed = self.assumed.iter().map(|&(i, c)| (i, c == BLACK)).collect();
            step.rounds = Some(self.proof.rounds);
            step.end = Some(end);
            step.pivot = self.pivot;
            step.chain = chain;
        }
        Ok(())
    }
}

pub(super) fn explanation(
    assumed: &[Mark],
    pivot: Option<usize>,
    conflict: Conflict,
    history: Vec<Forced>,
    len: usize,
) -> (Vec<usize>, Vec<(usize, bool)>) {
    let mut needed = vec![false; len];
    for i in conflict.reasons {
        needed[i] = true;
    }
    for &(i, _) in assumed {
        needed[i] = true;
    }
    if let Some(i) = pivot {
        needed[i] = true;
    }
    let mut chain = Vec::new();
    for forced in history.into_iter().rev() {
        if needed[forced.mark.0] {
            chain.push((forced.mark.0, forced.mark.1 == BLACK));
            for i in forced.reasons {
                needed[i] = true;
            }
        }
    }
    chain.reverse();
    for i in conflict.place {
        needed[i] = true;
    }
    let focus = needed
        .iter()
        .enumerate()
        .filter_map(|(i, &yes)| yes.then_some(i))
        .collect();
    (focus, chain)
}

pub(super) fn ahead(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    apply(g, ctx, 1, 1)
}

pub(super) fn short(g: &Geometry<'_>, ctx: &mut Context<'_>) -> Scan {
    apply(g, ctx, 2, 3)
}

/// Find a bounded single-cell or cape-pair deduction inside a branch.
pub(super) fn branch_read(
    g: &Geometry<'_>,
    cells: &[u8],
    limit: u64,
    allowed: Vec<bool>,
) -> (Vec<Mark>, u64) {
    let mut reader = Reader::new(g, cells).without_history();
    reader.limit = limit;
    reader.allowed = Some(allowed);
    let mut scratch = cells.to_vec();
    let single = reader.single(&mut scratch, 1, 3);
    let pair_limit = single.as_ref().map_or(3, |d| d.proof.rounds - 1);
    let result = if pair_limit > 0 {
        reader.pair(&mut scratch, 1, pair_limit).or(single)
    } else {
        single
    };
    (result.map_or_else(Vec::new, |d| d.marks), reader.work.get())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Puzzle;

    // The fixtures show the partial board immediately before a read.
    // '#' is black, '.' is white, 'o' is a circle and '?' is open.
    fn fixture(rows: &[&str]) -> (Puzzle, Vec<u8>) {
        let mut clues = Vec::new();
        let mut cells = Vec::new();
        for row in rows {
            assert_eq!(row.len(), rows[0].len());
            for cell in row.bytes() {
                clues.push(match cell {
                    b'o' => Clue::Unknown,
                    b'2'..=b'9' => Clue::Number(u16::from(cell - b'0')),
                    _ => Clue::None,
                });
                cells.push(match cell {
                    b'#' => BLACK,
                    b'?' => OPEN,
                    _ => WHITE,
                });
            }
        }
        (
            Puzzle::new(rows[0].len(), rows.len(), clues).unwrap(),
            cells,
        )
    }

    fn first_read(rows: &[&str]) -> Option<Step> {
        let (p, mut cells) = fixture(rows);
        let g = Geometry::new(&p);
        let mut ctx = Context::new(&mut cells, 10);
        ahead(&g, &mut ctx).unwrap();
        ctx.step
    }

    fn assert_cup(step: Step, target: usize, filled: &[usize]) {
        assert_eq!(step.technique, "cup");
        assert_eq!(step.assumed, vec![(target, true)]);
        assert_eq!(step.white, vec![target]);
        assert!(step.black.is_empty());
        assert_eq!(step.end, Some(End::BlackSquare));
        assert_eq!(step.rounds, Some(1));
        assert!(filled.iter().all(|&i| step.chain.contains(&(i, true))));
    }

    #[test]
    fn cup_shape() {
        // Joining the two arms closes a cup and fills the space between them.
        let rows = [
            "????????", "????????", "??#?#???", "??#?#???", "????????", "???????o",
        ];
        assert_cup(first_read(&rows).unwrap(), 19, &[27]);
    }

    #[test]
    fn n_shape() {
        // The two staggered bars form an N against the top wall.
        let rows = [
            "???#????", "????##??", "????????", "????????", "????????", "???????o",
        ];
        assert_cup(first_read(&rows).unwrap(), 4, &[5]);
    }

    #[test]
    fn t_shape() {
        // The stem of the T would fill either side against the top wall.
        let rows = [
            "????????", "???###??", "????????", "????????", "????????", "???????o",
        ];
        let (p, mut cells) = fixture(&rows);
        let g = Geometry::new(&p);
        let reader = Reader::new(&g, &cells);
        let mut scratch = cells.clone();
        // The normal cell-order scan also finds a deduction at the left
        // end of the bar. Here test the assumption forming the T itself.
        let assumed = vec![(4, BLACK)];
        let proof = reader.assume(&mut scratch, &assumed, 1).unwrap();
        assert_eq!(scratch, cells);
        let mut ctx = Context::new(&mut cells, 10);
        Deduction {
            assumed,
            marks: vec![(4, WHITE)],
            pivot: None,
            proof,
        }
        .emit(&mut ctx)
        .unwrap();
        assert_cup(ctx.step.unwrap(), 4, &[3]);
        assert_cup(first_read(&rows).unwrap(), 3, &[4]);
    }

    #[test]
    fn pair_filter_keeps_joint_exit_deductions() {
        let (p, cells) = fixture(&["?????", "?????", "??o??", "?????", "?????"]);
        let g = Geometry::new(&p);
        let reader = Reader::new(&g, &cells);
        // Nothing reacts to the north/east pair on an empty interior,
        // or to the north/south pair.
        for (j, b) in [(13, 1), (17, 2)] {
            assert!(!reader.pair_can_change_rule(0, 7, j, b));
            assert!(reader
                .assume(&mut cells.clone(), &[(7, BLACK), (j, BLACK)], 3)
                .is_none());
        }
        // The white diagonal has four possible exits. Either assumption
        // alone leaves three, while both together force its two remaining exits.
        let (p, cells) = fixture(&["?????", "???.?", "??o??", "?????", "?????"]);
        let g = Geometry::new(&p);
        let reader = Reader::new(&g, &cells);
        assert!(!reader.local_black[7] && !reader.local_black[13]);
        assert!(reader.pair_can_change_rule(0, 7, 13, 1));
    }

    #[test]
    fn black_square_has_priority_over_white_square() {
        let (p, cells) = fixture(&["..##", "..##"]);
        let g = Geometry::new(&p);
        let reader = Reader::new(&g, &cells);
        let conflict = reader
            .scan(
                &cells,
                &[Rule::Square(0), Rule::Square(2)],
                &mut Vec::new(),
                false,
            )
            .err()
            .unwrap();
        assert_eq!(conflict.end, End::BlackSquare);
    }
}
