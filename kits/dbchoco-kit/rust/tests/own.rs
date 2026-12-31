use dbchoco_kit::{
    check_solution, count_solutions, puzzlink, solve, summary, techniques, Clue, Limits, Puzzle,
    RuleError, State,
};
use std::collections::BTreeMap;

fn verify(puzzles: &str, answers: &str) {
    let answers: BTreeMap<_, _> = answers
        .lines()
        .map(|l| l.split_once('\t').unwrap())
        .collect();
    for line in puzzles.lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(
            puzzlink::to_puzzlink(&p).split_once('?').unwrap().1,
            url,
            "{id}"
        );
        let c = count_solutions(&p, 2, 5_000_000);
        assert!(!c.exhausted, "{id}");
        assert_eq!(c.solutions, 1, "{id}");
        let answer = c.first.unwrap();
        assert!(check_solution(&p, &answer).is_ok(), "{id}");
        if let Some(expected) = answers.get(id) {
            assert_eq!(
                answer
                    .iter()
                    .map(|&v| if v { '1' } else { '0' })
                    .collect::<String>(),
                *expected,
                "{id}"
            );
        }
        let s = solve(&p, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        assert_eq!(s, solve(&p, &Limits::default()), "{id}");
        let mut replay = vec![None; p.edge_count()];
        for step in &s.steps {
            assert!(!step.wall.is_empty() || !step.open.is_empty(), "{id}");
            if step.candidates.is_some() && !step.partial {
                assert!(step.shape_count > 0, "{id}");
                assert_eq!(
                    step.shapes.len(),
                    if step.shape_count <= 4 {
                        step.shape_count
                    } else {
                        0
                    },
                    "{id}"
                );
                for shape in &step.shapes {
                    assert_eq!(shape.size, shape.cells.len(), "{id}");
                    assert_eq!(
                        shape.cells,
                        dbchoco_kit::polyomino::canonical(&shape.cells),
                        "{id}"
                    );
                }
            }
            for (edges, value) in [(&step.wall, true), (&step.open, false)] {
                for &e in edges {
                    assert_eq!(replay[e], None, "{id}");
                    assert_eq!(answer[e], value, "{id}");
                    replay[e] = Some(value);
                }
            }
        }
        assert_eq!(s.walls, replay, "{id}");
        assert_eq!(
            s.walls,
            answer.iter().map(|&v| Some(v)).collect::<Vec<_>>(),
            "{id}"
        );
        let stats = summary(&p, &s);
        assert_eq!(stats.technique_counts.iter().sum::<usize>(), s.steps.len());
        assert_eq!(stats.technique_edges.iter().sum::<usize>(), p.edge_count());
        assert_eq!(stats.technique_counts.len(), techniques().len());
    }
}

#[test]
fn own() {
    verify(
        include_str!("../../testdata/own.tsv"),
        include_str!("../../testdata/own-answers.tsv"),
    )
}
#[test]
fn extra() {
    verify(
        include_str!("../../testdata/own-extra.tsv"),
        include_str!("../../testdata/own-extra-answers.tsv"),
    )
}

fn puzzle(w: usize, h: usize, gray: &[bool], numbers: &[(usize, u32)]) -> Puzzle {
    let mut clues = vec![Clue::None; w * h];
    for &(i, n) in numbers {
        clues[i] = Clue::Number(n)
    }
    Puzzle::new(w, h, gray.to_vec(), clues).unwrap()
}
#[test]
fn rule_errors() {
    let p = puzzle(2, 1, &[false, false], &[]);
    assert_eq!(check_solution(&p, &[false]), Err(RuleError::SingleColor));
    let p = puzzle(3, 1, &[false, true, false], &[]);
    assert_eq!(
        check_solution(&p, &[false, false]),
        Err(RuleError::TooManyTiles)
    );
    let p = puzzle(2, 1, &[false, true], &[(0, 2)]);
    assert_eq!(
        check_solution(&p, &[false]),
        Err(RuleError::SmallNumberArea)
    );
    let p = puzzle(4, 1, &[false, false, true, true], &[(0, 1)]);
    assert_eq!(
        check_solution(&p, &[false; 3]),
        Err(RuleError::LargeNumberArea)
    );
    let p = puzzle(
        4,
        3,
        &[
            false, false, false, false, false, true, true, true, false, true, true, true,
        ],
        &[],
    );
    assert_eq!(
        check_solution(&p, &vec![false; p.edge_count()]),
        Err(RuleError::DifferentShape)
    );
    let p = puzzle(2, 2, &[false, false, true, true], &[]);
    assert_eq!(
        check_solution(&p, &[false, false, true, false]),
        Err(RuleError::Deadend)
    );
    assert_eq!(check_solution(&p, &[]), Err(RuleError::Length));
}
#[test]
fn counts_and_limit() {
    let p = puzzle(2, 2, &[false, false, true, true], &[]);
    assert_eq!(count_solutions(&p, 2, 100_000).solutions, 2);
    assert!(count_solutions(&p, 2, 1).exhausted);
    let p = puzzle(2, 1, &[false, false], &[]);
    assert_eq!(count_solutions(&p, 2, 100_000).solutions, 0);
    let p = puzzle(2, 1, &[false, true], &[(0, 0)]);
    assert_eq!(count_solutions(&p, 2, 100_000).solutions, 1);
}
#[test]
fn internal_slit() {
    let gray = [
        false, false, false, false, false, false, false, true, false, true, true, true, true, true,
        true, true,
    ];
    let numbers: Vec<_> = (0..16)
        .map(|i| (i, if [5, 6, 9, 10].contains(&i) { 2 } else { 6 }))
        .collect();
    let p = puzzle(4, 4, &gray, &numbers);
    let inner = |i| [5, 6, 9, 10].contains(&i);
    let mut walls: Vec<_> = p
        .edges()
        .iter()
        .map(|&(a, b)| inner(a) != inner(b))
        .collect();
    assert!(check_solution(&p, &walls).is_ok());
    let canonical = walls.clone();
    walls[15] = true; // top-right cross-color slit from frame to the hole
    assert!(check_solution(&p, &walls).is_ok());
    let c = count_solutions(&p, 2, 100_000);
    assert!(!c.exhausted);
    assert_eq!(c.solutions, 1);
    assert_eq!(c.first.unwrap(), canonical);
    let solved = solve(&p, &Limits::default());
    assert_eq!(solved.state, State::Solved);
    assert_eq!(
        solved.walls,
        canonical.into_iter().map(Some).collect::<Vec<_>>()
    );
}
#[test]
fn url_formats() {
    for bad in [
        "lits/2/2/0",
        "dbchoco/x/2/0",
        "dbchoco/0/2/0",
        "dbchoco/2/2/z",
        "dbchoco/1/1/0!",
        "dbchoco/1/1/0-xg",
    ] {
        assert!(puzzlink::parse(bad).is_err(), "{bad}");
    }
    let p = puzzlink::parse("https://puzz.link/p?dbchoco/3/1/g.-10f/more text").unwrap();
    assert_eq!(p.gray(), &[true, false, false]);
    assert_eq!(
        p.clues(),
        &[Clue::Unknown, Clue::Number(16), Clue::Number(15)]
    );
    assert_eq!(puzzlink::parse("dbchoco/3/1/g.-10f trailing").unwrap(), p);
    let p = puzzlink::parse("dbchoco/6/1/00=000%000@001*0000$00000g").unwrap();
    assert_eq!(
        p.clues(),
        &[
            Clue::Number(4096),
            Clue::Number(8192),
            Clue::Number(8193),
            Clue::Number(12240),
            Clue::Number(77776),
            Clue::None
        ]
    );
    assert_eq!(
        puzzlink::to_puzzlink(&p),
        "https://puzz.link/p?dbchoco/6/1/00=000@000@001*0000$00000g"
    );
    let p = puzzlink::parse("dbchoco/3/3/0").unwrap();
    assert_eq!(p.gray(), &[false; 9]);
    assert_eq!(p.clues(), &[Clue::None; 9]);
}
#[test]
fn deterministic_and_limits() {
    let p = puzzlink::parse(
        include_str!("../../testdata/own-extra.tsv")
            .lines()
            .next()
            .unwrap()
            .split_once('\t')
            .unwrap()
            .1,
    )
    .unwrap();
    assert_eq!(solve(&p, &Limits::default()), solve(&p, &Limits::default()));
    let s = solve(
        &p,
        &Limits {
            trial_work: 0,
            ..Limits::default()
        },
    );
    assert!(s.steps.iter().all(|step| step.tier <= 5));
    let s = solve(
        &p,
        &Limits {
            total_work: 0,
            ..Limits::default()
        },
    );
    assert_eq!(s.state, State::Stuck);
    assert!(s.steps.is_empty());
}

#[test]
fn small_counts_match_complete_edge_enumeration() {
    for colors in 0u32..256 {
        if colors.count_ones() != 4 {
            continue;
        }
        let gray: Vec<_> = (0..8).map(|i| colors & (1 << i) != 0).collect();
        for number in 0..=4 {
            let clues = if number == 0 {
                vec![]
            } else {
                vec![(0, number)]
            };
            let p = puzzle(4, 2, &gray, &clues);
            let mut count = 0;
            for mask in 0..(1usize << p.edge_count()) {
                let walls: Vec<_> = (0..p.edge_count()).map(|i| mask & (1 << i) != 0).collect();
                if check_solution(&p, &walls).is_ok() {
                    // Count partitions in their canonical edge representation.
                    let mut groups: Vec<_> = (0..p.len()).collect();
                    for (e, &(a, b)) in p.edges().iter().enumerate() {
                        if !walls[e] {
                            let (from, to) = (groups[a], groups[b]);
                            for group in &mut groups {
                                if *group == from {
                                    *group = to;
                                }
                            }
                        }
                    }
                    if p.edges()
                        .iter()
                        .enumerate()
                        .any(|(e, &(a, b))| walls[e] && groups[a] == groups[b])
                    {
                        continue;
                    }
                    count += 1;
                    if count == 2 {
                        break;
                    }
                }
            }
            let result = count_solutions(&p, 2, 5_000_000);
            assert!(!result.exhausted);
            assert_eq!(result.solutions, count, "colors={colors} number={number}");
        }
    }
}

#[test]
fn long_read_proof_and_limits() {
    let p = puzzle(2, 2, &[false, true, false, true], &[(0, 2)]);
    let limits = Limits {
        total_work: 1,
        ..Limits::default()
    };
    let result = solve(&p, &limits);
    assert_eq!(result.state, State::Solved);
    assert!(result
        .steps
        .iter()
        .any(|step| step.technique == "long_read"));
    for step in result
        .steps
        .iter()
        .filter(|step| step.technique == "long_read")
    {
        assert_eq!(step.assumed.len(), 1);
        let (e, value) = step.assumed[0];
        assert_eq!(result.walls[e], Some(!value));
    }
    let disabled = solve(
        &p,
        &Limits {
            long_read_nodes: 0,
            ..limits.clone()
        },
    );
    assert_eq!(disabled.state, State::Stuck);
    let disabled = solve(
        &p,
        &Limits {
            long_read_work: 0,
            ..limits
        },
    );
    assert_eq!(disabled.state, State::Stuck);
}

// A board the hand solver finishes is reported as having one answer, so it
// must never finish a board that has several answers or none.
#[test]
fn ambiguous_boards_are_not_finished() {
    let (mut several, mut none) = (0, 0);
    for (index, line) in include_str!("../../testdata/own.tsv").lines().enumerate() {
        let (_, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        if p.len() > 36 {
            continue;
        }
        // Drop every number, then also recolor one cell.
        let cell = (index * 7 + 3) % p.len();
        for recolor in [false, true] {
            let mut gray = p.gray().to_vec();
            if recolor {
                gray[cell] = !gray[cell];
            }
            let Some(q) = Puzzle::new(p.w(), p.h(), gray, vec![Clue::None; p.len()]) else {
                continue;
            };
            let c = count_solutions(&q, 2, 2_000_000);
            if c.solutions == 1 || (c.solutions == 0 && c.exhausted) {
                continue;
            }
            let solved = solve(&q, &Limits::default());
            assert_ne!(solved.state, State::Solved, "board {index}");
            // Nor without limits, which the page uses once the default ones stop.
            if solved.state == State::Stuck && p.len() <= 25 {
                let more = solve(&q, &Limits::unlimited());
                assert_ne!(more.state, State::Solved, "board {index}");
            }
            if c.solutions >= 2 {
                several += 1;
            } else {
                none += 1;
            }
        }
    }
    assert!(several >= 30 && none >= 30, "{several} {none}");
}

#[test]
fn large_board() {
    // One row of 1,000 cells, coloured in pairs (white gray, gray white, ...):
    // every block is a white cell with the gray cell beside it.
    let gray: Vec<bool> = (0..1000).map(|i| matches!(i % 4, 1 | 2)).collect();
    let p = Puzzle::new(1000, 1, gray, vec![Clue::None; 1000]).unwrap();
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Solved);
    let walls: Vec<bool> = s.walls.iter().map(|wall| *wall == Some(true)).collect();
    assert!(check_solution(&p, &walls).is_ok());
    assert!(walls
        .iter()
        .enumerate()
        .all(|(e, &wall)| wall == (e % 2 == 1)));
    assert!(s.steps.iter().all(|step| step.technique != "long_read"));
    let untouched = solve(
        &p,
        &Limits {
            large_work: 0,
            ..Limits::default()
        },
    );
    assert_eq!(untouched.state, State::Stuck);
    assert!(untouched.steps.is_empty());
}

#[test]
fn no_limits() {
    // Without limits the small own boards get the same answer.
    for line in include_str!("../../testdata/own.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        if p.len() > 36 {
            continue;
        }
        let more = solve(&p, &Limits::unlimited());
        assert_eq!(more.state, State::Solved, "{id}");
        assert_eq!(more.walls, solve(&p, &Limits::default()).walls, "{id}");
    }
}

#[test]
fn small_boards_finish_only_with_one_answer() {
    // Every colouring of a small board, bare or with one number in the first cell: a finished
    // board means exactly one answer, and a contradiction means none.
    let (mut finished, mut several) = (0, 0);
    for (w, h) in [(2, 3), (3, 2), (2, 4), (4, 2), (3, 3)] {
        let n = w * h;
        for bits in 0u32..1 << n {
            for first in 0..=n / 2 {
                let gray = (0..n).map(|i| bits >> i & 1 == 1).collect();
                let mut clues = vec![Clue::None; n];
                if first > 0 {
                    clues[0] = Clue::Number(first as u32);
                }
                let Some(p) = Puzzle::new(w, h, gray, clues) else {
                    continue;
                };
                let count = count_solutions(&p, 2, 2_000_000);
                assert!(!count.exhausted, "{w}x{h} {bits} {first}");
                match solve(&p, &Limits::unlimited()).state {
                    State::Solved => {
                        assert_eq!(count.solutions, 1, "{w}x{h} {bits} {first}");
                        finished += 1;
                    }
                    State::Broken => assert_eq!(count.solutions, 0, "{w}x{h} {bits} {first}"),
                    State::Stuck => {}
                }
                several += usize::from(count.solutions == 2);
            }
        }
    }
    assert!(finished >= 10 && several >= 10, "{finished} {several}");
}
