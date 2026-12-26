// Public self-authored puzzle fixtures.
use hashi_kit::{count_solutions, rate, rate_checked, Board, State};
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
                compare(v, &b[k], &format!("{path}.{k}"));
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
    parity_and_count(
        include_str!("../../testdata/own.tsv"),
        include_str!("../../testdata/own-upstream-d4.jsonl"),
    );
}

/// Boards with several answers. hashi-solver (commit 8c9d3f4) finishes them or calls them
/// contradictory, because it takes joining the last islands for isolation. The kit departs from
/// the upstream there (see the README), so these boards stay unfinished.
#[test]
fn own_multiple_answers_stay_unfinished() {
    let tsv = include_str!("../../testdata/own-multi.tsv");
    for line in tsv.lines().filter(|l| !l.trim().is_empty()) {
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        let (id, url) = (fields[0], fields[2]);
        for depth in [0, 1, 4] {
            let state = rate(url, depth).unwrap().state;
            assert_eq!(state, State::Unfinished, "{id}, depth {depth}");
        }
        let count = count_solutions(&Board::parse(url).unwrap(), 2, 1_000_000);
        assert_eq!(count.solutions, 2, "{id}");
        assert!(!count.exhausted, "{id}");
    }
}

fn parity_and_count(tsv: &str, traces: &str) {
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
        let result = rate(url, 4).unwrap();
        let actual = result.trace_json();
        let expected = &reference["data"];
        let a = actual["history"].as_array().unwrap();
        let b = expected["history"].as_array().unwrap();
        assert_eq!(a.len(), b.len(), "{id}");
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            for key in [
                "code",
                "checked",
                "targets",
                "draws",
                "score",
                "stars",
                "sharedWith",
                "branch",
            ] {
                assert_eq!(a.get(key).is_some(), b.get(key).is_some(), "{id} {i} {key}");
                compare(&a[key], &b[key], &format!("{id} {i} {key}"));
            }
        }
        for key in ["top", "rating", "warning", "preview"] {
            compare(&actual[key], &expected[key], &format!("{id} {key}"));
        }
        let count = count_solutions(&Board::parse(url).unwrap(), 2, 1_000_000);
        assert_eq!(count.solutions, 1, "{id}");
        assert!(!count.exhausted, "{id}");
        if matches!(result.state, State::Solved | State::Unrated) {
            assert_eq!(result.bridges, count.first.unwrap(), "{id}");
        }
    }
}

fn check_dots(tsv: &str, require_unique: bool) {
    for line in tsv.lines().filter(|l| !l.trim().is_empty()) {
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        let id = fields[0];
        let board = Board::parse(fields[2]).unwrap();
        if !board.islands.iter().any(|n| n.number.is_none()) {
            assert!(!require_unique, "{id}: expected an unknown island");
            continue;
        }
        let count = count_solutions(&board, 2, 1_000_000);
        if require_unique {
            assert_eq!(count.solutions, 1, "{id}");
            assert!(!count.exhausted, "{id}");
        }
        if count.solutions == 1 && !count.exhausted {
            let answer = count.first.unwrap();
            for depth in [0, 1, 4] {
                rate_checked(board.clone(), depth, &answer)
                    .unwrap_or_else(|e| panic!("{id}, depth {depth}: {e}"));
            }
        }
    }
}

#[test]
fn own_dots() {
    check_dots(include_str!("../../testdata/own-dots.tsv"), true);
}

#[test]
fn corpus_dots_if_available() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/corpus.tsv");
    match std::fs::read_to_string(path) {
        Ok(tsv) => check_dots(&tsv, false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn unknown_island_rules() {
    let r = rate("hashi/1/1/.", 4).unwrap();
    assert_eq!(r.state, State::Contradiction);
    let r = rate("hashi/2/1/..", 4).unwrap();
    assert_eq!(r.state, State::Unfinished);
    assert_eq!(r.history[0].code, "1U01");
    assert_eq!(r.history[0].score, Some(1.));
    assert_eq!(r.history[0].stars, Some(1.));
    assert_eq!(r.bridges[0].count, 1);
    assert!(r.trace_json()["islands"][0]["number"].is_null());
    let r = rate("hashi/2/1/2.", 4).unwrap();
    assert_eq!(r.state, State::Solved);
    assert_eq!(r.bridges[0].count, 2);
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
