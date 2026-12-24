//! Packing features measured before a human move using the kit's room search.
use super::{AnswerModel, Board, CellState, Force, Found, Listing, Reach, RoomSearch};

const CAP: usize = 128;
const NODES: usize = 100_000;
const WORK: u64 = 2_000_000;
const REACH: Reach = Reach {
    max_cells: usize::MAX,
    min_cells: 0,
    per_search: NODES,
    per_room: NODES,
    listing: 0,
    outside: false,
    rows: 0,
};

struct Count {
    patterns: Vec<Vec<bool>>,
    status: &'static str,
}

fn listing(search: &mut RoomSearch<'_>) -> Count {
    search.collect = Some(CAP + 1);
    let (found, _, _) = crate::work::measure(Some(WORK), || search.search(Force::Nothing));
    let patterns = std::mem::take(&mut search.patterns);
    search.collect = None;
    let status = if patterns.len() > CAP {
        "count_cap"
    } else if found == Found::No {
        "exact"
    } else {
        "search_cap"
    };
    Count { patterns, status }
}

fn maximum(search: &mut RoomSearch<'_>) -> (usize, usize) {
    let needed = search.need;
    let mut upper = search.capacity(0);
    // Each probe keeps the same pre-move state and changes only the number of additional blacks.
    while upper > needed && !search.corners_suffice(0, upper) {
        upper -= 1;
    }
    let mut possible = upper;
    let mut lower = needed;
    let _ = crate::work::measure(Some(WORK), || {
        for n in (needed + 1..=upper).rev() {
            search.need = n;
            match search.search(Force::Nothing) {
                Found::Yes => {
                    lower = n;
                    break;
                }
                Found::No if possible == n => possible -= 1,
                Found::No => {}
                Found::Budget => break,
            }
        }
    });
    search.need = needed;
    (lower, possible)
}

type Point = (i32, i32);

fn periodic(cells: &[Point], pattern: &[bool], width: usize, height: usize) -> bool {
    let origin = (
        cells.iter().map(|p| p.0).min().unwrap(),
        cells.iter().map(|p| p.1).min().unwrap(),
    );
    let at = |x: usize, y: usize| pattern[y * width + x];
    let tiled = (1..=4.min(width)).any(|dx| {
        (dx <= 2 || dx * 2 <= width)
            && (1..=4.min(height)).any(|dy| {
                (dy <= 2 || dy * 2 <= height)
                    && cells.iter().all(|&(x, y)| {
                        let x = (x - origin.0) as usize;
                        let y = (y - origin.1) as usize;
                        at(x, y) == at(x % dx, y % dy)
                    })
            })
    });
    tiled
        || (width + 1).is_power_of_two()
            && (height + 1).is_power_of_two()
            && (0..height).all(|y| {
                (0..width).all(|x| {
                    // The recursive firework occupies even/even cells of each lattice,
                    // and applies the same rule to the remaining odd/odd lattice.
                    at(x, y) == ((x + 1).trailing_zeros() == (y + 1).trailing_zeros())
                })
            })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Geometry {
    Regular,
    Irregular,
    Unknown,
}

struct LocalProbe {
    count: Count,
    slack: (usize, usize),
}

struct Probe {
    cells: Vec<Point>,
    iso: LocalProbe,
    now: LocalProbe,
    geometry: Geometry,
}

fn probe(board: &Board, answer: &AnswerModel, room: usize) -> Result<Probe, &'static str> {
    let want = board
        .room(room)
        .clue
        .filter(|&n| n >= 0)
        .ok_or("unnumbered")?;
    let mut iso = AnswerModel::new(board);
    for &cell in &board.room(room).cells {
        let colour = answer.cells()[cell];
        if colour != CellState::Unknown {
            iso.set(cell, colour).map_err(|_| "state")?;
        }
    }
    let run = |model: &AnswerModel, collect_cells: bool| {
        let mut environment = Listing::new(board, model).map_err(|_| "preparation")?;
        let mut search = RoomSearch::new(
            board,
            model,
            &mut environment.earth,
            &mut environment.black,
            room,
            want,
            REACH,
        )
        .map_err(|_| "contradiction")?
        .ok_or("empty")?;
        let cells: Vec<_> = if collect_cells {
            search
                .cells
                .iter()
                .map(|&cell| board.position(cell))
                .collect()
        } else {
            Vec::new()
        };
        let need = search.need;
        let count = listing(&mut search);
        // The trace normally guarantees a witness. Budget-limited counts still give valid bounds.
        if count.status == "exact" && count.patterns.is_empty() {
            return Err("no_placement");
        }
        let (lo, hi) = maximum(&mut search);
        Ok((
            cells,
            LocalProbe {
                count,
                slack: (lo - need, hi - need),
            },
        ))
    };
    let (cells, iso) = run(&iso, true)?;
    let (_, now) = run(answer, false)?;
    let span = |point: fn(&Point) -> i32| {
        (cells.iter().map(point).max().unwrap() - cells.iter().map(point).min().unwrap() + 1)
            as usize
    };
    let (width, height) = (span(|p| p.0), span(|p| p.1));
    let rectangle = width * height == cells.len();
    let geometry = if !rectangle
        || iso
            .count
            .patterns
            .iter()
            .any(|p| !periodic(&cells, p, width, height))
    {
        Geometry::Irregular
    } else if iso.count.status == "exact" {
        Geometry::Regular
    } else {
        Geometry::Unknown
    };
    Ok(Probe {
        cells,
        iso,
        now,
        geometry,
    })
}

#[derive(Default)]
pub(crate) struct Features {
    counts: [usize; 4],
    sizes: [usize; 4],
    max_iso_count: usize,
    slack1: usize,
    slack2: usize,
}

impl Features {
    pub(crate) fn record(&mut self, board: &Board, answer: &AnswerModel, room: usize) {
        let Ok(probe) = probe(board, answer, room) else {
            return;
        };
        match probe.now.slack {
            (0, 0) => {
                let n = probe.iso.count.patterns.len();
                self.max_iso_count = self.max_iso_count.max(n);
                let geometry = match probe.geometry {
                    Geometry::Regular => 0,
                    Geometry::Irregular => 2,
                    Geometry::Unknown => return,
                };
                let multiplicity = match n {
                    1 if probe.iso.count.status == "exact" => 0,
                    2.. => 1,
                    _ => return,
                };
                let class = geometry + multiplicity;
                self.counts[class] += 1;
                self.sizes[class] = self.sizes[class].max(probe.cells.len());
            }
            (1, 1) => self.slack1 += 1,
            (2, 2) => self.slack2 += 1,
            _ => {}
        }
    }

    pub(crate) fn values(self) -> [f64; 11] {
        let [t1, t2, t3, t4] = self.counts.map(|n| n as f64);
        let [max1, max2, max3, max4] = self.sizes.map(|n| n as f64);
        [
            t1,
            t2,
            t3,
            t4,
            max1,
            max2,
            max3,
            max4,
            (self.max_iso_count.max(1) as f64).log2(),
            self.slack1 as f64,
            self.slack2 as f64,
        ]
    }
}
