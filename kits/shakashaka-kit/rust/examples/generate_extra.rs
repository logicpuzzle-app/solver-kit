use shakashaka_kit::*;
fn main() {
    let shapes = std::env::args().any(|arg| arg == "--shapes");
    let mut seed = if shapes { 314159u64 } else { 42u64 };
    if shapes {
        if let Some(seed_arg) = std::env::args().nth(2) {
            seed = seed_arg.parse().expect("numeric seed");
        }
    }
    let mut counts = [0; 8];
    let mut rand = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 32) as usize) % n
    };
    let mut covered = std::collections::BTreeSet::new();
    let requested = [
        "wall_clue",
        "l_corner",
        "black_sandwich",
        "gap_triangles",
        "one_knight",
        "four_knight",
    ];
    for _ in 0..100000 {
        let w = 5 + rand(6);
        let h = 5 + rand(6);
        let density = 10 + rand(25);
        let mut clues: Vec<_> = (0..w * h)
            .map(|_| {
                if rand(100) < density {
                    Clue::Unknown
                } else {
                    Clue::None
                }
            })
            .collect();
        let p = Puzzle::new(w, h, clues.clone()).unwrap();
        let c = count_solutions(&p, 1, 20000);
        let Some(a) = c.first else { continue };
        for (i, clue) in clues.iter_mut().enumerate() {
            if *clue == Clue::Unknown && rand(100) < 85 {
                let x = i % w;
                let y = i / w;
                let n = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ]
                .into_iter()
                .flatten()
                .filter(|&j| a[j] != 0)
                .count();
                *clue = Clue::Number(n as u16);
            }
        }
        let p = Puzzle::new(w, h, clues).unwrap();
        let c = count_solutions(&p, 2, 30000);
        if c.solutions != 1 || c.exhausted {
            continue;
        }
        let s = solve(&p, &Limits::default());
        if s.state != State::Solved {
            continue;
        }
        if !shapes {
            let tier = s.tier as usize;
            if (2..=6).contains(&tier) && counts[tier] < 8 {
                counts[tier] += 1;
                println!(
                    "extra-{}-{}\t{}",
                    tier,
                    counts[tier],
                    puzzlink::to_puzzlink(&p)
                );
                if counts[2..=6].iter().all(|&n| n >= 6) {
                    break;
                }
            }
            continue;
        }
        let fresh: Vec<_> = requested
            .iter()
            .copied()
            .filter(|id| !covered.contains(id) && s.steps.iter().any(|step| step.technique == *id))
            .collect();
        if !fresh.is_empty() {
            println!("shape-{}\t{}", fresh[0], puzzlink::to_puzzlink(&p));
            covered.extend(fresh);
            if covered.len() == requested.len() {
                break;
            }
        }
    }
}
