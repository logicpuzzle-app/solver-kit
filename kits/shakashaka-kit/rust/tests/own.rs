use shakashaka_kit::*;
#[test]
fn own() {
    let answers: std::collections::HashMap<_, _> = include_str!("../../testdata/own-answers.tsv")
        .lines()
        .map(|l| l.split_once('\t').unwrap())
        .collect();
    let mut extra_tiers = [0; 8];
    for line in include_str!("../../testdata/own.tsv")
        .lines()
        .chain(include_str!("../../testdata/own-extra.tsv").lines())
    {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&p), url);
        let c = count_solutions(&p, 2, 5_000_000);
        assert_eq!(c.solutions, 1);
        assert!(!c.exhausted);
        let a = c.first.unwrap();
        check_solution(&p, &a).unwrap();
        if let Some(expected) = answers.get(id) {
            assert_eq!(
                a.iter().map(|&v| (b'0' + v) as char).collect::<String>(),
                *expected,
                "{id}"
            );
        }
        let s = solve(&p, &Limits::default());
        assert_eq!(s.state, State::Solved, "{id}");
        if id.starts_with("extra-") {
            extra_tiers[s.tier as usize] += 1;
        }
        assert_eq!(s, solve(&p, &Limits::default()));
        assert!(s.steps.len() <= summary(&p, &s).white);
        let mut replay = s.initial_cells.clone();
        let mut checked_initial_tier1 = false;
        for step in &s.steps {
            if step.tier > 1 && !checked_initial_tier1 {
                let marked = replay
                    .iter()
                    .zip(p.clues())
                    .filter(|(m, clue)| {
                        **clue == Clue::None && (m.count_ones() == 1 || **m & 1 == 0)
                    })
                    .count();
                assert_eq!(s.initial_tier1, marked);
                checked_initial_tier1 = true;
            }
            assert!(
                !step.white.is_empty() || !step.triangles.is_empty() || !step.shaded.is_empty()
            );
            assert!(step.white.iter().all(|&i| a[i] == 0));
            assert!(step.triangles.iter().all(|&(i, v)| a[i] == v));
            assert!(step.shaded.iter().all(|&i| a[i] != 0));
            assert!(step.narrowed.iter().all(|&(i, m)| m & (1 << a[i]) != 0));
            for &i in &step.white {
                replay[i] = 1;
            }
            for &(i, v) in &step.triangles {
                replay[i] = 1 << v;
            }
            for &i in &step.shaded {
                replay[i] &= 30;
            }
            for &(i, m) in &step.narrowed {
                replay[i] = m;
            }
        }
        if !checked_initial_tier1 {
            assert_eq!(s.initial_tier1, summary(&p, &s).white);
        }
        assert_eq!(replay, s.cells);
        assert!(s.cells.iter().zip(a).all(|(&m, v)| m == 1 << v));
    }
    assert!(
        extra_tiers[2..=6].iter().sum::<usize>() >= 30,
        "{extra_tiers:?}"
    );
    assert_eq!(extra_tiers[0..2].iter().sum::<usize>(), 0);
    assert!(extra_tiers[2..=6].iter().all(|&n| n > 0), "{extra_tiers:?}");
}
#[test]
fn url() {
    assert_eq!(
        puzzlink::parse("https://puzz.link/p?shakashaka/2/2/j extra").unwrap(),
        puzzlink::parse("shakashaka/2/2/").unwrap()
    );
    for bad in [
        "akari/2/2/",
        "shakashaka/v:/2/2/",
        "shakashaka/0/2/",
        "shakashaka/2/x/",
        "shakashaka/2/2/z",
        "shakashaka/2/2/f",
    ] {
        assert!(puzzlink::parse(bad).is_err());
    }
}
#[test]
fn count_bounds() {
    let p = puzzlink::parse("shakashaka/1/1/g").unwrap();
    assert_eq!(count_solutions(&p, 2, 100).solutions, 0);
    assert!(count_solutions(&p, 2, 0).exhausted);
    let p = puzzlink::parse("shakashaka/4/4/").unwrap();
    assert_eq!(count_solutions(&p, 2, 1000).solutions, 2);
}
#[test]
fn pzpr_diagonal_boundary() {
    // Three unit diamonds joined in an L. At the reflex corner two
    // triangles share a blocked side but belong to the same white area.
    let p = Puzzle::new(
        4,
        3,
        vec![
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::None,
            Clue::Unknown,
            Clue::None,
            Clue::None,
            Clue::Unknown,
        ],
    )
    .unwrap();
    let a = [1, 2, 1, 2, 4, 0, 0, 3, 0, 4, 3, 0];
    assert_eq!(check_solution(&p, &a), Err(RuleError::Rectangle));
}

#[test]
fn human_techniques() {
    let p = puzzlink::parse("shakashaka/6/6/gg1gg.gggg.0ggggggg.ggggggg21ggggg.0").unwrap();
    let s = solve(&p, &Limits::default());
    assert!(s
        .steps
        .iter()
        .any(|s| s.technique == "zero" && s.white.contains(&17)));
    for step in s
        .steps
        .iter()
        .filter(|s| matches!(s.technique, "corner_read" | "short_read"))
    {
        assert!((1..=3).contains(&step.rounds));
        assert!(!step.assumed.is_empty());
        assert!(!step.focus.is_empty());
    }
}

#[test]
fn no_trial_and_work_cap() {
    let p = puzzlink::parse("shakashaka/6/6/ggg1ggggg2ggg22gggggggggggg2ggg1g0g1").unwrap();
    let s = solve(
        &p,
        &Limits {
            trial_work: 0,
            ..Default::default()
        },
    );
    assert!(s.steps.iter().all(|s| s.tier <= 5));
    let s = solve(
        &p,
        &Limits {
            total_work: 10,
            ..Default::default()
        },
    );
    assert!(s.work <= 10);
    assert_eq!(s.state, State::Stuck);
}

#[test]
fn no_limits() {
    // Without limits the own boards get the same answer.
    for line in include_str!("../../testdata/own.tsv").lines() {
        let (id, url) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        let more = solve(&p, &Limits::unlimited());
        assert_eq!(more.state, State::Solved, "{id}");
        assert_eq!(more.cells, solve(&p, &Limits::default()).cells, "{id}");
    }
    // Several answers: it still stops.
    let p = puzzlink::parse("shakashaka/3/2/gggggg").unwrap();
    assert_eq!(solve(&p, &Limits::unlimited()).state, State::Stuck);
}

#[test]
fn small_boards_finish_only_with_one_answer() {
    // Every board of six cells (white, black, 0, 1 or 2 in each): a finished board means
    // exactly one answer, and a contradiction means none.
    let kinds = [
        Clue::None,
        Clue::Unknown,
        Clue::Number(0),
        Clue::Number(1),
        Clue::Number(2),
    ];
    let (mut finished, mut several) = (0, 0);
    for (w, h) in [(2, 3), (3, 2)] {
        for code in 0..5usize.pow(6) {
            let clues = (0..6).map(|i| kinds[code / 5usize.pow(i) % 5]).collect();
            let p = Puzzle::new(w, h, clues).unwrap();
            let count = count_solutions(&p, 2, 1_000_000);
            assert!(!count.exhausted, "{w}x{h} {code}");
            let solved = solve(&p, &Limits::unlimited());
            match solved.state {
                State::Solved => {
                    assert_eq!(count.solutions, 1, "{w}x{h} {code}");
                    let cells: Vec<u8> = solved
                        .cells
                        .iter()
                        .map(|m| m.trailing_zeros() as u8)
                        .collect();
                    assert_eq!(Some(cells), count.first, "{w}x{h} {code}");
                    finished += 1;
                }
                State::Broken => assert_eq!(count.solutions, 0, "{w}x{h} {code}"),
                State::Stuck => {}
            }
            several += usize::from(count.solutions == 2);
        }
    }
    assert!(finished >= 10 && several >= 1, "{finished} {several}");
}

#[test]
fn bare_board() {
    // Where no clue forbids the board without triangles, only the rule that asks for one does.
    for (url, fits) in [
        ("shakashaka/2/2/gggg", true),
        ("shakashaka/3/2/gggggg", true),
        ("shakashaka/1/1/.", true),
        // A wall of clues that want no triangle between two rows of white cells.
        ("shakashaka/3/3/i0.0i", true),
        ("shakashaka/3/3/i1.0i", false),
        // Three white cells in an L are no rectangle.
        ("shakashaka/2/2/.ggg", false),
    ] {
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(blank_fits(&p), fits, "{url}");
        assert_eq!(
            check_solution(&p, &vec![0; p.len()]),
            Err(RuleError::NoTriangle),
            "{url}"
        );
    }
}
