use nurimisaki_kit::{
    check_solution, count_solutions, puzzlink, solve, End, Limits, Puzzle, Solved, State,
};
use std::collections::BTreeMap;

fn verify(p: &Puzzle, s: &Solved, answer: &[bool]) {
    assert_ne!(s.state, State::Broken);
    assert!(check_solution(p, answer).is_ok());
    let mut cells: Vec<_> = p
        .clues()
        .iter()
        .map(|c| (*c != nurimisaki_kit::Clue::None).then_some(false))
        .collect();
    for step in &s.steps {
        assert!(!step.black.is_empty() || !step.white.is_empty());
        assert_eq!(step.cases.is_some(), step.tier == 8);
        if step.tier == 8 {
            assert!(step.cases.unwrap() > 0);
            assert!(step.focus.len() <= 12);
            assert_eq!(step.end, None);
        }
        if step.tier >= 6 {
            assert_eq!(step.rounds, None);
            assert_eq!(step.pivot, None);
            assert_eq!(step.assumed.len(), 1);
            assert!(step.depth.is_some_and(|d| if step.tier == 6 {
                d == 1
            } else if step.tier == 7 {
                d >= 2
            } else {
                d >= 1
            }));
            if step.tier == 6 && step.end.is_some() {
                verify_read(p, &cells, step);
            } else {
                assert!(step.chain.is_empty());
            }
        } else if step.rounds.is_some() {
            assert_eq!(step.depth, None);
            verify_read(p, &cells, step);
        } else {
            assert_eq!(step.depth, None);
            assert!(step.chain.is_empty());
            assert_eq!(step.end, None);
            assert_eq!(step.pivot, None);
            assert_eq!(step.assumed.len(), usize::from(step.tier >= 6));
        }
        for (marks, color) in [(&step.black, true), (&step.white, false)] {
            for &i in marks {
                assert_eq!(answer[i], color);
                assert_eq!(cells[i], None);
                cells[i] = Some(color);
            }
        }
    }
    assert_eq!(cells, s.black);
    if s.state == State::Solved {
        assert_eq!(
            s.black,
            answer.iter().copied().map(Some).collect::<Vec<_>>()
        );
    }
    assert_eq!(s.tier, s.steps.iter().map(|s| s.tier).max().unwrap_or(0));
    assert_eq!(
        nurimisaki_kit::summary(p, s).max_depth,
        s.steps.iter().filter_map(|s| s.depth).max().unwrap_or(0)
    );
}

#[test]
fn own_puzzles() {
    let answers: BTreeMap<_, _> = include_str!("../../testdata/own-answers.tsv")
        .lines()
        .map(|l| l.split_once('\t').unwrap())
        .collect();
    for line in include_str!("../../testdata/own.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let puzzle = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&puzzle), url);
        let count = count_solutions(&puzzle, 2, 5_000_000);
        assert!(!count.exhausted, "{id}");
        assert_eq!(count.solutions, 1, "{id}");
        let answer = count.first.unwrap();
        if let Some(expected) = answers.get(id) {
            assert_eq!(
                answer
                    .iter()
                    .map(|&b| if b { '1' } else { '0' })
                    .collect::<String>(),
                *expected,
                "{id}"
            );
        }
        let extra = nurimisaki_kit::patterns::solve(&puzzle, &Limits::default());
        assert_eq!(extra.state, State::Solved, "{id}");
        verify(&puzzle, &extra, &answer);
        let s = solve(&puzzle, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        verify(&puzzle, &s, &answer);
        assert_eq!(s, solve(&puzzle, &Limits::default()));
        let no_trial = Limits {
            trial_work: 0,
            ..Limits::default()
        };
        let s = solve(&puzzle, &no_trial);
        assert!(s.tier <= 5 && s.work == 0);
        verify(&puzzle, &s, &answer);
    }
}

#[test]
fn count_edge_cases() {
    let p = puzzlink::parse("nurimisaki/2/1/").unwrap();
    assert_eq!(count_solutions(&p, 2, 1000).solutions, 2);
    assert!(count_solutions(&p, 2, 1).exhausted);
    for url in [
        "nurimisaki/2/2/0",
        "nurimisaki/2/2/1",
        "nurimisaki/2/2/-10",
        "nurimisaki/2/1/..",
    ] {
        let p = puzzlink::parse(url).unwrap();
        let c = count_solutions(&p, 2, 1000);
        assert_eq!(c.solutions, 0);
        assert!(!c.exhausted);
    }
}

// Exhaustively cross-check both solvers against the independent checker on
// small boards, including cases with no circles and singleton white areas.
#[test]
fn exhaustive_small() {
    use nurimisaki_kit::Clue::*;
    for (w, h) in [(3, 1), (2, 2), (3, 2)] {
        let n = w * h;
        for code in 0..3usize.pow(n as u32) {
            let mut c = code;
            let clues = (0..n)
                .map(|_| {
                    let v = c % 3;
                    c /= 3;
                    [None, Unknown, Number(2)][v]
                })
                .collect();
            let p = Puzzle::new(w, h, clues).unwrap();
            let answers: Vec<_> = (0..1usize << n)
                .map(|bits| (0..n).map(|i| bits & (1 << i) != 0).collect::<Vec<_>>())
                .filter(|b| check_solution(&p, b).is_ok())
                .collect();
            let count = count_solutions(&p, 2, 1000);
            assert!(!count.exhausted);
            assert_eq!(count.solutions, answers.len().min(2), "{p:?}");
            let s = solve(&p, &Limits::default());
            for a in &answers {
                verify(&p, &s, a);
            }
            if answers.len() == 1 && s.state == State::Solved {
                assert_eq!(
                    s.black,
                    answers[0].iter().copied().map(Some).collect::<Vec<_>>()
                );
            }
        }
    }
}

// Our generated puzzles with numbers removed while the answer stays unique.
// They need the combination techniques or trials.
#[test]
fn own_hard_puzzles() {
    let mut tiers = [0; 9];
    let mut read_users = [0; 2];
    let mut split_trials = 0;
    for line in include_str!("../../testdata/own-hard.tsv").lines() {
        let mut columns = line.split('\t');
        let (id, url, expected) = (
            columns.next().unwrap(),
            columns.next().unwrap(),
            columns.next().unwrap(),
        );
        let puzzle = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&puzzle), url);
        let count = count_solutions(&puzzle, 2, 5_000_000);
        assert!(!count.exhausted, "{id}");
        assert_eq!(count.solutions, 1, "{id}");
        let answer = count.first.unwrap();
        assert_eq!(
            answer
                .iter()
                .map(|&b| if b { '1' } else { '0' })
                .collect::<String>(),
            expected,
            "{id}"
        );
        let extra = nurimisaki_kit::patterns::solve(&puzzle, &Limits::default());
        assert_eq!(extra.state, State::Solved, "{id}");
        verify(&puzzle, &extra, &answer);
        let s = solve(&puzzle, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        assert!(s.tier >= 3, "{id}");
        verify(&puzzle, &s, &answer);
        assert_eq!(s, solve(&puzzle, &Limits::default()));
        let extended = solve(&puzzle, &Limits::extended());
        assert_eq!(extended.state, State::Solved);
        verify(&puzzle, &extended, &answer);
        assert_eq!(extended, solve(&puzzle, &Limits::extended()));
        tiers[usize::from(s.tier)] += 1;
        split_trials += s
            .steps
            .iter()
            .filter(|step| step.technique == "trial" && step.end == Some(End::Split))
            .count();
        read_users[0] += usize::from(s.steps.iter().any(|step| step.tier == 4));
        read_users[1] += usize::from(s.steps.iter().any(|step| step.technique == "short_read"));
        let no_trial = Limits {
            trial_work: 0,
            ..Limits::default()
        };
        let s = solve(&puzzle, &no_trial);
        assert!(s.tier <= 5 && s.work == 0);
        verify(&puzzle, &s, &answer);
    }
    assert!(tiers[5] > 0 && tiers[6] > 0, "{tiers:?}");
    assert!(split_trials > 0);
    assert!(read_users.iter().all(|&n| n > 0), "{read_users:?}");
}

#[test]
#[ignore = "private corpus, use tools/measure.py for parallel verification"]
fn corpus_soundness() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/corpus.tsv");
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => panic!("{e}"),
    };
    for line in text.lines() {
        let p = puzzlink::parse(line.rsplit('\t').next().unwrap()).unwrap();
        let c = count_solutions(&p, 2, 5_000_000);
        if !c.exhausted && c.solutions == 1 {
            verify(
                &p,
                &solve(&p, &Limits::default()),
                c.first.as_ref().unwrap(),
            );
        }
    }
}

#[test]
fn genuine_nested_trial() {
    // An original small board with unnumbered circles, found by a random
    // search of our own. It has more than one answer, so the solver stops
    // after the moves that every answer shares.
    let p = puzzlink::parse("nurimisaki/6/6/h.m.q.n.g.h").unwrap();
    let s = solve(&p, &Limits::default());
    let nested = s.steps.iter().find(|s| s.tier == 7).unwrap();
    assert_eq!(nested.assumed, vec![(0, true)]);
    assert_eq!(nested.black, vec![3]);
    assert!(nested.white.is_empty());
    assert_eq!(nested.depth, Some(2));
    assert_eq!(s, solve(&p, &Limits::default()));
    assert_eq!(s.state, State::Stuck);
    let limits = Limits {
        max_tier: 7,
        trial_work: 1000,
        total_work: 1200,
        ..Limits::default()
    };
    let bounded = solve(&p, &limits);
    assert!(bounded.work <= limits.total_work);
    assert!(bounded
        .steps
        .iter()
        .all(|step| step.work <= limits.trial_work));
}

// Replay only the dependencies shown by the read. Unrelated fixed cells are
// deliberately hidden, so a contradiction cannot rely on an omitted parent.
fn verify_read(p: &Puzzle, cells: &[Option<bool>], step: &nurimisaki_kit::Step) {
    use nurimisaki_kit::Clue;
    let rounds = step.rounds.unwrap_or(0);
    assert!(rounds <= 3);
    if step.pivot.is_none() {
        assert_eq!(step.assumed.len(), 1);
        let (i, assumed) = step.assumed[0];
        assert_eq!(step.black.len() + step.white.len(), 1);
        assert_eq!(if assumed { &step.white } else { &step.black }, &[i]);
    }
    let mut replay: Vec<_> = cells
        .iter()
        .enumerate()
        .map(|(j, &c)| {
            if step.tier == 6 || step.focus.contains(&j) || p.clues()[j] != Clue::None {
                c
            } else {
                None
            }
        })
        .collect();
    for &(i, assumed) in &step.assumed {
        assert_eq!(cells[i], None);
        assert!(step.focus.contains(&i));
        assert_eq!(replay[i], None);
        replay[i] = Some(assumed);
    }
    for &(j, color) in &step.chain {
        assert!(step.focus.contains(&j) || step.tier == 6);
        assert_eq!(replay[j], None);
        assert_eq!(cells[j], None);
        replay[j] = Some(color);
    }
    let neighbour = |i: usize, dir| {
        let (x, y) = (i % p.w(), i / p.w());
        match dir {
            0 if y > 0 => Some(i - p.w()),
            1 if x + 1 < p.w() => Some(i + 1),
            2 if y + 1 < p.h() => Some(i + p.w()),
            3 if x > 0 => Some(i - 1),
            _ => None,
        }
    };
    if let Some(pivot) = step.pivot {
        assert_eq!(step.assumed.len(), 2);
        assert!(step.focus.contains(&pivot));
        assert_ne!(p.clues()[pivot], Clue::None);
        let near: Vec<_> = (0..4).filter_map(|d| neighbour(pivot, d)).collect();
        assert!(near.iter().all(|&j| cells[j] != Some(false)));
        for &(i, color) in &step.assumed {
            assert!(near.contains(&i) && color);
        }
        let mut expected: Vec<_> = near
            .into_iter()
            .filter(|&i| cells[i].is_none() && !step.assumed.contains(&(i, true)))
            .collect();
        expected.sort_unstable();
        assert_eq!(step.black, expected);
        assert!(step.white.is_empty());
    }
    let mut dead_end = false;
    let mut sight = false;
    let mut black_square = false;
    let mut white_square = false;
    for &j in &step.focus {
        let near: Vec<_> = (0..4).filter_map(|d| neighbour(j, d)).collect();
        if replay[j] == Some(false) && near.iter().all(|k| step.focus.contains(k)) {
            let white = near.iter().filter(|&&k| replay[k] == Some(false)).count();
            let possible = near.iter().filter(|&&k| replay[k] != Some(true)).count();
            if p.clues()[j] == Clue::None {
                dead_end |= possible == 1 && white == 1
                    || possible < 2
                        && (p.clues().iter().any(|&c| c != Clue::None)
                            || replay
                                .iter()
                                .enumerate()
                                .any(|(k, &c)| k != j && c == Some(false)));
            } else {
                let length = match p.clues()[j] {
                    Clue::Number(n) => usize::from(n),
                    _ => 2,
                };
                let viable = length >= 2
                    && (0..4).any(|d| {
                        if (0..4)
                            .filter(|&e| e != d)
                            .filter_map(|e| neighbour(j, e))
                            .any(|k| replay[k] == Some(false))
                        {
                            return false;
                        }
                        let mut end = j;
                        for distance in 1..length {
                            let Some(next) = neighbour(end, d) else {
                                return false;
                            };
                            end = next;
                            if replay[end] == Some(true)
                                || distance < length - 1 && p.clues()[end] != Clue::None
                            {
                                return false;
                            }
                        }
                        if matches!(p.clues()[j], Clue::Number(_)) {
                            if matches!(p.clues()[end], Clue::Number(n) if usize::from(n) != length)
                            {
                                return false;
                            }
                            if neighbour(end, d).is_some_and(|k| replay[k] == Some(false)) {
                                return false;
                            }
                        }
                        true
                    });
                sight |= white > 1 || possible == 0 || !viable;
            }
        }
        if j % p.w() + 1 < p.w() && j / p.w() + 1 < p.h() {
            let block = [j, j + 1, j + p.w(), j + p.w() + 1];
            if block.iter().all(|&k| step.focus.contains(&k)) {
                black_square |= block.iter().all(|&k| replay[k] == Some(true));
                white_square |= block.iter().all(|&k| replay[k] == Some(false));
            }
        }
    }
    assert!(
        match step.technique {
            "blockade" => rounds == 1 && step.end == Some(End::DeadEnd),
            "cup" => rounds == 1 && step.end == Some(End::BlackSquare),
            "hollow" => rounds == 1 && step.end == Some(End::WhiteSquare),
            "cape_hit" => rounds == 1 && step.end == Some(End::Cape),
            "cape_pair" => rounds == 1 && step.pivot.is_some(),
            "short_read" => rounds >= 2,
            "trial" => step.depth == Some(1),
            _ => false,
        },
        "{step:?}"
    );
    assert!(
        match step.end.unwrap() {
            End::BlackSquare => black_square,
            End::WhiteSquare => white_square,
            End::DeadEnd => dead_end,
            End::Cape => sight,
            End::NoBlack => replay.iter().all(|&c| c == Some(false)),
            End::Split => {
                // A cape is a dead end, so the white area may also be split when
                // its cells can only meet through a circle.
                let split = |capes_block: bool| {
                    let wall = |i: usize| {
                        replay[i] == Some(true) || capes_block && p.clues()[i] != Clue::None
                    };
                    let Some(root) = (0..p.len()).find(|&i| replay[i] == Some(false) && !wall(i))
                    else {
                        return false;
                    };
                    let mut seen = vec![false; p.len()];
                    let mut stack = vec![root];
                    seen[root] = true;
                    while let Some(i) = stack.pop() {
                        for j in (0..4).filter_map(|d| neighbour(i, d)) {
                            if !seen[j] && !wall(j) {
                                seen[j] = true;
                                stack.push(j);
                            }
                        }
                    }
                    (0..p.len()).any(|i| {
                        if replay[i] != Some(false) {
                            false
                        } else if wall(i) {
                            !(0..4).filter_map(|d| neighbour(i, d)).any(|j| {
                                replay[j] != Some(true) && (seen[j] || p.clues()[j] != Clue::None)
                            })
                        } else {
                            !seen[i]
                        }
                    })
                };
                split(false) || split(true)
            }
        },
        "{step:?}"
    );
}

fn expect_read(url: &str, expected: nurimisaki_kit::Step) {
    let p = puzzlink::parse(url).unwrap();
    assert_eq!(expect_step(&p, expected), State::Solved);
}

fn expect_original_read(
    size: usize,
    clues: &[(usize, nurimisaki_kit::Clue)],
    expected: nurimisaki_kit::Step,
) {
    let mut board = vec![nurimisaki_kit::Clue::None; size * size];
    for &(i, clue) in clues {
        board[i] = clue;
    }
    let p = Puzzle::new(size, size, board).unwrap();
    expect_step(&p, expected);
}

fn expect_step(p: &Puzzle, expected: nurimisaki_kit::Step) -> State {
    let limits = Limits {
        max_tier: 5,
        ..Limits::default()
    };
    let solved = solve(p, &limits);
    let count = count_solutions(p, 2, 5_000_000);
    verify(p, &solved, count.first.as_ref().unwrap());
    let actual = solved
        .steps
        .iter()
        .find(|step| step.technique == expected.technique && step.rounds == expected.rounds)
        .unwrap();
    assert_eq!(actual, &expected);
    assert_eq!(solved, solve(p, &limits));
    let counts = nurimisaki_kit::summary(p, &solved);
    assert_eq!(counts.technique_counts.len(), 22);
    assert_eq!(
        counts.pair_reads,
        solved.steps.iter().filter(|s| s.pivot.is_some()).count()
    );
    for round in 1..=3 {
        assert_eq!(
            counts.read_rounds[round - 1],
            solved
                .steps
                .iter()
                .filter(|s| s.rounds == Some(round as u8))
                .count()
        );
    }
    solved.state
}

#[test]
fn read_dead_end() {
    expect_read(
        "nurimisaki/5/5/gggg3gggggggg.g4ggggggggg",
        nurimisaki_kit::Step {
            technique: "blockade",
            tier: 4,
            black: vec![19],
            white: vec![],
            assumed: vec![(19, false)],
            pivot: None,
            end: Some(End::DeadEnd),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(0, false), (1, true)],
            focus: vec![0, 1, 4, 5, 15, 19],
            work: 0,
        },
    );
}

#[test]
fn read_square() {
    expect_read(
        "nurimisaki/5/5/gggg5ggggggggggggggggg2gg",
        nurimisaki_kit::Step {
            technique: "cup",
            tier: 4,
            black: vec![],
            white: vec![16],
            assumed: vec![(16, true)],
            pivot: None,
            end: Some(End::BlackSquare),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(15, true), (21, true)],
            focus: vec![15, 16, 20, 21],
            work: 0,
        },
    );
}

#[test]
fn read_sight() {
    expect_read(
        "nurimisaki/5/5/gggg5ggggggggggggggggg2gg",
        nurimisaki_kit::Step {
            technique: "cape_hit",
            tier: 4,
            black: vec![20],
            white: vec![],
            assumed: vec![(20, false)],
            pivot: None,
            end: Some(End::Cape),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(21, false)],
            focus: vec![17, 20, 21, 22, 23],
            work: 0,
        },
    );
}

#[test]
fn read_two_rounds() {
    expect_read(
        "nurimisaki/5/5/4gggggggg3ggggggggggggggg",
        nurimisaki_kit::Step {
            technique: "short_read",
            tier: 5,
            black: vec![3],
            white: vec![],
            assumed: vec![(3, false)],
            pivot: None,
            end: Some(End::Cape),
            depth: None,
            cases: None,
            rounds: Some(2),
            chain: vec![(2, false), (8, false), (7, true)],
            focus: vec![2, 3, 4, 7, 8, 9, 14],
            work: 0,
        },
    );
}

#[test]
fn read_three_rounds() {
    expect_read(
        "nurimisaki/5/5/gg3g.gggggggg2gggggg5gggg",
        nurimisaki_kit::Step {
            technique: "short_read",
            tier: 5,
            black: vec![],
            white: vec![5],
            assumed: vec![(5, true)],
            pivot: None,
            end: Some(End::BlackSquare),
            depth: None,
            cases: None,
            rounds: Some(3),
            chain: vec![(0, true), (1, true), (6, true)],
            focus: vec![0, 1, 2, 5, 6, 7],
            work: 0,
        },
    );
}

#[test]
fn read_hollow() {
    use nurimisaki_kit::Clue::{Number, Unknown};
    expect_original_read(
        5,
        &[(7, Number(3)), (9, Unknown)],
        nurimisaki_kit::Step {
            technique: "hollow",
            tier: 4,
            black: vec![3],
            white: vec![],
            assumed: vec![(3, false)],
            end: Some(End::WhiteSquare),
            pivot: None,
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(4, false), (8, false)],
            focus: vec![2, 3, 4, 8, 9],
            work: 0,
        },
    );
}

#[test]
fn cape_pair_adjacent() {
    use nurimisaki_kit::Clue::{Number, Unknown};
    expect_original_read(
        7,
        &[(9, Unknown), (13, Number(4))],
        nurimisaki_kit::Step {
            technique: "cape_pair",
            tier: 4,
            black: vec![8, 16],
            white: vec![],
            assumed: vec![(2, true), (10, true)],
            end: Some(End::DeadEnd),
            pivot: Some(9),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(3, true), (4, false)],
            focus: vec![2, 3, 4, 5, 9, 10, 11, 12],
            work: 0,
        },
    );
}

#[test]
fn cape_pair_opposite() {
    use nurimisaki_kit::Clue::{Number, Unknown};
    expect_original_read(
        7,
        &[
            (1, Number(3)),
            (10, Unknown),
            (12, Unknown),
            (14, Number(4)),
            (32, Unknown),
        ],
        nurimisaki_kit::Step {
            technique: "cape_pair",
            tier: 4,
            black: vec![9, 11],
            white: vec![],
            assumed: vec![(3, true), (17, true)],
            end: Some(End::Cape),
            pivot: Some(10),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(15, false), (21, false)],
            focus: vec![1, 3, 7, 10, 14, 15, 17, 21],
            work: 0,
        },
    );
}

#[test]
fn cape_pair_at_edge() {
    use nurimisaki_kit::Clue::{Number, Unknown};
    expect_original_read(
        7,
        &[(5, Unknown), (17, Number(4)), (32, Unknown), (45, Unknown)],
        nurimisaki_kit::Step {
            technique: "cape_pair",
            tier: 4,
            black: vec![6],
            white: vec![],
            assumed: vec![(12, true), (4, true)],
            end: Some(End::BlackSquare),
            pivot: Some(5),
            depth: None,
            cases: None,
            rounds: Some(1),
            chain: vec![(3, true), (11, true)],
            focus: vec![3, 4, 5, 10, 11, 12],
            work: 0,
        },
    );
}

#[test]
fn cape_pair_short_read() {
    use nurimisaki_kit::Clue::{Number, Unknown};
    expect_original_read(
        5,
        &[(4, Number(4)), (13, Unknown), (15, Unknown)],
        nurimisaki_kit::Step {
            technique: "short_read",
            tier: 5,
            black: vec![8, 12],
            white: vec![],
            assumed: vec![(14, true), (18, true)],
            end: Some(End::BlackSquare),
            pivot: Some(13),
            depth: None,
            cases: None,
            rounds: Some(3),
            chain: vec![(19, true), (24, true), (23, true)],
            focus: vec![13, 14, 18, 19, 23, 24],
            work: 0,
        },
    );
}

#[test]
fn technique_order_and_read_json() {
    let info = nurimisaki_kit::techniques();
    let expected = [
        ("cape_exit", 1),
        ("square", 1),
        ("not_cape", 1),
        ("sight", 1),
        ("black_exists", 1),
        ("sight_cases", 2),
        ("run_end", 2),
        ("closed_area", 3),
        ("white_cut", 3),
        ("area_square", 3),
        ("blockade", 4),
        ("cup", 4),
        ("hollow", 4),
        ("cape_hit", 4),
        ("cape_pair", 4),
        ("short_read", 5),
        ("sight_overlap", 5),
        ("sight_chain", 5),
        ("local_cases", 5),
        ("trial", 6),
        ("nested_trial", 7),
        ("case_split", 8),
    ];
    assert_eq!(
        info.iter().map(|t| (t.id, t.tier)).collect::<Vec<_>>(),
        expected
    );
    for (end, name) in [
        (End::BlackSquare, "black_square"),
        (End::WhiteSquare, "white_square"),
        (End::DeadEnd, "dead_end"),
        (End::Cape, "cape"),
        (End::Split, "split"),
        (End::NoBlack, "no_black"),
    ] {
        assert_eq!(serde_json::to_value(end).unwrap(), name);
    }
    let p = Puzzle::new(
        7,
        7,
        (0..49)
            .map(|i| match i {
                9 => nurimisaki_kit::Clue::Unknown,
                13 => nurimisaki_kit::Clue::Number(4),
                _ => nurimisaki_kit::Clue::None,
            })
            .collect(),
    )
    .unwrap();
    let solved = solve(
        &p,
        &Limits {
            max_tier: 4,
            ..Limits::default()
        },
    );
    let basic = serde_json::to_value(solved.steps.first().unwrap()).unwrap();
    assert_eq!(basic["assumed"], serde_json::json!([]));
    assert!(basic["end"].is_null() && basic["pivot"].is_null());
    let pair = solved
        .steps
        .iter()
        .find(|s| s.technique == "cape_pair")
        .unwrap();
    let json = serde_json::to_value(pair).unwrap();
    assert_eq!(json["assumed"], serde_json::json!([[2, true], [10, true]]));
    assert_eq!(json["end"], "dead_end");
    assert_eq!(json["pivot"], 9);
}

#[test]
fn extra_patterns_keep_default_ids_and_obey_tier_limits() {
    use nurimisaki_kit::{patterns, techniques};
    let info = patterns::techniques();
    assert!(techniques()
        .iter()
        .map(|t| (t.id, t.tier))
        .eq(info[..22].iter().map(|t| (t.id, t.tier))));
    let extra: Vec<_> = info[22..].iter().map(|t| (t.id, t.tier)).collect();
    assert_eq!(
        extra,
        [
            ("hole_two", 1),
            ("white_bend", 1),
            ("double_hit", 1),
            ("unavoidable_hit", 1),
            ("number_wall", 2),
            ("number_diagonal", 2),
            ("three_turn", 2),
            ("three_square", 2),
            ("three_partial", 2),
            ("corner_capes", 2),
            ("corner_inset", 2),
            ("corner_pair", 2),
            ("corner_wall", 2),
            ("corner_near", 2),
            ("corner_diagonal", 2)
        ]
    );
    let mut clues = vec![nurimisaki_kit::Clue::None; 81];
    clues[22] = nurimisaki_kit::Clue::Number(3);
    let p = Puzzle::new(9, 9, clues).unwrap();
    for max_tier in [1, 2] {
        let result = patterns::solve(
            &p,
            &Limits {
                max_tier,
                ..Limits::default()
            },
        );
        assert!(result.steps.iter().all(|s| s.tier <= max_tier));
        assert_eq!(
            result.steps.iter().any(|s| s.technique == "number_wall"),
            max_tier == 2
        );
        assert_eq!(
            patterns::summary(&p, &result).technique_counts.len(),
            info.len()
        );
    }
}

// 標準の summary に追加の手筋を含む手順を渡すと、その手順が収まる最短の一覧の幅になる。
#[test]
fn plain_summary_widens_to_the_matching_technique_list() {
    use nurimisaki_kit::{gates, patterns, summary, techniques};
    let mut clues = vec![nurimisaki_kit::Clue::None; 81];
    clues[22] = nurimisaki_kit::Clue::Number(3);
    let p = Puzzle::new(9, 9, clues).unwrap();
    let limits = Limits {
        max_tier: 2,
        ..Limits::default()
    };
    let plain = nurimisaki_kit::solve(&p, &limits);
    assert_eq!(
        summary(&p, &plain).technique_counts.len(),
        techniques().len()
    );
    let local = patterns::solve(&p, &limits);
    assert!(local.steps.iter().any(|s| s.technique == "number_wall"));
    let wide = summary(&p, &local);
    assert_eq!(wide.technique_counts.len(), patterns::techniques().len());
    assert_eq!(
        wide.technique_counts,
        patterns::summary(&p, &local).technique_counts
    );
    assert_eq!(
        wide.technique_cells,
        patterns::summary(&p, &local).technique_cells
    );
    // ゲートを使った手順は gates::techniques() の幅、経路検査まで使えば deep_techniques() の幅。
    let p = puzzlink::parse("nurimisaki/6/6/m.g.q.s.").unwrap();
    let gated = gates::solve(
        &p,
        &Limits {
            max_tier: 5,
            ..Limits::default()
        },
        false,
    );
    assert!(gated.steps.iter().any(|s| s.technique == "diagonal_gate"));
    let wide = summary(&p, &gated);
    assert_eq!(wide.technique_counts.len(), gates::techniques().len());
    assert_eq!(
        wide.technique_counts,
        gates::summary(&p, &gated).technique_counts
    );
    let mut clues = vec![nurimisaki_kit::Clue::None; 49];
    for i in [10, 20, 21, 23, 38, 40, 43, 46] {
        clues[i] = nurimisaki_kit::Clue::Unknown;
    }
    let p = Puzzle::new(7, 7, clues).unwrap();
    let limits = Limits {
        trial_work: 1,
        ..Limits::default()
    };
    let (deep, _) = gates::solve_with_work(&p, &limits, false, 400_000);
    assert!(deep.steps.iter().any(|s| s.technique == "gate_route"));
    assert_eq!(
        summary(&p, &deep).technique_counts,
        gates::deep_summary(&p, &deep).technique_counts
    );
}
