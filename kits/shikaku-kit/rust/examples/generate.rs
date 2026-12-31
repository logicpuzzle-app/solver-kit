// Generate original rectangular partitions and retain independently verified
// unique puzzles exhibiting previously unseen techniques.
use shikaku_kit::{
    count_solutions, puzzlink, solution_owner, solve, Clue, Limits, Puzzle, Rect, State,
};
use std::{collections::BTreeSet, env};
struct Rng(u64);
impl Rng {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as usize % n
    }
}
fn original_tiles() -> Vec<(usize, usize, Vec<Vec<usize>>)> {
    include_str!("../../testdata/own.tsv")
        .lines()
        .map(|line| {
            let p = puzzlink::parse(line.split_once('\t').unwrap().1).unwrap();
            let c = count_solutions(&p, 2, 5_000_000);
            assert_eq!(c.solutions, 1);
            let owner = solution_owner(&p, &c.first.unwrap()).unwrap();
            let mut tiles = vec![Vec::new(); p.numbers().len()];
            for (i, id) in owner.into_iter().enumerate() {
                tiles[id].push(i);
            }
            (p.w(), p.h(), tiles)
        })
        .collect()
}
fn main() {
    let attempts = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(20_000);
    let mut rng = Rng(834712390);
    let fresh = env::args().any(|arg| arg == "--fresh");
    let mut seen = BTreeSet::new();
    let mut saved = 0;
    let originals = original_tiles();
    for k in 0..attempts {
        if seen.len() == shikaku_kit::techniques().len() {
            break;
        }
        let w = 5 + rng.pick(7);
        let h = 5 + rng.pick(7);
        let mut cells = vec![None; w * h];
        let mut filled = vec![false; w * h];
        while let Some(i) = filled.iter().position(|&v| !v) {
            let (x, y) = (i % w, i / w);
            let mut options = Vec::new();
            for rh in 1..=(h - y).min(5) {
                for rw in 1..=(w - x).min(5) {
                    if (y..y + rh).all(|j| (x..x + rw).all(|i| !filled[j * w + i])) {
                        options.push(Rect { x, y, w: rw, h: rh });
                    }
                }
            }
            options.sort_by_key(|r| r.w * r.h);
            let from = options.len() / 3;
            let r = options[from + rng.pick(options.len() - from)];
            for j in r.y..r.y + r.h {
                for i in r.x..r.x + r.w {
                    filled[j * w + i] = true;
                }
            }
            let pos = (r.y + rng.pick(r.h)) * w + r.x + rng.pick(r.w);
            cells[pos] = Some(if rng.pick(5) == 0 {
                Clue::Unknown
            } else {
                Clue::Number((r.w * r.h) as u32)
            });
        }
        let p = if fresh || k % 2 == 0 {
            Puzzle::new(w, h, cells).unwrap()
        } else {
            let (w, h, tiles) = &originals[rng.pick(originals.len())];
            let mut clues = vec![None; w * h];
            let mode = rng.pick(5);
            for tile in tiles {
                clues[tile[rng.pick(tile.len())]] = Some(if mode > 0 && rng.pick(10) < mode {
                    Clue::Unknown
                } else {
                    Clue::Number(tile.len() as u32)
                });
            }
            Puzzle::new(*w, *h, clues).unwrap()
        };
        let s = solve(&p, &Limits::default());
        if s.state != State::Solved || s.steps.iter().all(|step| seen.contains(step.technique)) {
            continue;
        }
        let c = count_solutions(&p, 2, 5_000_000);
        if c.solutions != 1 || c.exhausted {
            continue;
        }
        let mut new = Vec::new();
        for step in &s.steps {
            if seen.insert(step.technique) {
                new.push((step.technique, step.cells.clone()));
            }
        }
        saved += 1;
        println!(
            "extra-{saved:03}\t{}",
            puzzlink::to_puzzlink(&p)
                .strip_prefix("https://puzz.link/p?")
                .unwrap()
        );
        eprintln!("{new:?}");
    }
}
