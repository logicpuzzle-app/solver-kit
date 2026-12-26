use starbattle_kit::{
    clear_cache, count_solutions, next_hint_with,
    puzzlink::{self, ParseError},
    solve, summary, Limit, Puzzle, Reply, State,
};
use std::path::Path;

const UNLIMITED: Limit = Limit::Work(u64::MAX);
fn data(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../testdata")
        .join(name)
}
fn rows(n: usize) -> Puzzle {
    let mut borders = vec![0; 2 * n * (n - 1)];
    borders[n * (n - 1)..].fill(1);
    Puzzle::new(n, n, 1, borders)
}
fn assert_compatible(solved: &starbattle_kit::Solved, stars: &[usize]) {
    for step in &solved.steps {
        for (cell, value) in step.hint["values"].as_object().unwrap() {
            let i: usize = cell.parse().unwrap();
            assert_eq!(value.as_i64(), Some(i64::from(stars.contains(&i))));
        }
    }
}

#[test]
fn own_puzzles() {
    let text = std::fs::read_to_string(data("own.tsv")).unwrap();
    let mut totals = [0; 14];
    let mut steps = 0;
    let mut n = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (id, url) = line.rsplit_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&p), url);
        let count = count_solutions(&p, 2, 50_000_000);
        assert_eq!((count.solutions, count.exhausted), (1, false), "{id}");
        let solved = solve(&p, UNLIMITED);
        assert_eq!(solved.state, State::Solved, "{id}");
        let stars = count.first.unwrap();
        assert_eq!(solved.stars, stars, "{id}");
        assert_compatible(&solved, &stars);
        let s = summary(&solved);
        steps += s.steps;
        for (a, b) in totals.iter_mut().zip(s.techniques) {
            *a += b;
        }
        n += 1;
    }
    assert_eq!(n, 200);
    assert_eq!(steps, 5754);
    assert_eq!(
        totals,
        [1026, 987, 1803, 1261, 296, 102, 88, 11, 30, 46, 104, 0, 0, 0]
    );
}

#[test]
fn url_errors_and_trailing_text() {
    for (text, error) in [
        ("hashi/4/4/1/000000", ParseError::PuzzleType),
        ("starbattle/v:/4/4/1/000000", ParseError::Variant),
        ("starbattle/x/4/1/000000", ParseError::Width),
        ("starbattle/4/x/1/000000", ParseError::Height),
        ("starbattle/4/4/x/000000", ParseError::Stars),
        ("starbattle/4/5/1/000000", ParseError::NotSquare),
        ("starbattle/0/0/1/", ParseError::Dimensions),
        ("starbattle/-1/-1/1/", ParseError::Dimensions),
        ("starbattle/4/4/-1/000000", ParseError::StarRange),
        ("starbattle/4/4/0/000000", ParseError::StarRange),
        ("starbattle/4/4/3/000000", ParseError::StarRange),
        ("starbattle/4/4/1/00000", ParseError::ShortBorders),
        ("starbattle/4/4/1/00000w", ParseError::BorderDigit),
    ] {
        assert_eq!(puzzlink::parse(text).err(), Some(error));
    }
    let url = puzzlink::to_puzzlink(&rows(4));
    for suffix in ["/", " text", "/more words", " text?"] {
        let p = puzzlink::parse(&format!("https://puzz.link/p?{url}{suffix}")).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&p), url);
        let bare = puzzlink::parse(&format!("{url}{suffix}")).unwrap();
        assert_eq!(puzzlink::to_puzzlink(&bare), url);
    }
    assert_eq!(
        puzzlink::to_puzzlink(&puzzlink::parse("starbattle/1/1/1/").unwrap()),
        "starbattle/1/1/1/"
    );
}

#[test]
fn independent_count_limits() {
    assert_eq!(count_solutions(&rows(4), 2, 1000).solutions, 2);
    assert!(count_solutions(&rows(4), 2, 1).exhausted);
    assert_eq!(count_solutions(&rows(2), 2, 1000).solutions, 0);
}

#[test]
fn trial_limits_on_fixed_position() {
    // Independent synthetic row-room board. The imported unit tests also cover
    // a fixed position whose next move requires trial.
    let p = rows(4);
    let shade = vec![None; 16];
    clear_cache();
    let zero = next_hint_with(&p, &shade, None, Limit::Work(0), false).unwrap();
    assert_eq!(zero.work, 0);
    assert!(!matches!(
        zero.reply,
        Reply::Hint {
            technique: Some(starbattle_kit::Technique::Trial),
            ..
        }
    ));
    clear_cache();
    let a = solve(&p, UNLIMITED);
    let b = solve(&p, Limit::Millis(1e9));
    assert_eq!(
        a.steps.iter().map(|s| &s.hint).collect::<Vec<_>>(),
        b.steps.iter().map(|s| &s.hint).collect::<Vec<_>>()
    );
}

#[test]
fn private_corpus_compatible() {
    check_private_corpus(false);
}

#[test]
#[ignore = "the imported unrestricted hint search on large boards has no practical time bound"]
fn private_large_corpus_compatible() {
    check_private_corpus(true);
}

fn check_private_corpus(large: bool) {
    let text = match std::fs::read_to_string(data("corpus.tsv")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("skipping missing corpus.tsv");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let mut compared_trial = false;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (_, url) = line.rsplit_once('\t').unwrap();
        let Ok(p) = puzzlink::parse(url) else {
            continue;
        };
        if (p.w() > 32) != large {
            continue;
        }
        let count = count_solutions(&p, 2, 50_000_000);
        if count.exhausted || count.solutions != 1 {
            continue;
        }
        let solved = solve(&p, UNLIMITED);
        assert_compatible(&solved, &count.first.unwrap());
        if !compared_trial && p.w() <= 12 && summary(&solved).trials > 0 {
            let timed = solve(&p, Limit::Millis(1e9));
            assert_eq!(
                solved.steps.iter().map(|s| &s.hint).collect::<Vec<_>>(),
                timed.steps.iter().map(|s| &s.hint).collect::<Vec<_>>()
            );
            let zero = solve(&p, Limit::Work(0));
            assert_eq!(summary(&zero).trials, 0);
            assert_eq!(summary(&zero).work, 0);
            compared_trial = true;
        }
    }
    if !large {
        assert!(compared_trial);
    }
}
