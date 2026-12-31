use shikaku_kit::{
    check_solution, count_solutions, puzzlink, solution_owner, solve, Clue, Limits, Puzzle, Solved,
    State,
};
use std::{collections::BTreeMap, fs, path::Path};
const OWN: &str = include_str!("../../testdata/own.tsv");
const ANSWERS: &str = include_str!("../../testdata/own-answers.tsv");
fn parse(url: &str) -> Puzzle {
    puzzlink::parse(url).unwrap()
}
fn sound(p: &Puzzle, s: &Solved, answer: &[bool]) {
    let owner = solution_owner(p, answer).unwrap();
    let mut seen = vec![false; p.len()];
    let mut seen_edges = std::collections::BTreeSet::new();
    let mut seen_rects = std::collections::BTreeSet::new();
    for &(i, _) in p.numbers() {
        seen[i] = true;
    }
    for step in &s.steps {
        assert!(!step.cells.is_empty());
        for &(i, id) in &step.cells {
            assert!(!seen[i], "duplicate cell");
            seen[i] = true;
            assert_eq!(owner[i], id);
        }
        for &i in &step.wall {
            assert!(answer[i]);
            assert!(seen_edges.insert(i));
        }
        for &i in &step.open {
            assert!(!answer[i]);
            assert!(seen_edges.insert(i));
        }
        for &id in &step.rects {
            assert!(s.rects[id].is_some());
            assert!(seen_rects.insert(id));
        }
    }
    for (i, &v) in s.owner.iter().enumerate() {
        assert_eq!(seen[i], v.is_some());
        if let Some(v) = v {
            assert_eq!(v, owner[i]);
        }
    }
    for (a, &b) in s.walls.iter().zip(answer) {
        assert!(a.is_none_or(|v| v == b));
    }
    for (id, r) in s.rects.iter().enumerate() {
        if let Some(r) = r {
            let cells: Vec<_> = (r.y..r.y + r.h)
                .flat_map(|y| (r.x..r.x + r.w).map(move |x| y * p.w() + x))
                .collect();
            assert_eq!(cells.len(), owner.iter().filter(|&&v| v == id).count());
            assert!(cells.iter().all(|&i| owner[i] == id));
        }
    }
    if s.state == State::Solved {
        assert_eq!(
            s.walls,
            answer.iter().copied().map(Some).collect::<Vec<_>>()
        );
        assert!(s.rects.iter().all(Option::is_some));
    }
}
fn validate(p: &Puzzle, limits: &Limits) {
    let c = count_solutions(p, 2, 5_000_000);
    assert!(!c.exhausted);
    let s = solve(p, limits);
    match s.state {
        State::Solved => {
            assert_eq!(c.solutions, 1, "{}", puzzlink::to_puzzlink(p));
            sound(p, &s, c.first.as_ref().unwrap());
        }
        State::Broken => assert_eq!(c.solutions, 0, "{}", puzzlink::to_puzzlink(p)),
        State::Stuck => {
            if c.solutions == 1 {
                sound(p, &s, c.first.as_ref().unwrap());
            }
        }
    }
}
#[test]
fn own_all() {
    let answers: BTreeMap<_, _> = ANSWERS
        .lines()
        .map(|l| l.split_once('\t').unwrap())
        .collect();
    for line in OWN.lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = parse(url);
        assert_eq!(
            puzzlink::to_puzzlink(&p)
                .strip_prefix("https://puzz.link/p?")
                .unwrap(),
            url,
            "{id}"
        );
        let c = count_solutions(&p, 2, 5_000_000);
        assert!(!c.exhausted);
        assert_eq!(c.solutions, 1, "{id}");
        let answer = c.first.unwrap();
        if let Some(raw) = answers.get(id) {
            let expected: Vec<_> = raw.bytes().map(|v| v == b'1').collect();
            assert!(check_solution(&p, &expected).is_ok());
            assert_eq!(answer, expected, "{id}");
        }
        let s = solve(&p, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        sound(&p, &s, &answer);
    }
}
#[test]
fn corpus_sound_if_available() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/corpus.tsv");
    if !path.exists() {
        return;
    }
    for line in fs::read_to_string(path).unwrap().lines() {
        let p = parse(line.rsplit('\t').next().unwrap());
        let c = count_solutions(&p, 2, 5_000_000);
        let s = solve(&p, &Limits::default());
        if !c.exhausted && c.solutions == 1 {
            assert_ne!(s.state, State::Broken);
            sound(&p, &s, c.first.as_ref().unwrap());
        }
        if s.state == State::Solved {
            assert!(!c.exhausted && c.solutions == 1);
        }
        if s.state == State::Broken && !c.exhausted {
            assert_eq!(c.solutions, 0);
        }
    }
}
#[test]
fn small_boards_finish_only_with_one_answer() {
    let mut cases = 0;
    for (w, h, full) in [
        (1usize, 4usize, true),
        (2, 3, true),
        (2, 4, false),
        (3, 3, false),
        (4, 2, false),
        (1, 6, true),
    ] {
        let n = w * h;
        let base = n + 2;
        let combinations = base.pow(n as u32);
        let runs = if full { combinations } else { 10_000 };
        let mut seed = 123456789u64;
        for k in 0..runs {
            let mut code = if full {
                k
            } else {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                (seed >> 16) as usize % combinations
            };
            let clues = (0..n)
                .map(|_| {
                    let v = code % base;
                    code /= base;
                    match v {
                        0 => None,
                        1 => Some(Clue::Unknown),
                        _ => Some(Clue::Number((v - 1) as u32)),
                    }
                })
                .collect();
            validate(&Puzzle::new(w, h, clues).unwrap(), &Limits::unlimited());
            cases += 1;
        }
    }
    eprintln!("small board cases: {cases}");
}
#[test]
fn modified_boards() {
    let mut cases = 0;
    for line in OWN.lines() {
        let p = parse(line.split_once('\t').unwrap().1);
        let numbered: Vec<_> = p
            .numbers()
            .iter()
            .filter(|(_, c)| matches!(c, Clue::Number(_)))
            .copied()
            .collect();
        for &(i, _) in p.numbers() {
            let mut clues = p.clues().to_vec();
            clues[i] = None;
            validate(
                &Puzzle::new(p.w(), p.h(), clues).unwrap(),
                &Limits::unlimited(),
            );
            cases += 1;
        }
        for &(i, c) in &numbered {
            let Clue::Number(n) = c else { unreachable!() };
            let mut changes = vec![Clue::Unknown, Clue::Number(n + 1)];
            if n > 1 {
                changes.push(Clue::Number(n - 1));
            }
            for new in changes {
                let mut clues = p.clues().to_vec();
                clues[i] = Some(new);
                validate(
                    &Puzzle::new(p.w(), p.h(), clues).unwrap(),
                    &Limits::unlimited(),
                );
                cases += 1;
            }
        }
    }
    eprintln!("modified board cases: {cases}");
}
#[test]
fn multiple_none_and_limit() {
    assert_eq!(
        count_solutions(&parse("shikaku/3/1/.g."), 2, 100).solutions,
        2
    );
    assert_eq!(
        count_solutions(&parse("shikaku/3/1/2h"), 2, 100).solutions,
        0
    );
    assert_eq!(
        count_solutions(&parse("shikaku/2/2/j"), 2, 100).solutions,
        0
    );
    assert!(count_solutions(&parse("shikaku/3/1/.g."), 2, 1).exhausted);
    assert!(count_solutions(&parse("shikaku/3/1/.g."), 2, 0).exhausted);
    assert!(check_solution(&parse("shikaku/2/2/4i"), &[true, false, false, false]).is_err());
}
#[test]
fn url_formats() {
    for url in [
        "aho/1/1/1",
        "shikaku/0/1/1",
        "shikaku/1/x/1",
        "shikaku/v:foo/1/1/1",
        "shikaku/1/1/!",
        "shikaku/1/1/0",
        "shikaku/1/1/-00",
        "shikaku/1/1/+1",
    ] {
        assert!(puzzlink::parse(url).is_err(), "{url}");
    }
    let p = parse("shikaku/2/1/g./");
    assert_eq!(
        puzzlink::to_puzzlink(&p),
        "https://puzz.link/p?shikaku/2/1/g./"
    );
    assert_eq!(p, parse("https://puzz.link/p?shikaku/2/1/g. extra"));
    assert_eq!(p, parse("shikaku/2/1/g./extra text"));
    assert_eq!(parse("shikaku/3/1/2"), parse("shikaku/3/1/2h"));
    for body in ["-ff", "+fff", "=abc", "@abc", "*abcd", "$abcde"] {
        let url = format!("https://puzz.link/p?shikaku/1/1/{body}");
        assert_eq!(puzzlink::to_puzzlink(&parse(&url)), url);
    }
    assert_eq!(parse("shikaku/1/1/%abc"), parse("shikaku/1/1/@abc"));
}
#[test]
fn deterministic_and_no_trial() {
    for line in OWN.lines() {
        let p = parse(line.split_once('\t').unwrap().1);
        assert_eq!(solve(&p, &Limits::default()), solve(&p, &Limits::default()));
        let s = solve(
            &p,
            &Limits {
                trial_work: 0,
                ..Limits::default()
            },
        );
        assert!(s.steps.iter().all(|step| step.tier <= 5));
    }
}
#[test]
fn simple_techniques() {
    let p = parse("shikaku/3/1/3h");
    let s = solve(&p, &Limits::default());
    assert_eq!(s.steps[0].technique, "only_rect");
    assert_eq!(s.steps[0].cells, vec![(1, 0), (2, 0)]);
    let p = parse("shikaku/1/1/1");
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Solved);
    assert!(s.steps.is_empty());
    assert!(s.rects[0].is_some());
    let p = parse("shikaku/4/1/g3g.");
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Solved);
    assert!(s.steps.iter().any(|step| step.cells.contains(&(2, 0))));
}

#[test]
fn only_owner_closes_its_rectangle_in_one_step() {
    let p = parse("shikaku/3/3/2ggg4g3gg");
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Solved);
    let step = &s.steps[0];
    // Only the 4 reaches cell 2. Its remaining rectangle also contains 1 and 5.
    assert_eq!(step.technique, "only_owner");
    assert_eq!(step.focus, vec![2, 4]);
    assert_eq!(step.cells, vec![(1, 1), (2, 1), (5, 1)]);
    assert_eq!(step.rects, vec![1]);
    // The other clues' placements follow in separate steps.
    assert_eq!(s.steps.len(), 3);
    assert_eq!(s.steps[1].rects, vec![0]);
    assert_eq!(s.steps[2].rects, vec![2]);
    let count = count_solutions(&p, 2, 1000);
    assert_eq!(count.solutions, 1);
    sound(&p, &s, &count.first.unwrap());
}

const EXTRA: &str = include_str!("../../testdata/own-extra.tsv");
#[test]
fn extra_techniques() {
    let expected = [
        ("extra-001", "common", (8, 0)),
        ("extra-001", "only_owner", (11, 3)),
        ("extra-001", "only_rect", (42, 7)),
        ("extra-002", "strand", (21, 1)),
        ("extra-003", "pair", (38, 7)),
        ("extra-004", "read_strand", (35, 1)),
        ("extra-005", "read_area", (51, 5)),
        ("extra-006", "read_squeeze", (54, 10)),
        ("extra-007", "area", (34, 3)),
        ("extra-008", "short_read", (75, 6)),
    ];
    for line in EXTRA.lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = parse(url);
        assert_eq!(
            puzzlink::to_puzzlink(&p)
                .strip_prefix("https://puzz.link/p?")
                .unwrap(),
            url
        );
        let c = count_solutions(&p, 2, 5_000_000);
        assert_eq!(c.solutions, 1);
        assert!(!c.exhausted);
        let s = solve(&p, &Limits::default());
        assert_eq!(s.state, State::Solved);
        sound(&p, &s, c.first.as_ref().unwrap());
        for &(_, technique, cell) in expected.iter().filter(|&&(v, _, _)| v == id) {
            assert!(
                s.steps
                    .iter()
                    .any(|step| step.technique == technique && step.cells.contains(&cell)),
                "{id} {technique}"
            );
        }
        assert!((1.0..=5.99).contains(&shikaku_kit::puzsq_rating(&shikaku_kit::summary(&p, &s))));
    }
}
#[path = "../examples/support/tile.rs"]
mod tile;

#[test]
fn large_tiled_puzzles() {
    for line in include_str!("../../testdata/own-large.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let p = tile::tile(
            fields[0],
            fields[1].parse().unwrap(),
            fields[2].parse().unwrap(),
        )
        .unwrap();
        if cfg!(debug_assertions) && p.len() >= 40_000 {
            continue;
        }
        let s = solve(&p, &Limits::unlimited());
        let c = count_solutions(&p, 2, 5_000_000);
        if s.state == State::Solved {
            let answer: Vec<_> = s.walls.iter().map(|wall| wall.unwrap()).collect();
            assert!(check_solution(&p, &answer).is_ok());
            assert!(c.exhausted || c.solutions == 1);
            if c.solutions == 1 && !c.exhausted {
                assert_eq!(answer, c.first.unwrap());
            }
        } else if !c.exhausted && c.solutions == 1 {
            sound(&p, &s, &c.first.unwrap());
            assert_ne!(s.state, State::Broken);
        }
        if c.solutions >= 2 {
            assert_ne!(s.state, State::Solved);
        }
        if matches!(fields[0], "extra-005" | "own-023") {
            assert_eq!(c.solutions, 2);
        } else {
            assert_eq!(s.state, State::Solved);
        }
        eprintln!(
            "{}: {}x{}, {:?}, tier {}, count {} (exhausted {})",
            fields[0],
            p.w(),
            p.h(),
            s.state,
            s.tier,
            c.solutions,
            c.exhausted
        );
    }
}

#[test]
fn large_board_guard() {
    use shikaku_kit::MAX_CELLS;
    for n in [MAX_CELLS, MAX_CELLS + 1] {
        let p = Puzzle::new(n, 1, vec![Some(Clue::Number(1)); n]).unwrap();
        let s = solve(&p, &Limits::unlimited());
        let c = count_solutions(&p, 2, 1);
        assert!(c.exhausted);
        if n == MAX_CELLS {
            assert_eq!(s.state, State::Solved);
            assert!(shikaku_kit::summary(&p, &s).candidate_stats_complete);
            assert_eq!(c.nodes, 1);
        } else {
            assert_eq!(s.state, State::Stuck);
            assert!(!shikaku_kit::summary(&p, &s).candidate_stats_complete);
            assert_eq!(c.nodes, 0);
        }
    }
}

#[test]
fn visible_placements_follow_displayed_ownership() {
    let p = parse("shikaku/3/3/2ggg4g3gg");
    let s = solve(&p, &Limits::default());
    let stats = shikaku_kit::summary(&p, &s);
    let ln2 = 2.0_f64.ln();
    let close = |actual: f64, expected: f64| assert!((actual - expected).abs() < 1e-12);

    // First the 4 has two visible placements, and only the 3 has one.
    // After fixing the 4, each remaining clue has exactly one placement.
    // (R,A,c) = (3,1,2), (2,2,1), (1,1,1).
    assert_eq!(s.steps.len(), 3);
    close(stats.obvious_scarcity, ln2 / 3.0);
    close(stats.ambiguity_mean, ln2 / 3.0);
    close(stats.ambiguity_max, ln2);
    assert_eq!(stats.ambiguity_count, 1);
    close(stats.ambiguity_share, 1.0 / 3.0);
    assert_eq!(stats.ambiguity4_count, 0);
    assert_eq!(stats.no_obvious_count, 0);
    close(stats.no_obvious_share, 0.0);
    // The minimum initial reach of each step's cells is 1, 1, 2.
    close(stats.visible_reach_mean, ln2 / 3.0);

    // An unknown clue has two visible placements, even though the solver
    // knows from the total area that the rectangle must cover both cells.
    let p = parse("shikaku/2/1/.g");
    let s = solve(&p, &Limits::default());
    let stats = shikaku_kit::summary(&p, &s);
    assert_eq!(s.steps.len(), 1);
    close(stats.obvious_scarcity, ln2);
    close(stats.ambiguity_mean, ln2);
    assert_eq!(stats.no_obvious_count, 1);
    close(stats.no_obvious_share, 1.0);
    close(stats.visible_reach_mean, 0.0);
}
