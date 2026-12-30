use crate::Puzzle;

// DFS low links identify passages that are the sole connection across a cut.
struct Walk<'a, F, G> {
    p: &'a Puzzle,
    allowed: F,
    weight: G,
    seen: Vec<usize>,
    clock: usize,
    bridges: Vec<(usize, i32)>,
}
impl<F: Fn(usize, usize, usize) -> bool, G: Fn(usize) -> i32> Walk<'_, F, G> {
    fn visit(&mut self, i: usize, parent: Option<usize>) -> (usize, i32) {
        self.clock += 1;
        let entered = self.clock;
        self.seen[i] = entered;
        let mut low = entered;
        let mut weight = (self.weight)(i);
        for &(j, e) in &self.p.adjacent[i] {
            if Some(e) == parent || !(self.allowed)(i, j, e) {
                continue;
            }
            if self.seen[j] == 0 {
                let (child, total) = self.visit(j, Some(e));
                if child > entered {
                    self.bridges.push((e, total))
                }
                low = low.min(child);
                weight += total;
            } else {
                low = low.min(self.seen[j])
            }
        }
        (low, weight)
    }
}

pub(super) fn cuts(
    p: &Puzzle,
    start: usize,
    allowed: impl Fn(usize, usize, usize) -> bool,
    weight: impl Fn(usize) -> i32,
) -> (i32, Vec<(usize, i32)>, Vec<usize>) {
    let mut walk = Walk {
        p,
        allowed,
        weight,
        seen: vec![0; p.len()],
        clock: 0,
        bridges: Vec::new(),
    };
    let (_, total) = walk.visit(start, None);
    let cells = walk
        .seen
        .iter()
        .enumerate()
        .filter_map(|(i, &s)| (s > 0).then_some(i))
        .collect();
    (total, walk.bridges, cells)
}
