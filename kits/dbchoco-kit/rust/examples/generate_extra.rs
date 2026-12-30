// Thin clues in a self-authored puzzle, preserving its independently verified
// solution. Print two nested levels of thinning as TSV on stdout.
use dbchoco_kit::{count_solutions, puzzlink, solve, Clue, Limits, Puzzle, State};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[1]).unwrap();
    let index: usize = args[2].parse().unwrap();
    let line = input.lines().nth(index).unwrap();
    let (id, url) = line.split_once('\t').unwrap();
    let p = puzzlink::parse(url).unwrap();
    if !(6..=12).contains(&p.w()) || !(6..=12).contains(&p.h()) {
        return;
    }
    let c = count_solutions(&p, 2, 5_000_000);
    if c.exhausted || c.solutions != 1 {
        return;
    }
    let answer = c.first.unwrap();
    let mut clues = p.clues().to_vec();
    let mut order: Vec<_> = (0..p.len()).filter(|&i| clues[i] != Clue::None).collect();
    let mut rng = index as u64 + 1;
    for i in (1..order.len()).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        order.swap(i, (rng >> 32) as usize % (i + 1));
    }
    let original = order.len();
    let mut first = None;
    let mut thinnest = None;
    for i in order {
        let old = clues[i];
        clues[i] = Clue::None;
        let candidate = Puzzle::new(p.w(), p.h(), p.gray().to_vec(), clues.clone()).unwrap();
        let c = count_solutions(&candidate, 2, 150_000);
        if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&answer) {
            clues[i] = old;
            continue;
        }
        let remaining = clues.iter().filter(|&&c| c != Clue::None).count();
        // Keep a medium-density version and the sparsest version reachable
        // in this removal order that the hand-technique solver can finish.
        if remaining <= original / 2 && solve(&candidate, &Limits::default()).state == State::Solved
        {
            if first.is_none() {
                emit(id, 1, &candidate, &answer);
                first = Some(remaining);
            } else if first.is_some_and(|n| remaining < n) {
                thinnest = Some(candidate);
            }
        }
    }
    if let Some(candidate) = thinnest {
        emit(id, 2, &candidate, &answer)
    }
}

fn emit(id: &str, level: usize, p: &Puzzle, answer: &[bool]) {
    println!(
        "extra-{id}-{level}\t{}\t{}",
        puzzlink::to_puzzlink(p).split_once('?').unwrap().1,
        answer
            .iter()
            .map(|&v| if v { '1' } else { '0' })
            .collect::<String>()
    );
}
