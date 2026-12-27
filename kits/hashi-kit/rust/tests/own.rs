// Public self-authored puzzle fixtures.
use hashi_kit::{count_solutions, rate_checked_mode, rate_mode, Board, Mode, State};
use serde_json::Value;

fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= 1e-9,
            "{path}: {a} != {b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (k, v) in a {
                compare(
                    v,
                    b.get(k).unwrap_or_else(|| panic!("{path}: missing {k}")),
                    &format!("{path}.{k}"),
                );
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}

#[test]
fn own_parity_and_count() {
    for (mode, own, dots, multi) in [
        (
            Mode::Technique,
            include_str!("../../testdata/own-upstream-technique-d4.jsonl"),
            include_str!("../../testdata/own-dots-upstream-technique-d4.jsonl"),
            include_str!("../../testdata/own-multi-upstream-technique-d4.jsonl"),
        ),
        (
            Mode::Lookahead,
            include_str!("../../testdata/own-upstream-lookahead-d4.jsonl"),
            include_str!("../../testdata/own-dots-upstream-lookahead-d4.jsonl"),
            include_str!("../../testdata/own-multi-upstream-lookahead-d4.jsonl"),
        ),
    ] {
        parity_and_count(include_str!("../../testdata/own.tsv"), own, mode, true);
        parity_and_count(
            include_str!("../../testdata/own-dots.tsv"),
            dots,
            mode,
            true,
        );
        parity_and_count(
            include_str!("../../testdata/own-multi.tsv"),
            multi,
            mode,
            false,
        );
    }
}
fn parity_and_count(tsv: &str, traces: &str, mode: Mode, unique: bool) {
    let upstream: Vec<Value> = traces
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let puzzles: Vec<_> = tsv.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(upstream.len(), puzzles.len());
    for (line, reference) in puzzles.into_iter().zip(upstream) {
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        let id = fields[0];
        let url = fields[2];
        assert_eq!(id, reference["id"].to_string().trim_matches('"'));
        let result = rate_mode(url, 4, mode);
        if reference.get("error").is_some() {
            assert!(result.is_err(), "{id}");
            continue;
        }
        let result = result.unwrap_or_else(|e| panic!("{id}: {e}"));
        compare(&reference["data"], &result.trace_json(), id);
        let board = Board::parse(url).unwrap();
        let count = count_solutions(&board, 2, 1_000_000);
        assert!(!count.exhausted, "{id}");
        if unique {
            assert_eq!(count.solutions, 1, "{id}");
            assert_eq!(result.state, State::Solved, "{id}");
            let answer = count.first.unwrap();
            assert_eq!(result.bridges, answer, "{id}");
            rate_checked_mode(board, 4, &answer, mode).unwrap_or_else(|e| panic!("{id}: {e}"));
            let other = match mode {
                Mode::Technique => Mode::Lookahead,
                Mode::Lookahead => Mode::Technique,
            };
            let second = rate_mode(url, 4, other).unwrap();
            let (technique, lookahead) = match mode {
                Mode::Technique => (&result, &second),
                Mode::Lookahead => (&second, &result),
            };
            let stars = hashi_kit::puzsq_rating(technique, lookahead).unwrap();
            assert!((1.0..=5.99).contains(&stars), "{id}");
        } else {
            assert_eq!(count.solutions, 2, "{id}");
            assert_eq!(result.state, State::Unfinished, "{id}");
        }
    }
}
#[test]
fn corpus_if_available() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/corpus.tsv");
    let tsv = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => panic!("{e}"),
    };
    for line in tsv.lines().filter(|l| !l.trim().is_empty()) {
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        let board = Board::parse(fields[2]).unwrap();
        let count = count_solutions(&board, 2, 1_000_000);
        if count.solutions == 1 && !count.exhausted {
            let answer = count.first.unwrap();
            for mode in [Mode::Technique, Mode::Lookahead] {
                for depth in [0, 1, 4] {
                    rate_checked_mode(board.clone(), depth, &answer, mode)
                        .unwrap_or_else(|e| panic!("depth {depth}: {e}"));
                }
            }
        }
    }
}

#[test]
fn parse_urls() {
    for prefix in [
        "hashi",
        "hashikake",
        "bridges",
        "https://puzz.link/p?hashi",
        "https://pzprxs.vercel.app/p?hashi",
        "p?hashi",
    ] {
        let b = Board::parse(&format!("{prefix}/3/1/1g./　文章")).unwrap();
        assert_eq!(b.islands.len(), 2);
        assert_eq!(b.islands[1].x, 2);
        assert_eq!(b.islands[1].number, None);
    }
    for url in [
        "hashi/v:/3/1/1g1",
        "hashi/2/1/1g1",
        "hashi/3/1/1a1",
        "hashi/3/1/9",
        "hashi/1/1/z",
    ] {
        assert!(Board::parse(url).is_err(), "{url}");
    }
    assert_eq!(Board::parse("hashi/3/2/1").unwrap().islands.len(), 1);
}
