// Extend a self-authored board by congruent rectangular pairs. Verify that
// the extension preserves the original partition and has a unique solution.
use dbchoco_kit::{check_solution, count_solutions, puzzlink, solve, Clue, Limits, Puzzle, State};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let listing = std::fs::read_to_string(&args[1]).unwrap();
    let index: usize = args[2].parse().unwrap();
    let variant: usize = args[3].parse().unwrap();
    let Some(line) = listing.lines().nth(index) else {
        return;
    };
    let (id, url) = line.split_once('\t').unwrap();
    let base = puzzlink::parse(url).unwrap();
    if base.w() > 10 || base.h() > 10 || base.w() & 1 != 0 || base.h() & 1 != 0 {
        return;
    }
    let initial = count_solutions(&base, 2, 5_000_000);
    if initial.exhausted || initial.solutions != 1 {
        return;
    }
    let original = initial.first.unwrap();
    let w = if variant & 4 == 0 {
        12
    } else {
        (base.w() + 2).max(8)
    };
    let h = if variant & 8 == 0 {
        12
    } else {
        (base.h() + 2).max(8)
    };
    let mut gray = vec![false; w * h];
    let mut clues = vec![Clue::None; w * h];
    let mut bands = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if y < base.h() && x < base.w() {
                let b = y * base.w() + x;
                gray[i] = base.gray()[b];
                clues[i] = base.clues()[b];
            } else if y < base.h() {
                let side = usize::from(x >= base.w() + (w - base.w()) / 2);
                gray[i] = (side == 1) ^ (variant & 1 != 0);
                bands[side].push(i);
            } else {
                let side = usize::from(y >= base.h() + (h - base.h()) / 2);
                gray[i] = (side == 1) ^ (variant & 2 != 0);
                bands[2 + side].push(i);
            }
        }
    }
    for (j, cells) in bands.iter().enumerate() {
        let at = if (variant >> 4) & 1 == 0 {
            if j & 1 == 0 {
                0
            } else {
                cells.len() - 1
            }
        } else {
            cells.len() / 2
        };
        clues[cells[at]] = Clue::Number(cells.len() as u32);
    }
    let p = Puzzle::new(w, h, gray, clues).unwrap();
    if p.clues().iter().filter(|&&c| c != Clue::None).count() * 100 > 15 * p.len() {
        return;
    }
    let region = |i: usize| {
        if i / w >= base.h() {
            2
        } else if i % w >= base.w() {
            1
        } else {
            0
        }
    };
    let expected: Vec<_> = p
        .edges()
        .iter()
        .map(|&(a, b)| {
            if region(a) != region(b) {
                true
            } else if region(a) != 0 {
                false
            } else {
                let a = a / w * base.w() + a % w;
                let b = b / w * base.w() + b % w;
                let edge = if b == a + 1 {
                    a / base.w() * (base.w() - 1) + a % base.w()
                } else {
                    (base.w() - 1) * base.h() + a
                };
                original[edge]
            }
        })
        .collect();
    if check_solution(&p, &expected).is_err() {
        return;
    }
    let c = count_solutions(&p, 2, 5_000_000);
    if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&expected) {
        return;
    }
    let s = solve(&p, &Limits::default());
    if s.state != State::Solved || s.walls.iter().zip(&expected).any(|(a, &b)| *a != Some(b)) {
        return;
    }
    println!(
        "sparse-band-{id}-{variant}\t{}\t{}\t{}",
        puzzlink::to_puzzlink(&p).split_once('?').unwrap().1,
        expected
            .iter()
            .map(|&v| if v { '1' } else { '0' })
            .collect::<String>(),
        s.tier
    );
}
