// Thin self-authored puzzles with a reproducible removal order.
use dbchoco_kit::{count_solutions, puzzlink, solve, Clue, Limits, Puzzle, State};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let listing = std::fs::read_to_string(&args[1]).unwrap();
    let index: usize = args[2].parse().unwrap();
    let seed: u64 = args[3].parse().unwrap();
    let Some(line) = listing.lines().nth(index) else {
        return;
    };
    let (id, url) = line.split_once('\t').unwrap();
    let p = puzzlink::parse(url).unwrap();
    if !(8..=12).contains(&p.w()) || !(8..=12).contains(&p.h()) {
        return;
    }
    let c = count_solutions(&p, 2, 5_000_000);
    if c.exhausted || c.solutions != 1 {
        return;
    }
    let answer = c.first.unwrap();
    let mut rng = (index as u64 + 1)
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(seed);
    let mut clues = p.clues().to_vec();
    if args.get(4).is_some_and(|s| s == "--relocate") {
        let mut neighbors = vec![Vec::new(); p.len()];
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            if !answer[e] {
                neighbors[a].push(b);
                neighbors[b].push(a);
            }
        }
        let mut visited = vec![false; p.len()];
        clues.fill(Clue::None);
        for root in 0..p.len() {
            if visited[root] {
                continue;
            }
            let mut cells = vec![root];
            visited[root] = true;
            let mut head = 0;
            while head < cells.len() {
                let i = cells[head];
                head += 1;
                for &j in &neighbors[i] {
                    if !visited[j] {
                        visited[j] = true;
                        cells.push(j);
                    }
                }
            }
            let n = cells
                .iter()
                .filter(|&&i| matches!(p.clues()[i],Clue::Number(n) if n>0))
                .count();
            for i in (1..cells.len()).rev() {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                cells.swap(i, (rng >> 32) as usize % (i + 1));
            }
            for &i in cells.iter().take(n) {
                clues[i] = Clue::Number((cells.len() / 2) as u32);
            }
        }
        let relocated = Puzzle::new(p.w(), p.h(), p.gray().to_vec(), clues.clone()).unwrap();
        let c = count_solutions(&relocated, 2, 500_000);
        if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&answer) {
            return;
        }
    }
    let mut order: Vec<_> = (0..p.len()).filter(|&i| clues[i] != Clue::None).collect();
    for i in (1..order.len()).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        order.swap(i, (rng >> 32) as usize % (i + 1));
    }
    for i in order {
        let old = clues[i];
        clues[i] = Clue::None;
        let candidate = Puzzle::new(p.w(), p.h(), p.gray().to_vec(), clues.clone()).unwrap();
        let c = count_solutions(&candidate, 2, 250_000);
        if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&answer) {
            clues[i] = old;
        }
    }
    let count = clues.iter().filter(|&&c| c != Clue::None).count();
    if count * 100 > 15 * p.len() {
        return;
    }
    let candidate = Puzzle::new(p.w(), p.h(), p.gray().to_vec(), clues).unwrap();
    let c = count_solutions(&candidate, 2, 5_000_000);
    if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&answer) {
        return;
    }
    let s = solve(&candidate, &Limits::default());
    if s.state != State::Solved || s.walls.iter().zip(&answer).any(|(a, &b)| *a != Some(b)) {
        return;
    }
    println!(
        "sparse-{id}-{seed}\t{}\t{}\t{}",
        puzzlink::to_puzzlink(&candidate).split_once('?').unwrap().1,
        answer
            .iter()
            .map(|&v| if v { '1' } else { '0' })
            .collect::<String>(),
        s.tier
    );
}
