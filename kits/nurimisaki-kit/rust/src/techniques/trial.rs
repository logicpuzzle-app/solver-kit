//! Deterministic two-colour lookahead with incremental local propagation.
use super::{
    read::{branch_read, explanation, Conflict, Forced, Reader},
    white_cut::cuts,
    *,
};
use crate::{solver::Step, End};

pub(crate) struct Budget {
    pub used: u64,
    pub limit: u64,
}

impl Budget {
    pub(super) fn charge(&mut self, amount: u64) -> bool {
        if amount > self.limit - self.used {
            self.used = self.limit;
            return false;
        }
        self.used += amount;
        true
    }
}

/// Conditional deductions for the current board, plus a persistent ordering
/// heuristic based on the footprints of earlier unsuccessful probes.
pub(crate) struct Hints {
    pub light_only: bool,
    scores: Vec<usize>,
    reverse: Vec<Vec<Mark>>,
    shallow: Vec<Vec<Mark>>,
    deep: Vec<Vec<Mark>>,
    deep_reverse: Vec<Vec<Mark>>,
    // The cells touched by a failed shallow probe and its board revision.
    misses: [Vec<(usize, Vec<usize>)>; 3],
    base: Vec<u8>,
    revision: usize,
    changed: Vec<usize>,
}

impl Hints {
    pub fn new(n: usize) -> Self {
        Self {
            light_only: false,
            scores: vec![0; n],
            reverse: vec![Vec::new(); 2 * n],
            shallow: vec![Vec::new(); 2 * n],
            deep: vec![Vec::new(); 2 * n],
            deep_reverse: vec![Vec::new(); 2 * n],
            misses: std::array::from_fn(|_| Vec::new()),
            base: Vec::new(),
            revision: 0,
            changed: Vec::new(),
        }
    }

    fn reset(&mut self, g: &Geometry<'_>, cells: &[u8]) {
        if self.base.is_empty() {
            self.base.resize(cells.len(), OPEN);
            self.changed.resize(cells.len(), 0);
            for misses in &mut self.misses {
                misses.resize_with(cells.len(), || (0, Vec::new()));
            }
        }
        self.revision += 1;
        for (i, &color) in cells.iter().enumerate() {
            if self.base[i] != color {
                self.base[i] = color;
                // Include the full neighbourhood of every affected local rule.
                // Connectivity can change remotely; a stale miss is only a
                // sorting hint, never a reason to omit a candidate.
                for &rule in &g.read_rules[i] {
                    use super::read::Rule;
                    match rule {
                        Rule::DeadEnd(j) => {
                            self.changed[j] = self.revision;
                            for k in g.neighbours[j].into_iter().flatten() {
                                self.changed[k] = self.revision;
                            }
                        }
                        Rule::Square(j) => {
                            for k in g.squares[j] {
                                self.changed[k] = self.revision;
                            }
                        }
                        Rule::ThreeSquare(j) => {
                            for &(k, _) in g.three_squares[j].sides.iter().flatten() {
                                self.changed[k] = self.revision;
                            }
                        }
                        Rule::Sight(j) => {
                            for &(k, _) in g.rays[j].iter().flatten() {
                                self.changed[k] = self.revision;
                            }
                        }
                    }
                }
                self.changed[i] = self.revision;
            }
        }
        self.scores.fill(0);
        for marks in self
            .shallow
            .iter_mut()
            .chain(&mut self.reverse)
            .chain(&mut self.deep)
            .chain(&mut self.deep_reverse)
        {
            marks.clear();
        }
    }

    fn stale_miss(&self, i: usize, depth: u8) -> bool {
        let (revision, footprint) = &self.misses[usize::from(depth - 1)][i];
        *revision != 0 && footprint.iter().all(|&j| self.changed[j] <= *revision)
    }

    fn record_miss(&mut self, i: usize, depth: u8, a: &Branch, b: &Branch) {
        let (revision, footprint) = &mut self.misses[usize::from(depth - 1)][i];
        *revision = self.revision;
        footprint.clear();
        footprint.push(i);
        footprint.extend(a.history.iter().chain(&b.history).map(|f| f.mark.0));
    }

    fn record(&mut self, assumed: Mark, branch: &Branch) {
        let k = 2 * assumed.0 + usize::from(assumed.1 == WHITE);
        let marks: Vec<_> = branch.history.iter().map(|f| f.mark).collect();
        self.scores[assumed.0] = self.scores[assumed.0].max(marks.len());
        let reverse = if branch.depth == 1 {
            self.shallow[k] = marks;
            &mut self.reverse
        } else {
            self.deep[k] = marks;
            &mut self.deep_reverse
        };
        for f in &branch.history {
            // If A forces B, a branch containing not-B must contain not-A.
            let (i, color) = f.mark;
            reverse[2 * i + usize::from(color == BLACK)].push((assumed.0, 3 - assumed.1));
        }
    }

    fn consequences(&self, mark: Mark, depth: u8) -> &[Mark] {
        let k = 2 * mark.0 + usize::from(mark.1 == WHITE);
        if depth == 2 {
            &self.reverse[k]
        } else {
            &self.deep_reverse[k]
        }
    }
}

enum Failure {
    Known(Conflict),
    Nested(Vec<usize>),
}

struct Branch {
    waves: usize,
    cells: Vec<u8>,
    conflict: Option<Failure>,
    history: Vec<Forced>,
    global: bool,
    global_dirty: bool,
    depth: u8,
}

impl Branch {
    fn assign(&mut self, g: &Geometry<'_>, forced: Forced, changed: &mut Vec<Mark>) {
        let (i, color) = forced.mark;
        if self.cells[i] == OPEN {
            self.global_dirty |= affects_connectivity(g, &self.cells, forced.mark);
            self.cells[i] = color;
            changed.push(forced.mark);
            self.history.push(forced);
        }
    }

    fn global_conflict(&mut self, end: End, place: Vec<usize>) {
        self.global = true;
        self.conflict = Some(Failure::Known(Conflict {
            end,
            reasons: Vec::new(),
            place,
        }));
    }
}

// Adding an adjacent white cannot change the reachable component or its
// mandatory cuts. Removing an interior cell surrounded by an unbroken ring
// of eight nonblack cells also preserves these properties: its neighbours
// remain connected around the ring even when any one other vertex is removed.
fn affects_connectivity(g: &Geometry<'_>, cells: &[u8], (i, color): Mark) -> bool {
    let clues = g.p.clues();
    if color == WHITE {
        return !g.neighbours[i]
            .iter()
            .flatten()
            .any(|&j| cells[j] == WHITE && clues[j] == Clue::None);
    }
    let w = g.p.w();
    let x = i % w;
    let y = i / w;
    if x == 0 || x + 1 == w || y == 0 || y + 1 == g.p.h() {
        return true;
    }
    [
        i - w - 1,
        i - w,
        i - w + 1,
        i - 1,
        i + 1,
        i + w - 1,
        i + w,
        i + w + 1,
    ]
    .into_iter()
    .any(|j| cells[j] == BLACK || clues[j] != Clue::None)
}

fn distances(g: &Geometry<'_>, history: &[Forced], pivot: usize, radius: usize) -> Vec<usize> {
    let mut distance = vec![usize::MAX; g.p.len()];
    let mut queue = std::collections::VecDeque::new();
    let mut visited_rays = vec![false; g.circles.len()];
    for i in std::iter::once(pivot).chain(history.iter().map(|f| f.mark.0)) {
        distance[i] = 0;
        queue.push_back(i);
    }
    while let Some(i) = queue.pop_front() {
        if distance[i] >= radius {
            continue;
        }
        let next = distance[i] + 1;
        for j in g.neighbours[i].into_iter().flatten() {
            if distance[j] == usize::MAX {
                distance[j] = next;
                queue.push_back(j);
            }
        }
        for &a in &g.rays_at[i] {
            if visited_rays[a] {
                continue;
            }
            visited_rays[a] = true;
            for j in std::iter::once(g.circles[a]).chain(g.rays[a].iter().flatten().map(|m| m.0)) {
                if distance[j] == usize::MAX {
                    distance[j] = next;
                    queue.push_back(j);
                }
            }
        }
    }
    distance
}

#[derive(Clone, Copy)]
struct Mode {
    depth: u8,
    cap: u64,
}

fn branch(
    g: &Geometry<'_>,
    reader: &Reader<'_, '_>,
    cells: &[u8],
    assumed: Mark,
    budget: &mut Budget,
    mode: (Mode, Option<&Hints>),
    mut at: Option<&mut [usize]>,
) -> Branch {
    let (mode, hints) = mode;
    let depth = mode.depth;
    let mut branch = Branch {
        waves: 0,
        cells: cells.to_vec(),
        conflict: None,
        history: Vec::new(),
        global: false,
        global_dirty: affects_connectivity(g, cells, assumed),
        depth: 1,
    };
    if !budget.charge((cells.len() as u64).div_ceil(8)) {
        return branch;
    }
    branch.cells[assumed.0] = assumed.1;
    let mut changed = vec![assumed];
    let mut pending = Vec::new();
    let mut consumed = 0;
    let mut settled = false;
    if let Some(hints) = hints.filter(|_| depth > 1) {
        let k = 2 * assumed.0 + usize::from(assumed.1 == WHITE);
        let known_deep = depth > 2 && !hints.deep[k].is_empty();
        let marks = if known_deep {
            &hints.deep[k]
        } else {
            &hints.shallow[k]
        };
        if !budget.charge(1 + marks.len() as u64) {
            return branch;
        }
        for &mark in marks {
            branch.assign(
                g,
                Forced {
                    mark,
                    reasons: Vec::new(),
                },
                &mut changed,
            );
        }
        if known_deep {
            branch.depth = 2;
        } else {
            changed.clear();
            settled = true;
            branch.global_dirty = false;
        }
    }
    loop {
        while !changed.is_empty() {
            if let Some(times) = at.as_deref_mut() {
                for &(i, _) in &changed {
                    times[i] = branch.waves;
                }
                branch.waves += 1;
            }
            let dirty = reader.dirty(&changed);
            if !budget.charge(dirty.len() as u64) {
                return branch;
            }
            changed.clear();
            if let Err(conflict) = reader.scan(&branch.cells, &dirty, &mut pending, true) {
                branch.conflict = Some(Failure::Known(conflict));
                return branch;
            }
            pending.sort_by_key(|f| f.mark.0);
            for forced in pending.drain(..) {
                branch.assign(g, forced, &mut changed);
            }
        }
        if !settled {
            if branch.global_dirty {
                if !budget.charge(g.p.len() as u64) {
                    return branch;
                }
                branch.global_dirty = false;
                // One traversal finds both unreachable cells and required white cuts.
                match cuts(g, &branch.cells) {
                    Err(place) => {
                        branch.global_conflict(End::Split, place.to_vec());
                        return branch;
                    }
                    Ok(Some(cuts)) => {
                        for i in 0..branch.cells.len() {
                            let color = if cuts.reached[i] == 0 {
                                BLACK
                            } else if cuts.required[i] {
                                WHITE
                            } else {
                                continue;
                            };
                            if branch.cells[i] == OPEN {
                                branch.global = true;
                                branch.assign(
                                    g,
                                    Forced {
                                        mark: (i, color),
                                        reasons: Vec::new(),
                                    },
                                    &mut changed,
                                );
                            }
                        }
                    }
                    Ok(None) => {}
                }
            }
            if !branch.cells.contains(&BLACK) {
                let mut open = branch.cells.iter().enumerate().filter(|&(_, &c)| c == OPEN);
                match (open.next(), open.next()) {
                    (None, _) => {
                        branch.global_conflict(End::NoBlack, Vec::new());
                        return branch;
                    }
                    (Some((i, _)), None) => {
                        branch.global = true;
                        branch.assign(
                            g,
                            Forced {
                                mark: (i, BLACK),
                                reasons: Vec::new(),
                            },
                            &mut changed,
                        );
                    }
                    _ => {}
                }
            }
            if !changed.is_empty() {
                continue;
            }
            if !branch.cells.contains(&OPEN) {
                let black: Vec<_> = branch.cells.iter().map(|&c| c == BLACK).collect();
                if let Err(error) = crate::check_solution(g.p, &black) {
                    use crate::RuleError;
                    let (end, place) = match error {
                        RuleError::NoBlack => (End::NoBlack, Vec::new()),
                        RuleError::Square(i) => (
                            if black[i] {
                                End::BlackSquare
                            } else {
                                End::WhiteSquare
                            },
                            vec![i, i + 1, i + g.p.w(), i + g.p.w() + 1],
                        ),
                        RuleError::Disconnected => (End::Split, Vec::new()),
                        RuleError::Cape(i) if g.p.clues()[i] == Clue::None => (
                            End::DeadEnd,
                            std::iter::once(i)
                                .chain(g.neighbours[i].into_iter().flatten())
                                .collect(),
                        ),
                        RuleError::BlackCircle(i) | RuleError::Cape(i) | RuleError::Sight(i) => (
                            End::Cape,
                            std::iter::once(i)
                                .chain(g.neighbours[i].into_iter().flatten())
                                .collect(),
                        ),
                        RuleError::Length => unreachable!(),
                    };
                    branch.global_conflict(end, place);
                }
                return branch;
            }
        }
        settled = false;
        if (depth == 1 && hints.is_none()) || budget.used == budget.limit {
            return branch;
        }
        if let Some(hints) = hints {
            // Replay implications from the preceding shallow pass in reverse.
            // Each is a nested failed-literal deduction under the outer colour.
            while consumed <= branch.history.len() {
                let mark = if consumed == 0 {
                    assumed
                } else {
                    branch.history[consumed - 1].mark
                };
                consumed += 1;
                for level in 2..=if depth == 1 { 2 } else { depth } {
                    let k = 2 * mark.0 + usize::from(mark.1 == WHITE);
                    let forward = if level == 2 {
                        &hints.shallow[k]
                    } else {
                        &hints.deep[k]
                    };
                    for &conclusion in forward {
                        match branch.cells[conclusion.0] {
                            OPEN => {
                                branch.depth = branch.depth.max(level - 1);
                                branch.assign(
                                    g,
                                    Forced {
                                        mark: conclusion,
                                        reasons: Vec::new(),
                                    },
                                    &mut changed,
                                );
                            }
                            color if color != conclusion.1 => {
                                branch.depth = branch.depth.max(level);
                                branch.conflict = Some(Failure::Nested(vec![conclusion.0]));
                                return branch;
                            }
                            _ => {}
                        }
                    }
                    if !budget.charge(forward.len() as u64) {
                        return branch;
                    }
                    let consequences = hints.consequences(mark, level);
                    if !budget.charge(1 + consequences.len() as u64) {
                        return branch;
                    }
                    for &mark in consequences {
                        match branch.cells[mark.0] {
                            OPEN => {
                                branch.depth = branch.depth.max(level);
                                branch.assign(
                                    g,
                                    Forced {
                                        mark,
                                        reasons: Vec::new(),
                                    },
                                    &mut changed,
                                );
                            }
                            color if color != mark.1 => {
                                branch.depth = branch.depth.max(level);
                                branch.conflict = Some(Failure::Nested(vec![mark.0]));
                                return branch;
                            }
                            _ => {}
                        }
                    }
                }
            }
            if !changed.is_empty() {
                continue;
            }
        }
        if depth == 1 {
            return branch;
        }
        if !budget.charge(g.p.len() as u64) {
            return branch;
        }
        let allowed = distances(g, &branch.history, assumed.0, 4)
            .into_iter()
            .map(|d| d <= 4)
            .collect();
        let (marks, work) = branch_read(g, &branch.cells, budget.limit - budget.used, allowed);
        if !budget.charge(work) {
            return branch;
        }
        if !marks.is_empty() {
            branch.depth = branch.depth.max(2);
            for mark in marks {
                branch.assign(
                    g,
                    Forced {
                        mark,
                        reasons: Vec::new(),
                    },
                    &mut changed,
                );
            }
            continue;
        }
        let region = Some((branch.history.as_slice(), assumed.0));
        let mut inner_hints = (depth > 2).then(|| Hints::new(branch.cells.len()));
        let deduction = scan_cells(
            g,
            &branch.cells,
            budget,
            Mode { depth: 1, cap: 0 },
            region,
            inner_hints.as_mut(),
        );
        let deduction = if depth > 2 && matches!(deduction, Ok(None)) && budget.used < budget.limit
        {
            scan_cells(
                g,
                &branch.cells,
                budget,
                Mode {
                    depth: depth - 1,
                    cap: 0,
                },
                region,
                inner_hints.as_mut(),
            )
        } else {
            deduction
        };
        match deduction {
            Ok(Some(step)) => {
                branch.depth = branch.depth.max(step.depth.unwrap() as u8 + 1);
                for (marks, color) in [(step.black, BLACK), (step.white, WHITE)] {
                    for i in marks {
                        branch.assign(
                            g,
                            Forced {
                                mark: (i, color),
                                reasons: Vec::new(),
                            },
                            &mut changed,
                        );
                    }
                }
            }
            Err(()) => {
                branch.depth = depth;
                branch.conflict = Some(Failure::Nested(vec![assumed.0]));
                return branch;
            }
            Ok(None) => return branch,
        }
    }
}

pub(crate) fn try_cells(
    g: &Geometry<'_>,
    cells: &[u8],
    budget: &mut Budget,
    depth: u8,
    hints: &mut Hints,
) -> Result<Option<Step>, ()> {
    if depth == 1 {
        hints.reset(g, cells);
    }
    let cap = if depth == 2 {
        let remaining = budget.limit - budget.used;
        let open = cells.iter().filter(|&&c| c == OPEN).count() as u64;
        ((remaining - remaining / 4) / (2 * open.max(1)))
            .max(g.p.len() as u64 * 10)
            .min(g.p.len() as u64 * 240)
    } else {
        0
    };
    scan_cells(g, cells, budget, Mode { depth, cap }, None, Some(hints))
}

fn scan_cells(
    g: &Geometry<'_>,
    cells: &[u8],
    budget: &mut Budget,
    mode: Mode,
    focus: Option<(&[Forced], usize)>,
    mut hints: Option<&mut Hints>,
) -> Result<Option<Step>, ()> {
    let depth = mode.depth;
    if !budget.charge(g.p.len() as u64) {
        return Ok(None);
    }
    let reader = if focus.is_some() || depth > 1 {
        Reader::new(g, cells).without_history()
    } else {
        Reader::new(g, cells)
    };
    let distance = focus.map_or_else(
        || vec![0; cells.len()],
        |(history, pivot)| distances(g, history, pivot, 6),
    );
    let mut targets: Vec<_> = (0..cells.len())
        .filter(|&i| cells[i] == OPEN && distance[i] <= 6)
        .collect();
    targets.sort_by_cached_key(|&i| {
        let fixed = g.neighbours[i]
            .iter()
            .flatten()
            .filter(|&&j| cells[j] != OPEN)
            .count();
        let circles = g.neighbours[i]
            .iter()
            .flatten()
            .filter(|&&j| g.p.clues()[j] != Clue::None)
            .count();
        (
            focus.is_none() && hints.as_deref().is_some_and(|h| h.stale_miss(i, depth)),
            std::cmp::Reverse(hints.as_deref().map_or(0, |h| h.scores[i])),
            std::cmp::Reverse(if focus.is_some() {
                reader.activity(i)
            } else {
                0
            }),
            distance[i],
            std::cmp::Reverse(circles),
            std::cmp::Reverse(fixed),
            i,
        )
    });
    // Only track the first conclusion while a diagonal crossing is on hold.
    let light = depth == 1 && focus.is_none() && hints.as_deref().is_some_and(|h| h.light_only);
    let mut black_at = light.then(|| vec![0; cells.len()]);
    let mut white_at = light.then(|| vec![0; cells.len()]);
    for i in targets {
        if budget.used >= budget.limit {
            break;
        }
        let mut run = |color| {
            let cap = if depth == 1 {
                u64::MAX
            } else if mode.cap > 0 {
                mode.cap
            } else {
                g.p.len() as u64 * if depth == 2 { 240 } else { 1000 }
            };
            let mut local = Budget {
                used: 0,
                limit: cap.min(budget.limit - budget.used),
            };
            let b = branch(
                g,
                &reader,
                cells,
                (i, color),
                &mut local,
                (mode, if depth > 1 { hints.as_deref() } else { None }),
                if color == BLACK {
                    black_at.as_deref_mut()
                } else {
                    white_at.as_deref_mut()
                },
            );
            budget.used += local.used;
            b
        };
        let a = run(BLACK);
        let b = run(WHITE);
        if a.conflict.is_some() && b.conflict.is_some() {
            return Err(());
        }
        if let Some(hints) = hints.as_deref_mut().filter(|_| depth <= 2) {
            if !budget.charge((a.history.len() + b.history.len()) as u64) {
                return Ok(None);
            }
            if a.conflict.is_none() && b.conflict.is_none() {
                if depth == 1 || a.depth > 1 {
                    hints.record((i, BLACK), &a);
                }
                if depth == 1 || b.depth > 1 {
                    hints.record((i, WHITE), &b);
                }
            }
        }
        if focus.is_none() && a.conflict.is_none() && b.conflict.is_none() {
            if let Some(hints) = hints.as_deref_mut() {
                hints.record_miss(i, depth, &a, &b);
            }
        }
        let (marks, assumed, failed, actual_depth) = if a.conflict.is_some() {
            (vec![(i, WHITE)], BLACK, Some(a), 0)
        } else if b.conflict.is_some() {
            (vec![(i, BLACK)], WHITE, Some(b), 0)
        } else {
            (
                (0..cells.len())
                    .filter(|&j| cells[j] == OPEN && a.cells[j] != OPEN && a.cells[j] == b.cells[j])
                    .map(|j| (j, a.cells[j]))
                    .collect(),
                BLACK,
                None,
                a.depth.max(b.depth),
            )
        };
        if marks.is_empty() {
            continue;
        }
        if let (Some(black), Some(white)) = (&black_at, &white_at) {
            let rounds = match &failed {
                Some(b) => b.waves.saturating_sub(1),
                None => marks
                    .iter()
                    .map(|&(j, _)| black[j].max(white[j]))
                    .min()
                    .unwrap(),
            };
            if rounds > 8 {
                continue;
            }
        }
        let mut end = None;
        let mut chain = Vec::new();
        let mut witnesses = vec![i];
        let mut actual_depth = actual_depth;
        if let Some(failed) = failed {
            actual_depth = failed.depth;
            match failed.conflict.unwrap() {
                Failure::Known(conflict) => {
                    end = Some(conflict.end);
                    if actual_depth == 1 && focus.is_none() {
                        if failed.global {
                            chain = failed
                                .history
                                .into_iter()
                                .map(|f| (f.mark.0, f.mark.1 == BLACK))
                                .collect();
                            witnesses.extend(conflict.place);
                            witnesses.extend(chain.iter().map(|m| m.0));
                        } else {
                            (witnesses, chain) = explanation(
                                &[(i, assumed)],
                                None,
                                conflict,
                                failed.history,
                                cells.len(),
                            );
                        }
                    } else {
                        witnesses.extend(conflict.place);
                    }
                }
                Failure::Nested(place) => witnesses.extend(place),
            }
        }
        witnesses.sort_unstable();
        witnesses.dedup();
        return Ok(Some(Step {
            technique: if actual_depth == 1 {
                "trial"
            } else {
                "nested_trial"
            },
            tier: if actual_depth == 1 { 6 } else { 7 },
            black: marks
                .iter()
                .filter_map(|&(j, c)| (c == BLACK).then_some(j))
                .collect(),
            white: marks
                .iter()
                .filter_map(|&(j, c)| (c == WHITE).then_some(j))
                .collect(),
            focus: witnesses,
            assumed: vec![(i, assumed == BLACK)],
            end,
            pivot: None,
            rounds: None,
            depth: Some(u32::from(actual_depth)),
            cases: None,
            chain,
            work: 0,
        }));
    }
    Ok(None)
}

// A case proof is accepted only after every pending branch has failed.
// A complete valid colouring merely rules out a contradiction proof for
// this assumption; it never supplies a colour to the main board.
enum CaseResult {
    Refuted {
        leaves: u32,
        depth: u32,
        focus: Vec<usize>,
    },
    Survives,
    Limited,
}

fn case_branch(
    g: &Geometry<'_>,
    reader: &Reader<'_, '_>,
    cells: &[u8],
    mark: Mark,
    budget: &mut Budget,
    hints: Option<&Hints>,
) -> Branch {
    branch(
        g,
        reader,
        cells,
        mark,
        budget,
        (Mode { depth: 1, cap: 0 }, hints),
        None,
    )
}

fn case_targets(
    g: &Geometry<'_>,
    cells: &[u8],
    reader: &Reader<'_, '_>,
    hints: Option<&Hints>,
    region: Option<(&[Forced], usize)>,
) -> Vec<usize> {
    let mut targets: Vec<_> = (0..cells.len()).filter(|&i| cells[i] == OPEN).collect();
    let distance = region.map(|(history, pivot)| distances(g, history, pivot, 4));
    targets.sort_by_cached_key(|&i| {
        let fixed = g.neighbours[i]
            .iter()
            .flatten()
            .filter(|&&j| cells[j] != OPEN)
            .count();
        std::cmp::Reverse((
            if region.is_none() {
                hints.map_or(0, |h| h.scores[i])
            } else {
                reader.activity(i)
            },
            std::cmp::Reverse(distance.as_ref().map_or(0, |d| d[i])),
            if region.is_none() {
                reader.activity(i)
            } else {
                hints.map_or(0, |h| h.scores[i])
            },
            fixed,
            std::cmp::Reverse(i),
        ))
    });
    targets
}

struct CaseTree {
    stack: Vec<(Branch, u32, usize)>,
    nodes: u64,
    leaves: u32,
    depth: u32,
    focus: Vec<(u32, usize)>,
}

impl CaseTree {
    fn new(
        g: &Geometry<'_>,
        reader: &Reader<'_, '_>,
        cells: &[u8],
        assumed: Mark,
        budget: &mut Budget,
        hints: Option<&Hints>,
    ) -> Self {
        let root = case_branch(g, reader, cells, assumed, budget, hints);
        Self {
            stack: vec![(root, 1, assumed.0)],
            nodes: 0,
            leaves: 0,
            depth: 1,
            focus: vec![(1, assumed.0)],
        }
    }

    fn refute(
        &mut self,
        g: &Geometry<'_>,
        budget: &mut Budget,
        hints: Option<&Hints>,
        node_limit: u64,
    ) -> CaseResult {
        while self.nodes < node_limit && budget.used < budget.limit {
            let Some((b, level, pivot)) = self.stack.pop() else {
                break;
            };
            self.nodes += 1;
            self.depth = self.depth.max(level);
            if b.conflict.is_some() {
                self.leaves = self.leaves.saturating_add(1);
                continue;
            }
            if !b.cells.contains(&OPEN) {
                return CaseResult::Survives;
            }
            if !budget.charge(g.p.len() as u64) {
                return CaseResult::Limited;
            }
            let reader = Reader::new(g, &b.cells).without_history();
            let targets = case_targets(g, &b.cells, &reader, hints, Some((&b.history, pivot)));
            let mut best = None;
            let mut common = None;
            for i in targets.into_iter().take(12) {
                let black = case_branch(g, &reader, &b.cells, (i, BLACK), budget, hints);
                let white = case_branch(g, &reader, &b.cells, (i, WHITE), budget, hints);
                if budget.used == budget.limit {
                    return CaseResult::Limited;
                }
                let score = (
                    usize::from(black.conflict.is_some()) + usize::from(white.conflict.is_some()),
                    black.history.len().min(white.history.len()),
                    black.history.len() + white.history.len(),
                );
                if score.0 == 0 {
                    // A shallow trial inside this node may determine a cell
                    // in both colours. Apply that deduction without adding
                    // an explicit split to the contradiction tree.
                    if !budget.charge(black.history.len() as u64) {
                        return CaseResult::Limited;
                    }
                    common = black.history.iter().find_map(|f| {
                        let (j, color) = f.mark;
                        (white.cells[j] == color).then_some(f.mark)
                    });
                    if common.is_some() {
                        break;
                    }
                }
                if best.as_ref().is_none_or(|(old, _, _, _)| score > *old) {
                    best = Some((score, i, black, white));
                }
                if score.0 > 0 {
                    break;
                }
            }
            if let Some(mark) = common {
                let next = case_branch(g, &reader, &b.cells, mark, budget, hints);
                self.stack.push((next, level, mark.0));
                continue;
            }
            let (_, i, black, white) = best.unwrap();
            if let Some((old_level, _)) = self.focus.iter_mut().find(|(_, j)| *j == i) {
                *old_level = (*old_level).min(level + 1);
            } else if self.focus.len() < 12 || level + 1 < self.focus.last().unwrap().0 {
                self.focus.push((level + 1, i));
            }
            self.focus.sort_by_key(|&(level, _)| level);
            self.focus.truncate(12);
            // Visit the more constrained side first.
            if black.history.len() >= white.history.len() {
                self.stack.push((white, level + 1, i));
                self.stack.push((black, level + 1, i));
            } else {
                self.stack.push((black, level + 1, i));
                self.stack.push((white, level + 1, i));
            }
        }
        if !self.stack.is_empty() || budget.used == budget.limit {
            return CaseResult::Limited;
        }
        CaseResult::Refuted {
            leaves: self.leaves,
            depth: self.depth,
            focus: self.focus.iter().map(|&(_, i)| i).collect(),
        }
    }
}

pub(crate) fn case_split(
    g: &Geometry<'_>,
    cells: &[u8],
    budget: &mut Budget,
    hints: Option<&Hints>,
) -> Option<Step> {
    if !budget.charge(cells.len() as u64) {
        return None;
    }
    let reader = Reader::new(g, cells).without_history();
    let targets = case_targets(g, cells, &reader, hints, None);
    let mut candidates: Vec<_> = targets
        .into_iter()
        .flat_map(|i| [((i, BLACK), None), ((i, WHITE), None)])
        .collect();
    let mut limit = 15u64;
    let mut width = 8usize;
    while !candidates.is_empty() && budget.used < budget.limit {
        let mut remaining = Vec::new();
        for (k, (assumed, tree)) in candidates.into_iter().enumerate() {
            if k >= width {
                remaining.push((assumed, tree));
                continue;
            }
            let mut tree =
                tree.unwrap_or_else(|| CaseTree::new(g, &reader, cells, assumed, budget, hints));
            match tree.refute(g, budget, hints, limit) {
                CaseResult::Refuted {
                    leaves,
                    depth,
                    focus,
                } => {
                    return Some(Step {
                        technique: "case_split",
                        tier: 8,
                        black: if assumed.1 == WHITE {
                            vec![assumed.0]
                        } else {
                            Vec::new()
                        },
                        white: if assumed.1 == BLACK {
                            vec![assumed.0]
                        } else {
                            Vec::new()
                        },
                        focus,
                        assumed: vec![(assumed.0, assumed.1 == BLACK)],
                        end: None,
                        pivot: None,
                        rounds: None,
                        depth: Some(depth),
                        cases: Some(leaves),
                        chain: Vec::new(),
                        work: 0,
                    });
                }
                CaseResult::Survives => {}
                CaseResult::Limited => remaining.push((assumed, Some(tree))),
            }
            if budget.used == budget.limit {
                return None;
            }
        }
        candidates = remaining;
        limit = limit.saturating_mul(4);
        width = width.saturating_mul(2);
    }
    None
}

#[test]
fn two_colour_trials() {
    let p = crate::puzzlink::parse("nurimisaki/2/2/22").unwrap();
    let g = Geometry::new(&p);
    let cells = [WHITE, WHITE, OPEN, OPEN];
    let mut budget = Budget {
        used: 0,
        limit: 1000,
    };
    let step = try_cells(&g, &cells, &mut budget, 1, &mut Hints::new(cells.len()))
        .unwrap()
        .unwrap();
    assert_eq!(step.black, vec![2]);
    assert_eq!(step.assumed, vec![(2, false)]);
    assert_eq!(step.depth, Some(1));
}

#[test]
fn case_proof_on_own_puzzle() {
    use crate::{count_solutions, solve, Limits, State};

    for line in include_str!("../../../testdata/own-hard.tsv").lines() {
        let p = crate::puzzlink::parse(line.split('\t').nth(1).unwrap()).unwrap();
        let partial = solve(
            &p,
            &Limits {
                max_tier: 5,
                ..Limits::default()
            },
        );
        if partial.state != State::Stuck {
            continue;
        }
        let cells: Vec<_> = partial
            .black
            .iter()
            .map(|c| match c {
                Some(true) => BLACK,
                Some(false) => WHITE,
                None => OPEN,
            })
            .collect();
        let g = Geometry::new(&p);
        let mut budget = Budget {
            used: 0,
            limit: 4_000_000,
        };
        let Some(step) = case_split(&g, &cells, &mut budget, None) else {
            continue;
        };
        if step.cases.unwrap() < 2 {
            continue;
        }
        let (i, color) = step.assumed[0];
        let count = count_solutions(&p, 2, 5_000_000);
        // The complete independent enumeration establishes that adding the
        // assumed colour to this partial board leaves no solution.
        assert!(!count.exhausted);
        assert_eq!(count.solutions, 1);
        let answer = count.first.unwrap();
        assert_ne!(answer[i], color);
        assert!(partial
            .black
            .iter()
            .zip(&answer)
            .all(|(c, &a)| c.is_none_or(|c| c == a)));
        assert_eq!(cells[i], OPEN);
        assert!(step.depth.unwrap() >= 2);
        assert!(budget.used <= budget.limit);

        // Force the general solver to use case analysis as its fallback.
        let limits = Limits {
            trial_work: 1,
            case_work: 4_000_000,
            total_work: 4_000_000,
            ..Limits::default()
        };
        let solved = solve(&p, &limits);
        assert!(solved.steps.iter().any(|s| s.technique == "case_split"));
        assert_eq!(solved, solve(&p, &limits));
        assert!(solved.work <= limits.total_work);
        assert!(solved
            .steps
            .iter()
            .all(|s| s.work <= limits.trial_work + limits.case_work));
        let summary = crate::summary(&p, &solved);
        assert_eq!(summary.case_splits, summary.tier_counts[7]);
        assert_eq!(
            summary.max_cases,
            solved.steps.iter().filter_map(|s| s.cases).max().unwrap()
        );
        for step in solved.steps.iter().filter(|s| s.technique == "case_split") {
            let (i, color) = step.assumed[0];
            assert_ne!(answer[i], color);
            assert_eq!(step.black.len() + step.white.len(), 1);
            assert!(step.cases.unwrap() > 0);
        }
        return;
    }
    panic!("no case tree on the original puzzles");
}

#[test]
fn satisfiable_cases_do_not_force_a_colour() {
    let p = crate::puzzlink::parse("nurimisaki/2/1/").unwrap();
    let g = Geometry::new(&p);
    let mut budget = Budget {
        used: 0,
        limit: 100_000,
    };
    assert!(case_split(&g, &[OPEN, OPEN], &mut budget, None).is_none());
}

#[test]
fn ring_preserves_white_connectivity_and_cuts() {
    let p = crate::Puzzle::new(5, 5, vec![Clue::None; 25]).unwrap();
    let g = Geometry::new(&p);
    let center = 12;
    let ring = [6, 7, 8, 11, 13, 16, 17, 18];
    let mut seed = 1u64;
    for _ in 0..1000 {
        let mut cells = vec![OPEN; 25];
        for c in &mut cells {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            *c = ((seed >> 32) % 3) as u8;
        }
        cells[center] = OPEN;
        for i in ring {
            if cells[i] == BLACK {
                cells[i] = OPEN;
            }
        }
        assert!(!affects_connectivity(&g, &cells, (center, BLACK)));
        let before = cuts(&g, &cells);
        cells[center] = BLACK;
        let after = cuts(&g, &cells);
        match (before, after) {
            (Ok(Some(a)), Ok(Some(b))) => {
                for i in 0..25 {
                    if i != center {
                        assert_eq!(a.required[i], b.required[i]);
                        assert_eq!(a.reached[i] != 0, b.reached[i] != 0);
                    }
                }
            }
            (Ok(None), Ok(None)) | (Err(_), Err(_)) => {}
            _ => panic!("ring changed white connectivity"),
        }
    }
}

// The extra passes count the preparation of each reader, like scan_cells.
#[test]
fn gate_readers_are_charged_before_they_are_built() {
    let p = crate::Puzzle::new(5, 5, vec![Clue::None; 25]).unwrap();
    let g = Geometry::new(&p);
    let cells = vec![OPEN; 25];
    let budget = |limit| Budget { used: 0, limit };
    // One cell short: nothing is read, and the budget reports a cutoff.
    let mut short = budget(24);
    assert_eq!(
        gate_probe(&g, &cells, &[(12, BLACK)], &mut short),
        Some(cells.clone())
    );
    assert_eq!(short.used, short.limit);
    let mut short = budget(24);
    assert!(gate_singles(&g, cells.clone(), &mut short).is_none());
    assert_eq!(short.used, short.limit);
    // A seed that already holds needs no reader.
    let mut free = budget(24);
    let mut marked = cells.clone();
    marked[12] = BLACK;
    assert_eq!(
        gate_probe(&g, &marked, &[(12, BLACK)], &mut free),
        Some(marked)
    );
    assert_eq!(free.used, 0);
    // With room, one reader per seed is counted on top of the branch.
    let mut wide = budget(100_000);
    let one = gate_probe(&g, &cells, &[(12, BLACK)], &mut wide).unwrap();
    assert_eq!(one[12], BLACK);
    let first = wide.used;
    assert!(first >= 25);
    let two = gate_probe(&g, &cells, &[(12, BLACK), (0, WHITE)], &mut wide).unwrap();
    assert_eq!((two[12], two[0]), (BLACK, WHITE));
    assert!(wide.used - first >= first + 25);
    // gate_singles shares one reader between the two colours of a cell.
    let mut clues = vec![Clue::None; 9];
    for i in [0, 2, 6, 8] {
        clues[i] = Clue::Unknown;
    }
    let p = crate::Puzzle::new(3, 3, clues).unwrap();
    let g = Geometry::new(&p);
    let mut cells = vec![WHITE; 9];
    (cells[1], cells[7], cells[4]) = (BLACK, BLACK, OPEN);
    let mut direct = budget(100_000);
    let reader = Reader::new(&g, &cells).without_history();
    for c in [WHITE, BLACK] {
        let mode = (Mode { depth: 1, cap: 0 }, None);
        branch(&g, &reader, &cells, (4, c), &mut direct, mode, None);
    }
    let mut shared = budget(100_000);
    let done = gate_singles(&g, cells.clone(), &mut shared).unwrap();
    assert_eq!(done[4], WHITE);
    assert_eq!(shared.used, direct.used + 9);
}

// The caller discards the entire pending deduction when the budget runs out.
pub(super) fn gate_probe(
    g: &Geometry<'_>,
    cells: &[u8],
    seeds: &[Mark],
    budget: &mut Budget,
) -> Option<Vec<u8>> {
    let mut out = cells.to_vec();
    for &(i, c) in seeds {
        if out[i] == c {
            continue;
        }
        if out[i] != OPEN {
            return None;
        }
        // Preparing a reader costs one pass over the board, as in scan_cells.
        if !budget.charge(out.len() as u64) {
            break;
        }
        let b = branch(
            g,
            &Reader::new(g, &out).without_history(),
            &out,
            (i, c),
            budget,
            (Mode { depth: 1, cap: 0 }, None),
            None,
        );
        if b.conflict.is_some() {
            return None;
        }
        out = b.cells;
    }
    Some(out)
}

// Test both colours against the same base. Rebuild the reader after progress.
pub(super) fn gate_singles(
    g: &Geometry<'_>,
    mut cells: Vec<u8>,
    budget: &mut Budget,
) -> Option<Vec<u8>> {
    loop {
        let mut progress = false;
        let mut base = Vec::new();
        let mut reader = None;
        for i in 0..cells.len() {
            if cells[i] != OPEN {
                continue;
            }
            if reader.is_none() {
                if !budget.charge(cells.len() as u64) {
                    return None;
                }
                base.clone_from(&cells);
                reader = Some(Reader::new(g, &base).without_history());
            }
            let [a, b] = [WHITE, BLACK].map(|c| {
                let r = branch(
                    g,
                    reader.as_ref().unwrap(),
                    &cells,
                    (i, c),
                    budget,
                    (Mode { depth: 1, cap: 0 }, None),
                    None,
                );
                r.conflict.is_none().then_some(r.cells)
            });
            if budget.used == budget.limit {
                return None;
            }
            match (a, b) {
                (None, None) => return None,
                (Some(x), None) | (None, Some(x)) => cells = x,
                (Some(x), Some(y)) => {
                    for j in 0..cells.len() {
                        if x[j] == y[j] {
                            cells[j] = x[j];
                        }
                    }
                }
            }
            if cells != base {
                progress = true;
                reader = None;
            }
        }
        if !progress {
            return Some(cells);
        }
    }
}
