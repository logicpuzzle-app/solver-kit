// Independent solution counting (HashiBoard.ts rules)
use crate::{Board, Bridge, NONE};
#[derive(Debug, Clone)]
pub struct Count {
    pub solutions: usize,
    pub exhausted: bool,
    pub first: Option<Vec<Bridge>>,
    pub nodes: u64,
}
#[derive(Clone, Copy)]
struct Edge {
    from: usize,
    to: usize,
}
type Range = [u8; 2];
struct Search<'a> {
    board: &'a Board,
    edges: Vec<Edge>,
    incident: Vec<Vec<usize>>,
    cross: Vec<Vec<usize>>,
    limit: usize,
    budget: u64,
    result: Count,
}
impl Search<'_> {
    fn propagate(&self, values: &mut [Range]) -> bool {
        loop {
            let mut changed = false;
            for n in &self.board.islands {
                let es = &self.incident[n.id];
                let low: i32 = es.iter().map(|&i| values[i][0] as i32).sum();
                let high: i32 = es.iter().map(|&i| values[i][1] as i32).sum();
                let target_min = n.number.map_or(1, i32::from);
                let target_max = n.number.map_or(8, i32::from);
                if high < target_min || low > target_max {
                    return false;
                }
                for &i in es {
                    let [a, b] = values[i];
                    let min = (a as i32).max(target_min - high + b as i32);
                    let max = (b as i32).min(target_max - low + a as i32);
                    if min > max {
                        return false;
                    }
                    let next = [min as u8, max as u8];
                    changed |= next != values[i];
                    values[i] = next;
                }
            }
            for i in 0..values.len() {
                if values[i][0] == 0 {
                    continue;
                }
                for &j in &self.cross[i] {
                    if values[j][0] > 0 {
                        return false;
                    }
                    if values[j][1] > 0 {
                        values[j][1] = 0;
                        changed = true;
                    }
                }
            }
            // If the graph of possible bridges is disconnected, no completion exists.
            if !self.board.islands.is_empty() {
                let mut reached = vec![false; self.board.islands.len()];
                let mut queue = vec![0];
                reached[0] = true;
                let mut i = 0;
                while i < queue.len() {
                    let id = queue[i];
                    i += 1;
                    for &e in &self.incident[id] {
                        if values[e][1] == 0 {
                            continue;
                        }
                        let edge = self.edges[e];
                        let to = if edge.from == id { edge.to } else { edge.from };
                        if !reached[to] {
                            reached[to] = true;
                            queue.push(to);
                        }
                    }
                }
                if queue.len() != reached.len() {
                    return false;
                }
            }
            if !changed {
                return true;
            }
        }
    }
    fn visit(&mut self, mut ranges: Vec<Range>) {
        if self.result.solutions >= self.limit || self.result.exhausted {
            return;
        }
        if self.result.nodes >= self.budget {
            self.result.exhausted = true;
            return;
        }
        self.result.nodes += 1;
        if !self.propagate(&mut ranges) {
            return;
        }
        let choice = ranges
            .iter()
            .enumerate()
            .filter(|(_, r)| r[0] < r[1])
            .min_by_key(|(i, r)| {
                let e = self.edges[*i];
                let degree = self.incident[e.from]
                    .iter()
                    .chain(&self.incident[e.to])
                    .filter(|&&j| ranges[j][0] < ranges[j][1])
                    .count();
                (r[1] - r[0], degree, std::cmp::Reverse(self.cross[*i].len()))
            })
            .map(|(i, r)| (i, *r));
        if let Some((i, [lo, hi])) = choice {
            for count in (lo..=hi).rev() {
                let mut next = ranges.clone();
                next[i] = [count, count];
                self.visit(next);
                if self.result.solutions >= self.limit || self.result.exhausted {
                    break;
                }
            }
        } else {
            self.result.solutions += 1;
            if self.result.first.is_none() {
                self.result.first = Some(
                    self.edges
                        .iter()
                        .zip(ranges)
                        .filter_map(|(e, r)| {
                            (r[0] > 0).then_some(Bridge {
                                from: e.from,
                                to: e.to,
                                count: r[0],
                            })
                        })
                        .collect(),
                );
            }
        }
    }
}
pub fn count_solutions(board: &Board, limit: usize, node_budget: u64) -> Count {
    let mut edges = vec![];
    let mut incident = vec![vec![]; board.islands.len()];
    for n in &board.islands {
        for d in [2, 3] {
            let to = board.neighbors[n.id][d];
            if to == NONE {
                continue;
            }
            incident[n.id].push(edges.len());
            incident[to].push(edges.len());
            edges.push(Edge { from: n.id, to });
        }
    }
    let mut cross = vec![vec![]; edges.len()];
    for (i, e) in edges.iter().enumerate() {
        let a = &board.islands[e.from];
        let b = &board.islands[e.to];
        if a.y != b.y {
            continue;
        }
        for (j, f) in edges.iter().enumerate() {
            let c = &board.islands[f.from];
            let d = &board.islands[f.to];
            if c.x == d.x && a.x < c.x && c.x < b.x && c.y < a.y && a.y < d.y {
                cross[i].push(j);
                cross[j].push(i);
            }
        }
    }
    let mut search = Search {
        board,
        edges,
        incident,
        cross,
        limit,
        budget: node_budget,
        result: Count {
            solutions: 0,
            exhausted: false,
            first: None,
            nodes: 0,
        },
    };
    search.visit(vec![[0, 2]; search.edges.len()]);
    search.result
}
