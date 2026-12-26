// CommonFunctions.ts, Empty.ts
use crate::{DIRS, NONE};
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Island {
    pub id: usize,
    pub x: usize,
    pub y: usize,
    pub number: Option<u8>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Bridge {
    pub from: usize,
    pub to: usize,
    pub count: u8,
}
#[derive(Clone, Debug)]
pub struct Board {
    pub width: usize,
    pub height: usize,
    pub islands: Vec<Island>,
    pub(crate) neighbors: Vec<[usize; 4]>,
    pub(crate) cells: Vec<usize>,
}
impl Board {
    pub fn parse(url: &str) -> Result<Self, String> {
        let url = url.split_whitespace().next().ok_or("empty_url")?;
        let body = ["https://puzz.link/p?", "https://pzprxs.vercel.app/p?", "p?"]
            .into_iter()
            .find_map(|prefix| url.strip_prefix(prefix))
            .unwrap_or(url);
        let mut parts = body.trim_end_matches('/').split('/');
        match parts.next() {
            Some("hashi" | "hashikake" | "bridges") => {}
            _ => return Err("invalid_puzzle_type".into()),
        }
        let w = parts.next().ok_or("missing_width")?;
        if w.ends_with(':') {
            return Err("unsupported_variant".into());
        }
        let width: usize = w.parse().map_err(|_| "invalid_width")?;
        let height: usize = parts
            .next()
            .ok_or("missing_height")?
            .parse()
            .map_err(|_| "invalid_height")?;
        let body = parts.next().unwrap_or("");
        if parts.next().is_some() {
            return Err("invalid_url".into());
        }
        let area = width
            .checked_mul(height)
            .filter(|a| *a > 0 && *a <= 10_000_000)
            .ok_or("invalid_dimensions")?;
        let mut cells = vec![NONE; area];
        let mut islands = Vec::new();
        let mut pos = 0usize;
        for ch in body.chars() {
            match ch {
                'g'..='z' => pos += (ch as usize) - ('g' as usize) + 1,
                '1'..='8' | '.' => {
                    if pos >= area {
                        return Err("board_overflow".into());
                    }
                    let id = islands.len();
                    cells[pos] = id;
                    islands.push(Island {
                        id,
                        x: pos % width,
                        y: pos / width,
                        number: ch.to_digit(10).map(|n| n as u8),
                    });
                    pos += 1;
                }
                _ => return Err("invalid_cell".into()),
            }
            if pos > area {
                return Err("board_overflow".into());
            }
        }
        let mut board = Self {
            width,
            height,
            islands,
            neighbors: Vec::new(),
            cells,
        };
        board.neighbors = board
            .islands
            .iter()
            .map(|n| DIRS.map(|d| board.ray(n.x, n.y, d)))
            .collect();
        Ok(board)
    }
    /// Nearest island in direction 0=left, 1=up, 2=right, 3=down.
    pub fn neighbor(&self, id: usize, direction: usize) -> Option<usize> {
        let to = *self.neighbors.get(id)?.get(direction)?;
        (to != NONE).then_some(to)
    }
    pub(crate) fn step(&self, x: usize, y: usize, dir: usize) -> Option<(usize, usize)> {
        match dir {
            0 => x.checked_sub(1).map(|x| (x, y)),
            1 => y.checked_sub(1).map(|y| (x, y)),
            2 if x + 1 < self.width => Some((x + 1, y)),
            3 if y + 1 < self.height => Some((x, y + 1)),
            _ => None,
        }
    }
    pub(crate) fn ray(&self, mut x: usize, mut y: usize, dir: usize) -> usize {
        while let Some((nx, ny)) = self.step(x, y, dir) {
            let id = self.cells[ny * self.width + nx];
            if id != NONE {
                return id;
            }
            (x, y) = (nx, ny);
        }
        NONE
    }
    pub(crate) fn crossings(&self, id: usize, along: usize, across: usize) -> Vec<usize> {
        let n = &self.islands[id];
        let (mut x, mut y) = (n.x, n.y);
        let mut ids = vec![];
        while let Some((nx, ny)) = self.step(x, y, along) {
            if self.cells[ny * self.width + nx] != NONE {
                break;
            }
            let to = self.ray(nx, ny, across);
            if to != NONE {
                ids.push(to);
            }
            (x, y) = (nx, ny);
        }
        ids
    }
}
pub fn parse(url: &str) -> Result<Board, String> {
    Board::parse(url)
}
