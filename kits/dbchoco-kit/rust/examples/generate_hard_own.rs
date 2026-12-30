// Build small original boards from randomly split rectangles whose two
// colors coincide under a half turn. Retain independently verified hard
// boards for further clue thinning or extension.
use dbchoco_kit::{check_solution, count_solutions, puzzlink, solve, Clue, Limits, Puzzle, State};

struct Random(u64);
impl Random {
    fn choose(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as usize % n
    }
    fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.choose(i + 1));
        }
    }
}
fn connected(color: &[bool], w: usize, h: usize, value: bool) -> bool {
    let Some(root) = color.iter().position(|&c| c == value) else {
        return false;
    };
    let mut q = vec![root];
    let mut seen = vec![false; w * h];
    seen[root] = true;
    let mut head = 0;
    while head < q.len() {
        let i = q[head];
        head += 1;
        let x = i % w;
        let y = i / w;
        for j in [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
        {
            if !seen[j] && color[j] == value {
                seen[j] = true;
                q.push(j);
            }
        }
    }
    q.len() * 2 == color.len()
}
fn main() {
    let seed: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut rng = Random(seed.wrapping_mul(0x9e3779b97f4a7c15));
    let w: usize = std::env::args()
        .nth(2)
        .map(|s| s.parse().unwrap())
        .unwrap_or(6);
    assert!((6..=8).contains(&w) && w & 1 == 0);
    let h = w;
    let mut rects = vec![(0, 0, w, h)];
    let mut done = Vec::new();
    while let Some((x, y, a, b)) = rects.pop() {
        let mut cuts = Vec::new();
        for i in 1..a {
            if (i * b) & 1 == 0 {
                cuts.push((true, i));
            }
        }
        for i in 1..b {
            if (i * a) & 1 == 0 {
                cuts.push((false, i));
            }
        }
        if cuts.is_empty() || (a * b <= 12 && rng.choose(4) == 0) {
            done.push((x, y, a, b));
            continue;
        }
        let (vertical, i) = cuts[rng.choose(cuts.len())];
        if vertical {
            rects.extend([(x, y, i, b), (x + i, y, a - i, b)]);
        } else {
            rects.extend([(x, y, a, i), (x, y + i, a, b - i)]);
        }
    }
    let mut gray = vec![false; w * h];
    let mut groups = vec![0; w * h];
    let mut sizes = vec![0; w * h];
    let mut clues = vec![Clue::None; w * h];
    for (k, (x, y, a, b)) in done.into_iter().enumerate() {
        let n = a * b / 2;
        let mut color = vec![false; a * b];
        let mut found = false;
        for _ in 0..128 {
            for i in 0..n {
                color[i] = rng.choose(2) == 0;
                color[a * b - 1 - i] = !color[i];
            }
            if connected(&color, a, b, false) && connected(&color, a, b, true) {
                found = true;
                break;
            }
        }
        if !found {
            for (i, g) in color.iter_mut().enumerate() {
                *g = if a & 1 == 0 {
                    i % a < a / 2
                } else {
                    i / a < b / 2
                };
            }
        }
        let mut cells = Vec::new();
        for (i, &g) in color.iter().enumerate() {
            let j = (y + i / a) * w + x + i % a;
            gray[j] = g;
            groups[j] = k;
            sizes[j] = n;
            cells.push(j);
        }
        clues[cells[rng.choose(cells.len())]] = Clue::Number(n as u32);
    }
    let mut p = Puzzle::new(w, h, gray.clone(), clues.clone()).unwrap();
    let expected: Vec<_> = p
        .edges()
        .iter()
        .map(|&(a, b)| groups[a] != groups[b])
        .collect();
    if check_solution(&p, &expected).is_err() {
        return;
    }
    let mut order: Vec<_> = (0..p.len()).collect();
    rng.shuffle(&mut order);
    for &i in &order {
        let c = count_solutions(&p, 2, 250_000);
        if !c.exhausted && c.solutions == 1 && c.first.as_ref() == Some(&expected) {
            break;
        }
        clues[i] = Clue::Number(sizes[i] as u32);
        p = Puzzle::new(w, h, gray.clone(), clues.clone()).unwrap();
    }
    rng.shuffle(&mut order);
    for i in order {
        if clues[i] == Clue::None {
            continue;
        }
        let old = clues[i];
        clues[i] = Clue::None;
        let candidate = Puzzle::new(w, h, gray.clone(), clues.clone()).unwrap();
        let c = count_solutions(&candidate, 2, 250_000);
        if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&expected) {
            clues[i] = old;
        } else {
            p = candidate;
        }
    }
    let c = count_solutions(&p, 2, 5_000_000);
    if c.exhausted || c.solutions != 1 || c.first.as_ref() != Some(&expected) {
        return;
    }
    let s = solve(&p, &Limits::default());
    if s.state != State::Solved
        || s.tier < 5
        || s.walls.iter().zip(&expected).any(|(a, &b)| *a != Some(b))
    {
        return;
    }
    println!(
        "own-hard-{w}-{seed}\t{}\t{}\t{}",
        puzzlink::to_puzzlink(&p).split_once('?').unwrap().1,
        expected
            .iter()
            .map(|&v| if v { '1' } else { '0' })
            .collect::<String>(),
        s.tier
    );
}
