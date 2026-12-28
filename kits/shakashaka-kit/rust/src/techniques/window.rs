use super::*;
use std::collections::BTreeSet;

pub(super) type Offset = (i32, i32);
pub(super) const CARDINAL: &[Offset] = &[(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Ready {
    Always,
    Sandwich(usize, usize),
    Gap(usize, usize, u8),
}
fn decided(m: u8) -> bool {
    m == 1 || m & 1 == 0
}
impl Ready {
    fn applies(&self, a: &[u8]) -> bool {
        match self {
            Self::Always => true,
            Self::Sandwich(i, j) => decided(a[*i]) != decided(a[*j]),
            Self::Gap(i, j, mask) => {
                a[*i].count_ones() == 1 && a[*i] & mask != 0 && a[*j].count_ones() > 1
            }
        }
    }
}

pub(super) struct Shape<'a> {
    pub p: &'a Puzzle,
    pub i: usize,
    pub rotation: usize,
}
impl Shape<'_> {
    fn transform(&self, (mut x, mut y): Offset) -> Offset {
        if self.rotation >= 4 {
            x = -x;
        }
        for _ in 0..self.rotation % 4 {
            (x, y) = (-y, x);
        }
        (x, y)
    }
    pub fn index(&self, offset: Offset) -> Option<usize> {
        let (x, y) = self.transform(offset);
        let x = (self.i % self.p.w()) as i32 + x;
        let y = (self.i / self.p.w()) as i32 + y;
        (x >= 0 && y >= 0 && x < self.p.w() as i32 && y < self.p.h() as i32)
            .then(|| y as usize * self.p.w() + x as usize)
    }
    pub fn empty(&self, offset: Offset) -> bool {
        self.index(offset)
            .is_some_and(|i| self.p.clues()[i] == Clue::None)
    }
    pub fn wall(&self, offset: Offset) -> bool {
        !self.empty(offset)
    }
    pub fn black(&self, offset: Offset) -> bool {
        self.index(offset)
            .is_some_and(|i| self.p.clues()[i] != Clue::None)
    }
    pub fn clue(&self) -> Clue {
        self.p.clues()[self.i]
    }
    pub fn ids(&self, offsets: &[Offset]) -> Vec<usize> {
        let mut ids: Vec<_> = offsets
            .iter()
            .filter_map(|&o| self.index(o))
            .filter(|&i| self.p.clues()[i] == Clue::None)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
    pub fn full(&self) -> bool {
        matches!(self.clue(),Clue::Number(n) if n>=2 && n as usize==self.ids(CARDINAL).len())
    }
    pub fn triangle(&self, corner: Offset) -> u8 {
        1 << match self.transform(corner) {
            (-1, -1) => 1,
            (1, -1) => 2,
            (1, 1) => 3,
            (-1, 1) => 4,
            _ => unreachable!(),
        }
    }
    pub fn instance(
        &self,
        info: TechniqueInfo,
        bounds: (i32, i32, i32, i32),
        targets: &[Offset],
        focus: &[Offset],
        ready: Ready,
    ) -> Option<Instance> {
        let (x0, x1, y0, y1) = bounds;
        let offsets: Vec<_> = (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .collect();
        let window = self.ids(&offsets);
        let targets = self.ids(targets);
        if targets.is_empty() {
            return None;
        }
        let mut focus: Vec<_> = focus.iter().filter_map(|&o| self.index(o)).collect();
        focus.sort_unstable();
        focus.dedup();
        Some(Instance {
            info,
            window,
            targets,
            focus,
            ready,
            rules: None,
            previous: vec![],
        })
    }
}

pub(in crate::solver) struct Instance {
    pub info: TechniqueInfo,
    pub window: Vec<usize>,
    pub targets: Vec<usize>,
    pub focus: Vec<usize>,
    ready: Ready,
    rules: Option<Vec<Rule>>,
    previous: Vec<u8>,
}
pub(in crate::solver) enum Outcome {
    Unchanged,
    Changed(Vec<u8>),
    Broken,
    Limit,
}

pub(in crate::solver) fn instances(p: &Puzzle) -> Vec<Instance> {
    let mut result = vec![];
    for make in super::SHAPES {
        let mut seen = BTreeSet::new();
        for i in 0..p.len() {
            for rotation in 0..8 {
                let shape = Shape { p, i, rotation };
                if let Some(instance) = make(&shape) {
                    if !seen.insert((
                        instance.window.clone(),
                        instance.targets.clone(),
                        instance.ready.clone(),
                    )) {
                        continue;
                    }
                    result.push(instance);
                }
            }
        }
    }
    result
}

struct Search<'a> {
    rules: &'a [Rule],
    targets: &'a [usize],
    support: Vec<u8>,
    work: &'a mut u64,
    limit: u64,
    found: bool,
}
impl Search<'_> {
    fn visit(&mut self, mut a: Vec<u8>) -> Result<(), ()> {
        if self.found && self.targets.iter().all(|&i| a[i] & !self.support[i] == 0) {
            return Ok(());
        }
        loop {
            let mut changed = false;
            for r in self.rules {
                if *self.work >= self.limit {
                    return Err(());
                }
                *self.work += 1;
                let Some(support) = r.table.support(&r.cells, &a) else {
                    return Ok(());
                };
                for (&i, &m) in r.cells.iter().zip(&support) {
                    changed |= a[i] != m;
                    a[i] = m;
                }
            }
            if !changed {
                break;
            }
        }
        if self.found && self.targets.iter().all(|&i| a[i] & !self.support[i] == 0) {
            return Ok(());
        }
        let branch = self
            .rules
            .iter()
            .flat_map(|r| r.cells.iter().copied())
            .filter(|&i| a[i].count_ones() > 1)
            .min_by_key(|&i| a[i].count_ones());
        if let Some(i) = branch {
            for v in 0..5 {
                if a[i] & (1 << v) == 0 {
                    continue;
                }
                let mut b = a.clone();
                b[i] = 1 << v;
                self.visit(b)?;
                if self.found && self.targets.iter().all(|&j| a[j] & !self.support[j] == 0) {
                    break;
                }
            }
        } else {
            self.found = true;
            for &i in self.targets {
                self.support[i] |= a[i];
            }
        }
        Ok(())
    }
}
fn local_rules(window: &[usize], rs: &[Rule], at: &[Vec<usize>]) -> Vec<Rule> {
    let mut indices: Vec<_> = window.iter().flat_map(|&j| at[j].iter().copied()).collect();
    indices.sort_unstable();
    indices.dedup();
    indices
        .into_iter()
        .filter_map(|k| {
            let r = &rs[k];
            let cells: Option<Vec<_>> = r
                .cells
                .iter()
                .map(|j| window.binary_search(j).ok())
                .collect();
            cells.map(|cells| Rule {
                cells,
                table: r.table.clone(),
                kind: r.kind,
                focus: vec![],
            })
        })
        .collect()
}

impl Instance {
    pub fn apply(
        &mut self,
        a: &[u8],
        rs: &[Rule],
        at: &[Vec<usize>],
        work: &mut u64,
        limit: u64,
    ) -> Outcome {
        if !self.ready.applies(a) {
            return Outcome::Unchanged;
        }
        if self.previous.len() == self.window.len()
            && self
                .window
                .iter()
                .zip(&self.previous)
                .all(|(&i, &m)| a[i] == m)
        {
            return Outcome::Unchanged;
        }
        let masks: Vec<_> = self.window.iter().map(|&i| a[i]).collect();
        let targets: Vec<_> = self
            .targets
            .iter()
            .map(|i| self.window.binary_search(i).unwrap())
            .collect();
        let rules = self
            .rules
            .get_or_insert_with(|| local_rules(&self.window, rs, at));
        let mut search = Search {
            rules,
            targets: &targets,
            support: vec![0; masks.len()],
            work,
            limit,
            found: false,
        };
        if search.visit(masks.clone()).is_err() {
            return Outcome::Limit;
        }
        if !search.found {
            return Outcome::Broken;
        }
        if self
            .targets
            .iter()
            .zip(&targets)
            .all(|(&i, &j)| a[i] == search.support[j])
        {
            self.previous = masks;
            Outcome::Unchanged
        } else {
            let mut b = a.to_vec();
            for (&i, &j) in self.targets.iter().zip(&targets) {
                b[i] = search.support[j];
            }
            Outcome::Changed(b)
        }
    }
}

#[cfg(test)]
pub(super) fn verify(
    make: super::ShapeMaker,
    origin: (usize, usize),
    rotation: usize,
    clues: &[(Offset, Clue)],
    masks: &[(Offset, u8)],
    expected: &[(Offset, u8)],
    forbidden: &[(Offset, u8)],
) -> Vec<u8> {
    let empty = Puzzle::new(9, 9, vec![Clue::None; 81]).unwrap();
    let i = origin.1 * 9 + origin.0;
    let shape = Shape {
        p: &empty,
        i,
        rotation,
    };
    let mut board = empty.clues().to_vec();
    for &(offset, clue) in clues {
        board[shape.index(offset).unwrap()] = clue;
    }
    let p = Puzzle::new(9, 9, board).unwrap();
    let shape = Shape { p: &p, i, rotation };
    let mut a = initial(&p);
    for &(offset, mask) in masks {
        a[shape.index(offset).unwrap()] = mask;
    }
    let wanted = make(&shape).unwrap();
    let rs = rules(&p);
    let at = incident_rules(&rs, p.len());
    let mut instance = instances(&p)
        .into_iter()
        .find(|s| {
            s.info.id == wanted.info.id
                && s.window == wanted.window
                && s.targets == wanted.targets
                && s.ready == wanted.ready
        })
        .unwrap();
    let mut work = 0;
    let b = match instance.apply(&a, &rs, &at, &mut work, 10_000_000) {
        Outcome::Changed(b) => b,
        Outcome::Unchanged => a.clone(),
        _ => panic!("unexpected search result"),
    };
    for &(offset, mask) in expected {
        assert_eq!(b[shape.index(offset).unwrap()], mask, "{offset:?}");
    }
    for &(offset, mask) in forbidden {
        assert_eq!(b[shape.index(offset).unwrap()] & mask, 0, "{offset:?}");
    }
    for (i, (&x, &y)) in a.iter().zip(&b).enumerate() {
        if !instance.targets.contains(&i) {
            assert_eq!(x, y);
        }
    }
    b
}

#[test]
fn limit_contradiction_and_cache() {
    let mut clues = vec![Clue::None; 81];
    clues[40] = Clue::Number(1);
    clues[23] = Clue::Unknown;
    let p = Puzzle::new(9, 9, clues).unwrap();
    let rs = rules(&p);
    let at = incident_rules(&rs, p.len());
    let mut instance = instances(&p)
        .into_iter()
        .find(|s| s.info.id == "one_knight")
        .unwrap();
    let mut a = initial(&p);
    for i in [31, 39, 41, 49] {
        a[i] = 1;
    }
    let mut work = 0;
    assert!(matches!(
        instance.apply(&a, &rs, &at, &mut work, 0),
        Outcome::Limit
    ));
    assert_eq!(work, 0);
    assert!(matches!(
        instance.apply(&a, &rs, &at, &mut work, 1_000_000),
        Outcome::Broken
    ));
    a = initial(&p);
    let Outcome::Changed(b) = instance.apply(&a, &rs, &at, &mut work, 1_000_000) else {
        panic!("expected deduction");
    };
    assert!(matches!(
        instance.apply(&b, &rs, &at, &mut work, 1_000_000),
        Outcome::Unchanged
    ));
    let previous = work;
    assert!(matches!(
        instance.apply(&b, &rs, &at, &mut work, 1_000_000),
        Outcome::Unchanged
    ));
    assert_eq!(previous, work);
}
