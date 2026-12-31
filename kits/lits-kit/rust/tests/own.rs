use lits_kit::{check_solution, count_solutions, puzzlink, solve, Limits, Puzzle, State};
#[test]
fn own() {
    let known: std::collections::HashMap<_, _> = include_str!("../../testdata/own-answers.tsv")
        .lines()
        .map(|l| l.split_once('\t').unwrap())
        .collect();
    for line in include_str!("../../testdata/own.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::parse(&puzzlink::to_puzzlink(&p)).unwrap(), p);
        assert_eq!(
            puzzlink::to_puzzlink(&p).split('?').next_back().unwrap(),
            url.split('?').next_back().unwrap()
        );
        let count = count_solutions(&p, 2, 5_000_000);
        assert_eq!(count.solutions, 1, "{id}");
        assert!(!count.exhausted);
        let a = count.first.unwrap();
        assert!(check_solution(&p, &a).is_ok());
        if let Some(expected) = known.get(id) {
            assert_eq!(
                a.iter()
                    .map(|&b| if b { '1' } else { '0' })
                    .collect::<String>(),
                *expected
            );
        }
        let s = solve(&p, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        assert_eq!(s.black, a.iter().copied().map(Some).collect::<Vec<_>>());
        for step in &s.steps {
            assert!(!step.black.is_empty() || !step.white.is_empty());
            assert!(step.black.iter().all(|&i| a[i]));
            assert!(step.white.iter().all(|&i| !a[i]));
        }
        assert_eq!(s, solve(&p, &Limits::default()));
        let no = solve(
            &p,
            &Limits {
                trial_work: 0,
                ..Limits::default()
            },
        );
        assert!(no.tier <= 5);
    }
}
#[test]
fn url() {
    for s in [
        "foo/1/1/",
        "lits/0/1/",
        "lits/a/1/",
        "lits/d/1/1/",
        "lits/v:1/1/",
        "lits/2/2/z",
    ] {
        assert!(puzzlink::parse(s).is_err());
    }
    let p = puzzlink::parse("lits/4/1/").unwrap();
    assert_eq!(
        p,
        puzzlink::parse("https://puzz.link/p?lits/4/1/0/ text").unwrap()
    );
    assert_eq!(p, puzzlink::parse("lits/4/1/0 more?").unwrap());
}
#[test]
fn search() {
    let p = puzzlink::parse("lits/5/1/0").unwrap();
    assert_eq!(count_solutions(&p, 2, 100).solutions, 2);
    assert!(count_solutions(&p, 2, 0).exhausted);
    let limited = count_solutions(&p, 2, 1);
    assert!(limited.exhausted);
    assert_eq!(limited.nodes, 1);
    let p = puzzlink::parse("lits/3/1/0").unwrap();
    assert_eq!(count_solutions(&p, 2, 100).solutions, 0);
}

#[test]
fn basic_rules() {
    let p = puzzlink::parse("lits/5/1/0").unwrap();
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Stuck);
    assert_eq!(s.steps[0].technique, "room_common");
    assert_eq!(s.steps[0].black, vec![1, 2, 3]);
    let p = puzzlink::parse("lits/4/1/0").unwrap();
    let s = solve(&p, &Limits::default());
    assert_eq!(s.steps[0].technique, "room_exact");
    assert_eq!(s.tier, 1);
    assert!(check_solution(&p, &[true; 4]).is_ok());
    let p = puzzlink::parse("lits/2/2/00").unwrap();
    assert!(check_solution(&p, &[true; 4]).is_err());
    let p = puzzlink::parse("lits/8/1/200").unwrap();
    assert!(check_solution(&p, &[true; 8]).is_err());
}

#[test]
fn own_extra_techniques() {
    let mut tiers = [0; 8];
    let mut total = 0;
    for line in include_str!("../../testdata/own-extra.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::parse(&puzzlink::to_puzzlink(&p)).unwrap(), p);
        assert_eq!(
            puzzlink::to_puzzlink(&p).split('?').next_back().unwrap(),
            url.split('?').next_back().unwrap()
        );
        let count = count_solutions(&p, 2, 5_000_000);
        assert!(!count.exhausted && count.solutions == 1, "{id}");
        let answer = count.first.unwrap();
        let result = solve(&p, &Limits::default());
        assert_eq!(result.state, State::Solved, "{id}");
        assert!(check_solution(&p, &answer).is_ok());
        assert_eq!(
            result.black,
            answer.iter().copied().map(Some).collect::<Vec<_>>()
        );
        for step in &result.steps {
            assert!(!step.black.is_empty() || !step.white.is_empty());
            assert!(step.black.iter().all(|&i| answer[i]));
            assert!(step.white.iter().all(|&i| !answer[i]));
        }
        assert_eq!(result, solve(&p, &Limits::default()));
        assert!(
            solve(
                &p,
                &Limits {
                    trial_work: 0,
                    ..Limits::default()
                }
            )
            .tier
                <= 5
        );
        tiers[result.tier as usize] += 1;
        total += 1;
    }
    assert!(total >= 40);
    assert!(tiers[2..=7].iter().all(|&n| n > 0), "{tiers:?}");
}

#[test]
fn nested_trial_deduction() {
    // Self-made variant of an own.tsv puzzle, with multiple solutions.
    let p = puzzlink::parse("lits/8/8/37aqai4742c0aq0m07sgtpng").unwrap();
    let count = count_solutions(&p, 2, 100_000);
    assert_eq!(count.solutions, 2);
    let result = solve(&p, &Limits::default());
    assert_eq!(result.state, State::Stuck);
    assert!(result
        .steps
        .iter()
        .all(|step| !step.black.is_empty() || !step.white.is_empty()));
}

#[test]
fn internal_border_separates_tetromino() {
    let p = puzzlink::parse("lits/3/2/g0").unwrap();
    assert_eq!(p.rooms().len(), 1);
    assert!(check_solution(&p, &[true, true, true, true, false, false]).is_err());
    // The original border remains in the serialized URL.
    assert_eq!(puzzlink::to_puzzlink(&p), "https://puzz.link/p?lits/3/2/g0");
}

#[test]
fn no_limits() {
    // Without limits the own boards get the same answer.
    for line in include_str!("../../testdata/own.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        let more = solve(&p, &Limits::unlimited());
        assert_eq!(more.state, State::Solved, "{id}");
        assert_eq!(more.black, solve(&p, &Limits::default()).black, "{id}");
    }
    // Several answers: it still stops.
    let p = puzzlink::parse("lits/8/8/37aqai4742c0aq0m07sgtpng").unwrap();
    assert_eq!(solve(&p, &Limits::unlimited()).state, State::Stuck);
}

#[test]
fn large_board_is_attempted() {
    // One room of 904 cells: nothing can be decided, but the solver looks.
    let p = puzzlink::parse("lits/226/4/").unwrap();
    assert_eq!(p.len(), 904);
    assert_eq!(p.rooms().len(), 1);
    let s = solve(&p, &Limits::default());
    assert_eq!(s.state, State::Stuck);
    assert!(s.work > 0);
}

#[test]
fn narrow_board_keeps_the_piece_across_the_row_end() {
    // Two columns: the S piece on cells 1, 2, 3, 4 runs over the end of a row and is no 2x2 block.
    // The board has that answer and one more, so no technique may finish it.
    let p = puzzlink::parse("lits/2/4/0j0").unwrap();
    for answer in [[1, 2, 3, 4], [2, 4, 5, 7]] {
        let black: Vec<bool> = (0..8).map(|i| answer.contains(&i)).collect();
        assert!(check_solution(&p, &black).is_ok(), "{answer:?}");
    }
    assert_eq!(count_solutions(&p, 2, 100_000).solutions, 2);
    for limits in [Limits::default(), Limits::unlimited()] {
        assert_ne!(solve(&p, &limits).state, State::Solved);
    }
}

#[test]
fn small_boards_finish_only_with_one_answer() {
    // Every way to draw the borders of a small board: a finished board means exactly one answer,
    // and a contradiction means none. Narrow boards are where pieces wrap around a row end.
    let (mut finished, mut several) = (0, 0);
    for (w, h) in [(2, 3), (2, 4), (2, 5), (3, 3), (4, 2), (5, 2)] {
        let (v, hz) = ((w - 1) * h, w * (h - 1));
        for bits in 0u32..1 << (v + hz) {
            let vertical = (0..v).map(|i| bits >> i & 1 == 1).collect();
            let horizontal = (0..hz).map(|i| bits >> (v + i) & 1 == 1).collect();
            let Some(p) = Puzzle::new(w, h, vertical, horizontal) else {
                continue;
            };
            let count = count_solutions(&p, 2, 10_000_000);
            assert!(!count.exhausted, "{w}x{h} {bits}");
            let solved = solve(&p, &Limits::unlimited());
            match solved.state {
                State::Solved => {
                    assert_eq!(count.solutions, 1, "{w}x{h} {bits}");
                    let black: Vec<bool> = solved.black.iter().map(|c| *c == Some(true)).collect();
                    assert_eq!(Some(black), count.first, "{w}x{h} {bits}");
                    finished += 1;
                }
                State::Broken => assert_eq!(count.solutions, 0, "{w}x{h} {bits}"),
                State::Stuck => {}
            }
            several += usize::from(count.solutions == 2);
        }
    }
    // Few boards this small have one answer; most have several or none.
    assert!(finished >= 1 && several > 1000, "{finished} {several}");
}
