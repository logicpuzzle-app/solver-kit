use super::{Cell, Unit, STAR};
use serde::Deserialize;

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum Border {
    Number(u8),
    Flag(bool),
    Empty,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub h: usize,
    pub w: usize,
    #[serde(default)]
    borders: Vec<Border>,
    cluster_size: Option<usize>,
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

// room-tones.js の rooms。横につながるマスの組、次に縦につながる組をたどる。
// 部屋番号も隣り合う部屋の並びも最初に現れた順。
fn rooms(p: &Puzzle) -> (Vec<usize>, Vec<Vec<usize>>) {
    let n = p.h * p.w;
    let pairs = (0..n)
        .filter(|i| i % p.w + 1 < p.w)
        .map(|i| (i, i + 1))
        .chain((0..n - p.w).map(|i| (i, i + p.w)));
    let mut parent: Vec<_> = (0..n).collect();
    for (e, (a, b)) in pairs.clone().enumerate() {
        if matches!(
            p.borders.get(e),
            None | Some(Border::Number(0) | Border::Flag(false) | Border::Empty)
        ) {
            let a = find(&mut parent, a);
            parent[a] = find(&mut parent, b);
        }
    }
    let mut ids = vec![None; n];
    let mut near: Vec<Vec<usize>> = Vec::new();
    let room: Vec<_> = (0..n)
        .map(|i| {
            *ids[find(&mut parent, i)].get_or_insert_with(|| {
                near.push(Vec::new());
                near.len() - 1
            })
        })
        .collect();
    for (a, b) in pairs {
        let (r, s) = (room[a], room[b]);
        if r != s && !near[r].contains(&s) {
            near[r].push(s);
            near[s].push(r);
        }
    }
    (room, near)
}

pub(super) struct Board {
    pub explain: bool,
    pub k: usize,
    pub coords: Vec<(usize, usize)>,
    pub room: Vec<usize>,
    // units() と同じ通し番号。仮置きでも各マスの所属は変わらない。
    pub through: Vec<[usize; 3]>,
    pub rows: Vec<Vec<Cell>>,
    pub cols: Vec<Vec<Cell>>,
    pub areas: Vec<Vec<Cell>>,
    pub near: Vec<Vec<Cell>>,
}

impl Board {
    pub fn setup(p: &Puzzle) -> Self {
        let (h, w) = (p.h, p.w);
        let (room, neighbors) = rooms(p);
        let mut areas = vec![Vec::new(); neighbors.len()];
        for (i, &r) in room.iter().enumerate() {
            areas[r].push(i);
        }
        let rows = (0..h).map(|y| (y * w..(y + 1) * w).collect()).collect();
        let cols = (0..w)
            .map(|x| (0..h).map(|y| y * w + x).collect())
            .collect();
        let coords: Vec<_> = (0..h * w).map(|i| (i / w, i % w)).collect();
        let through = coords
            .iter()
            .zip(&room)
            .map(|(&(y, x), &r)| [y, h + x, h + w + r])
            .collect();
        let near = coords
            .iter()
            .enumerate()
            .map(|(i, &(y, x))| {
                let mut list = Vec::with_capacity(8);
                for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let j = yy * w + xx;
                        if j != i {
                            list.push(j);
                        }
                    }
                }
                list
            })
            .collect();
        Self {
            explain: false,
            k: p.cluster_size.unwrap_or(1),
            coords,
            room,
            through,
            rows,
            cols,
            areas,
            near,
        }
    }

    pub fn lines(&self) -> [(Unit, &[Vec<Cell>]); 2] {
        [(Unit::Row, &self.rows), (Unit::Col, &self.cols)]
    }

    pub fn units(&self) -> impl Iterator<Item = (Unit, &[Cell])> {
        self.lines()
            .into_iter()
            .chain([(Unit::Room, self.areas.as_slice())])
            .flat_map(|(kind, units)| units.iter().map(move |unit| (kind, unit.as_slice())))
    }

    pub fn touch(&self, i: Cell, j: Cell) -> bool {
        let (y, x) = self.coords[i];
        let (yy, xx) = self.coords[j];
        i != j && y.abs_diff(yy) <= 1 && x.abs_diff(xx) <= 1
    }
}

pub(super) fn stars(s: &[i8], cells: &[Cell]) -> usize {
    cells.iter().filter(|&&i| s[i] == STAR).count()
}

impl Puzzle {
    pub fn new(h: usize, w: usize, k: usize, borders: Vec<u8>) -> Self {
        Self {
            h,
            w,
            cluster_size: Some(k),
            borders: borders.into_iter().map(Border::Number).collect(),
        }
    }

    pub fn h(&self) -> usize {
        self.h
    }
    pub fn w(&self) -> usize {
        self.w
    }
    pub fn k(&self) -> usize {
        self.cluster_size.unwrap_or(1)
    }

    /// Normalized borders in puzzle URL order, including implicit open edges.
    pub fn borders(&self) -> Vec<u8> {
        (0..self.h * (self.w - 1) + self.w * (self.h - 1))
            .map(|i| match self.borders.get(i) {
                None | Some(Border::Number(0) | Border::Flag(false) | Border::Empty) => 0,
                _ => 1,
            })
            .collect()
    }

    /// Room number of each cell, in row-major order of first occurrence.
    pub fn rooms(&self) -> Vec<usize> {
        rooms(self).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_neighbors_in_edge_order() {
        let p = serde_json::from_str(r#"{"h":2,"w":3,"borders":[0,1,true,false,1,1,0]}"#).unwrap();
        let (room, near) = rooms(&p);
        assert_eq!(room, [0, 0, 1, 2, 1, 1]);
        assert_eq!(near, [vec![1, 2], vec![0, 2], vec![1, 0]]);
        let b = Board::setup(&p);
        assert_eq!(b.areas[1], [2, 4, 5]);
        assert_eq!(b.near[1], [0, 2, 3, 4, 5]);
        for (i, list) in b.near.iter().enumerate() {
            for j in 0..room.len() {
                assert_eq!(b.touch(i, j), list.contains(&j));
            }
        }
    }
}
