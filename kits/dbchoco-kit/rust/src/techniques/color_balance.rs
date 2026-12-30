//! Each white tile supplies as many cells as its size; each gray tile
//! requires its size in partners. The adjacency graph relaxes shape.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Arc {
    to: usize,
    rev: usize,
    capacity: usize,
}
struct Graph {
    arcs: Vec<Vec<Arc>>,
}
impl Graph {
    fn new(n: usize) -> Self {
        Self {
            arcs: vec![Vec::new(); n],
        }
    }
    fn add(&mut self, a: usize, b: usize, capacity: usize) -> usize {
        let i = self.arcs[a].len();
        let j = self.arcs[b].len();
        self.arcs[a].push(Arc {
            to: b,
            rev: j,
            capacity,
        });
        self.arcs[b].push(Arc {
            to: a,
            rev: i,
            capacity: 0,
        });
        i
    }
    fn paths(
        &self,
        start: usize,
        goal: usize,
        ceiling: usize,
        skip: Option<(usize, usize)>,
        budget: &mut Budget,
    ) -> Option<Vec<Option<(usize, usize)>>> {
        let mut parent = vec![None; self.arcs.len()];
        parent[start] = Some((start, 0));
        let mut q = vec![start];
        let mut head = 0;
        while head < q.len() {
            let a = q[head];
            head += 1;
            if !budget.spend(self.arcs[a].len()) {
                return None;
            }
            for (e, arc) in self.arcs[a].iter().enumerate() {
                if arc.capacity == 0
                    || arc.to >= ceiling
                    || parent[arc.to].is_some()
                    || skip == Some((a, e))
                {
                    continue;
                }
                parent[arc.to] = Some((a, e));
                if arc.to == goal {
                    return Some(parent);
                }
                q.push(arc.to)
            }
        }
        Some(parent)
    }
    fn augment(&mut self, source: usize, sink: usize, path: &[Option<(usize, usize)>]) -> usize {
        let mut size = usize::MAX;
        let mut b = sink;
        while b != source {
            let (a, e) = path[b].unwrap();
            size = size.min(self.arcs[a][e].capacity);
            b = a;
        }
        b = sink;
        while b != source {
            let (a, e) = path[b].unwrap();
            let rev = self.arcs[a][e].rev;
            self.arcs[a][e].capacity -= size;
            self.arcs[b][rev].capacity += size;
            b = a;
        }
        size
    }
}
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    if !budget.spend(b.p.edge_count()) {
        return Ok(None);
    }
    let (ids, tiles) =
        b.p.groups(|a, c, e| b.p.gray()[a] == b.p.gray()[c] && b.walls[e] != Some(true));
    let n = tiles.len();
    let mut contacts: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (e, &(a, c)) in b.p.edges().iter().enumerate() {
        if b.p.gray()[a] == b.p.gray()[c] || b.walls[e] == Some(true) {
            continue;
        }
        let pair = if b.p.gray()[a] {
            (ids[c], ids[a])
        } else {
            (ids[a], ids[c])
        };
        contacts.entry(pair).or_default().push(e);
    }
    let mut graph = Graph::new(n + 2);
    let source = n;
    let sink = n + 1;
    let mut need = 0;
    for (i, tile) in tiles.iter().enumerate() {
        if b.p.gray()[tile[0]] {
            graph.add(i, sink, tile.len());
        } else {
            graph.add(source, i, tile.len());
            need += tile.len();
        }
    }
    let links: Vec<_> = contacts
        .into_iter()
        .map(|((a, c), edges)| {
            let index = graph.add(a, c, tiles[a].len().min(tiles[c].len()));
            (a, c, index, edges)
        })
        .collect();
    let mut flow = 0;
    while flow < need {
        let Some(path) = graph.paths(source, sink, n + 2, None, budget) else {
            return Ok(None);
        };
        if path[sink].is_none() {
            return Err(Conflict::Size);
        }
        flow += graph.augment(source, sink, &path);
    }
    for (a, c, e, edges) in links {
        let arc = &graph.arcs[a][e];
        let used = graph.arcs[c][arc.rev].capacity;
        let (start, goal, skip, value) = if used == 0 {
            (c, a, None, true)
        } else if edges.len() == 1 && b.walls[edges[0]].is_none() {
            (a, c, Some((a, e)), false)
        } else {
            continue;
        };
        let Some(path) = graph.paths(start, goal, n, skip, budget) else {
            return Ok(None);
        };
        if path[goal].is_some() {
            continue;
        }
        if value && edges.iter().any(|&e| b.walls[e] == Some(false)) {
            return Err(Conflict::Size);
        }
        let marks: Vec<_> = edges
            .into_iter()
            .filter(|&e| b.walls[e].is_none())
            .map(|e| (e, value))
            .collect();
        if !marks.is_empty() {
            let focus = tiles
                .iter()
                .enumerate()
                .filter(|(i, _)| *i == a || *i == c || path[*i].is_some())
                .flat_map(|(_, t)| t.iter().copied())
                .collect();
            return Ok(Some(Deduction::new("color_balance", marks, focus)));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn allocate_singletons() {
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    assert_eq!(
        find(&b, &mut super::fixtures::budget())
            .unwrap()
            .unwrap()
            .marks,
        vec![(0, false)]
    );
}
