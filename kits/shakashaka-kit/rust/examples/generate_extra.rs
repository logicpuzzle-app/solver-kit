use shakashaka_kit::*;
fn main() {
    let mut seed = 42u64;
    let mut rand = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 32) as usize) % n
    };
    let mut counts = [0; 8];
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
        let tier = s.tier as usize;
        if s.state == State::Solved && (2..=6).contains(&tier) && counts[tier] < 8 {
            counts[tier] += 1;
            println!(
                "extra-{}-{}\t{}",
                tier,
                counts[tier],
                puzzlink::to_puzzlink(&p)
            );
            eprintln!("{counts:?}");
            if counts[2..=6].iter().all(|&n| n >= 6) {
                break;
            }
        }
    }
}
