use super::*;
use serde_json::{json, Value};

fn rows(n: usize) -> Puzzle {
    let mut borders = vec![0; 2 * n * (n - 1)];
    borders[n * (n - 1)..].fill(1);
    serde_json::from_value(json!({ "h": n, "w": n, "borders": borders })).unwrap()
}

fn marks(s: &str) -> Vec<i8> {
    s.bytes()
        .filter(|&v| !v.is_ascii_whitespace())
        .map(|v| if v == b'.' { OPEN } else { (v - b'0') as i8 })
        .collect()
}

fn hint(p: &Puzzle, s: &[i8], budget: f64, explain: bool) -> String {
    let shade: Vec<_> = s.iter().map(|&v| (v != OPEN).then_some(v)).collect();
    serde_json::to_string(&star_hint(p, &shade, None, Some(budget), explain)).unwrap()
}

#[test]
fn resume_only_at_an_identical_board() {
    let p = rows(4);
    let mut start = [OPEN; 16];
    start[1] = STAR;
    clear_cache();
    hint(&p, &start, 0.0, false);
    let mut saved = PREVIOUS.take().unwrap();
    let path = &mut saved.path;
    assert_eq!(path.steps[0].id, Around);
    assert_eq!(path.steps[1].id, Full);
    assert_eq!(path.target.1, STAR);
    let mut partial = start;
    partial[0] = CROSS;
    let mut skipped = start;
    skipped[3] = CROSS;
    let mut prefix = start;
    saved
        .board
        .write(&mut prefix, &path.steps[0].found)
        .unwrap();
    let mut unrelated = prefix;
    unrelated[15] = CROSS;
    assert!(!path.advance(&partial));
    assert!(!path.advance(&skipped));
    assert!(path.advance(&prefix));
    assert_eq!(path.steps[0].id, Full);
    assert!(!path.advance(&unrelated));

    // 一部だけ・途中の手から・ヒントどおり・手順外の印・巻き戻し。
    for s in [partial, skipped, prefix, unrelated, [OPEN; 16]] {
        clear_cache();
        hint(&p, &start, 0.0, false);
        let warm = hint(&p, &s, 0.0, false);
        clear_cache();
        assert_eq!(warm, hint(&p, &s, 0.0, false));
    }
}

#[test]
fn enclose_cross_needs_only_the_moves_that_lead_to_it() {
    // 練習 1-7x7/42 の 4 手目。41 の ★ まで読むと Placements が必要になるが、
    // 囲みで 11 に × を入れるには、Full と Placements を飛ばして Band から始められる。
    let p = serde_json::from_value(json!({
        "h":7,"w":7,
        "borders":marks("100000 010001 001001 010100 010001 001000 100101
                          1100001 0010000 0010110 0011110 0011111 0110110")
    }))
    .unwrap();
    let mut s = marks("1000000 00..... ....... ....... ....... ....... .......");
    let first: Value = serde_json::from_str(&hint(&p, &s, 0.0, false)).unwrap();
    assert_eq!(first["technique"], "band");
    assert_eq!(first["cells"], json!([28, 29, 34]));
    let saved = PREVIOUS.take().unwrap();
    assert_eq!(saved.path.target, (11, CROSS));
    assert_eq!(saved.path.steps.last().unwrap().id, Enclose);

    // 先頭の Full だけを書いた盤から再開しても、目標の × を使ってさかのぼる。
    let prefix = &saved.path.steps[0];
    assert_eq!(prefix.id, Full);
    saved.board.write(&mut s, &prefix.found).unwrap();
    PREVIOUS.set(Some(saved));
    let warm = hint(&p, &s, 0.0, false);
    clear_cache();
    assert_eq!(warm, hint(&p, &s, 0.0, false));
}

#[test]
fn keep_the_row_shared_by_two_enclosures() {
    // 2 つの囲みを合わせると、共通の行を使う方が狭い。
    let Some(fixture) = crate::fixture("corpus-fixture-two-enclosures.json") else {
        return;
    };
    let p = serde_json::from_value(fixture["p"].clone()).unwrap();
    let s: Vec<i8> = serde_json::from_value(fixture["shade"].clone()).unwrap();
    let shown: Value = serde_json::from_str(&hint(&p, &s, 0.0, false)).unwrap();
    assert_eq!(shown["values"], json!({"24":0}));
    assert_eq!(
        shown["sources"],
        json!([
            {"dir":"row","at":0,"size":2,"outside":true,"tally":[
                {"at":0,"lo":1,"hi":1}, {"at":1,"lo":2,"hi":2}, {"at":2,"lo":0,"hi":1}
            ]},
            {"dir":"row","at":0,"size":1,"span":3,"roomIds":[0,1,2]}
        ])
    );
}

#[test]
fn cache_obeys_puzzle_answer_and_trial_options() {
    let p = rows(4);
    let mut start = [OPEN; 16];
    start[1] = STAR;
    hint(&p, &start, 0.0, false);
    let shade: Vec<_> = start.iter().map(|&v| (v != OPEN).then_some(v)).collect();
    let wrong = star_hint(&p, &shade, Some(&[Some(CROSS); 16]), Some(0.0), false);
    assert_eq!(serde_json::to_value(wrong).unwrap(), json!({"wrong":[1]}));
    hint(&p, &start, 0.0, false);
    let other = serde_json::from_value(json!({"h":4,"w":4,"clusterSize":2})).unwrap();
    let changed = hint(&other, &start, 0.0, false);
    clear_cache();
    assert_eq!(changed, hint(&other, &start, 0.0, false));

    // Wasm の仮置きの固定盤。期限 0 のときは先読み済みでも仮置きできない。
    let p = serde_json::from_value(json!({
        "h":8,"w":8,
        "borders":marks("0100110 1001010 0101010 1001001 0101001 0011001 0010100 0010100
                          01001000 01000000 11110010 01000000 00110001 00001110 00000000")
    }))
    .unwrap();
    let s = marks("00...000 00000001 ..000000 00..0000 .0000.00 0.0.0.00 0.0..0.0 000.00.0");
    // 15 の ★ の隣を 1 マス戻すと、その × を先に示し、17 の仮置きで先読みを止める。
    let mut prior = s.clone();
    prior[14] = OPEN;
    let first: Value = serde_json::from_str(&hint(&p, &prior, 1e9, false)).unwrap();
    assert_eq!(first["technique"], "around");
    assert_eq!(first["cells"], json!([14]));
    let saved = PREVIOUS.take().unwrap();
    assert_eq!(saved.path.target, (17, CROSS));
    assert_eq!(saved.path.steps.len(), 2);
    assert_eq!(saved.path.steps[1].id, Trial);
    PREVIOUS.set(Some(saved));

    let call = |ms, explain| -> Value { serde_json::from_str(&hint(&p, &s, ms, explain)).unwrap() };
    let trial = call(1e9, false);
    assert_eq!(trial["technique"], "trial");
    assert!(trial.get("steps").is_none());
    assert_eq!(call(0.0, false), json!({"done":true}));
    assert_eq!(call(1e9, false), trial);
    let explained = call(1e9, true);
    assert!(explained["steps"].is_array());
    assert_eq!(call(1e9, true), explained);
    assert_eq!(call(1e9, false), trial);

    let shade: Vec<_> = s.iter().map(|&v| (v != OPEN).then_some(v)).collect();
    let call_work = |n| {
        clear_cache();
        crate::next_hint_with(&p, &shade, None, Limit::Work(n), false).unwrap()
    };
    let zero = call_work(0);
    assert_eq!(zero.work, 0);
    assert_eq!(
        serde_json::to_value(zero.reply).unwrap(),
        json!({"done":true})
    );
    let small = call_work(1);
    assert_eq!(small.work, 1);
    let unlimited = call_work(u64::MAX);
    assert!(unlimited.work > 1);
    assert_eq!(serde_json::to_value(unlimited.reply).unwrap(), trial);
}

#[test]
fn trial_scan_matches_fresh_scan_including_contradictions() {
    let mut b = Board::setup(&rows(6));
    b.explain = true;
    let start = [OPEN; 36];
    let mut base = Base::default();
    assert!(b
        .easiest(&start, Pass::Search(&mut base))
        .unwrap()
        .is_none());

    let describe = |scan: &Result<Option<App>, Contradiction>| match scan {
        Ok(Some(a)) => json!([a.id, a.found, a.details]),
        Ok(None) => Value::Null,
        Err(e) => json!(e.0),
    };
    for i in [0, 8, 15, 23] {
        for value in [CROSS, STAR] {
            let mut s = start;
            s[i] = value;
            for _ in 0..s.len() {
                let reused = b.easiest(&s, Pass::Assume(&start, &base));
                let fresh = b.easiest(&s, Pass::Search(&mut Base::default()));
                assert_eq!(describe(&reused), describe(&fresh), "{s:?}");
                let Ok(Some(app)) = reused else { break };
                if b.write(&mut s, &app.found).is_err() {
                    break;
                }
            }
        }
    }
}

#[test]
fn overlap_crosses_and_explanation() {
    let Some(fixture) = crate::fixture("corpus-fixture-overlap.json") else {
        return;
    };
    let p: Puzzle = serde_json::from_value(fixture["p"].clone()).unwrap();
    let answer: Vec<Option<i8>> = serde_json::from_value(fixture["answer"].clone()).unwrap();
    let crosses: Vec<usize> = serde_json::from_value(fixture["crosses"].clone()).unwrap();
    let mut shade = vec![None; p.w * p.h];
    for i in crosses {
        shade[i] = Some(CROSS);
    }
    clear_cache();
    let call = |explain| {
        serde_json::to_value(star_hint(&p, &shade, Some(&answer), Some(0.0), explain)).unwrap()
    };
    let h = call(false);
    assert_eq!(h["technique"], "overlap");
    assert_eq!(h["cells"], json!([8, 9, 27, 45, 63, 95, 96, 97]));
    assert_eq!(
        h["values"],
        json!({"8":0,"9":0,"27":0,"45":0,"63":0,"95":0,"96":0,"97":0})
    );
    assert_eq!(h["focus"], json!(Board::setup(&p).areas[7]));
    assert_eq!(h["need"], 1);
    let mut bands = h["bands"].clone();
    for band in bands.as_array_mut().unwrap() {
        let cells = band.as_object_mut().unwrap().remove("cells").unwrap();
        let cells: Vec<usize> = serde_json::from_value(cells).unwrap();
        assert!(cells.iter().all(|&i| shade[i].is_none()));
        assert_eq!(
            cells.iter().filter(|&&i| answer[i] == Some(STAR)).count(),
            1
        );
    }
    assert_eq!(
        bands,
        json!([
            {"dir":"row","at":0,"size":6,"roomIds":[1,4,5,6,9],"count":1},
            {"dir":"col","at":5,"size":5,"roomIds":[4,5,15,17],"count":1}
        ])
    );
    assert_eq!(call(true), h);
}

#[test]
fn bounds_chain_and_cached_enclosures() {
    let Some(fixture) = crate::fixture("corpus-fixture-bounds.json") else {
        return;
    };
    let p: Puzzle = serde_json::from_value(fixture["p"].clone()).unwrap();
    let answer: Vec<Option<i8>> = serde_json::from_value(fixture["answer"].clone()).unwrap();
    let expected: Vec<Mark> = serde_json::from_value(fixture["expectFromScene1"].clone()).unwrap();
    for scene in ["afterScene1", "empty"] {
        clear_cache();
        let mut shade: Vec<Option<i8>> = if scene == "empty" {
            vec![None; answer.len()]
        } else {
            serde_json::from_value(fixture[scene].clone()).unwrap()
        };
        let mut hits = Vec::new();
        for step in 1..=shade.len() + 1 {
            match star_hint(&p, &shade, Some(&answer), Some(0.0), false) {
                Reply::Done { .. } => {
                    if scene == "empty" {
                        assert_eq!(step - 1, 91);
                    }
                    break;
                }
                Reply::Hint {
                    technique: Some(t),
                    values,
                    details,
                    ..
                } => {
                    assert_ne!(t, Trial);
                    if scene == "empty" && matches!(step, 9 | 15) {
                        // 説明で囲みを外しても、保存した探索結果は 2 囲みのまま。
                        let saved = PREVIOUS.take().unwrap();
                        let original = &saved.path.steps.last().unwrap().details;
                        assert!(original.explanation.is_none());
                        let before = serde_json::to_value(original).unwrap();
                        assert_eq!(before["joint"], true);
                        assert_eq!(before["enclosures"].as_array().unwrap().len(), 2);
                        for src in before["sources"].as_array().unwrap() {
                            assert!(src.get("roomIds").is_none() && src.get("tally").is_none());
                        }
                        PREVIOUS.set(Some(saved));
                        let shown = serde_json::to_value(&details).unwrap();
                        if step == 9 {
                            assert_eq!(shown["enclosures"], json!([before["enclosures"][0]]));
                            assert_eq!(shown["sources"][0]["roomIds"], json!([5, 6]));
                            assert_eq!(
                                shown["why"][0]["units"],
                                json!([
                                    {"kind":"row", "at":5}, {"kind":"room", "at":4}
                                ])
                            );
                        } else {
                            assert_eq!(t, Enclose);
                            assert_eq!(
                                before["enclosures"],
                                json!([
                                    {"cells":[76,77,94],"count":1,"from":"count"},
                                    {"cells":[112,113,131],"count":1,"from":"count"}
                                ])
                            );
                            assert_eq!(json!(values), json!({"93":0}));
                            assert_eq!(
                                shown,
                                json!({
                                    "focus":[58,59,76,77,94,95,112,113,131],
                                    "rooms":[], "unit":"room", "need":2,
                                    "why":[{"cells":[93],"units":[{"kind":"col","at":5}],
                                        "forced":[77],"neighbor":true,"tooMany":true}]
                                })
                            );
                        }
                    }
                    if t == Bounds {
                        let json = serde_json::to_value(details).unwrap();
                        let chain = json["chain"].as_array().unwrap();
                        for (k, link) in chain.iter().enumerate() {
                            let cells: Vec<usize> =
                                serde_json::from_value(link["cells"].clone()).unwrap();
                            assert!(cells.iter().all(|&c| shade[c].is_none()));
                            let n =
                                cells.iter().filter(|&&c| answer[c] == Some(STAR)).count() as u64;
                            assert!(
                                link["lo"].as_u64().unwrap() <= n
                                    && n <= link["hi"].as_u64().unwrap()
                            );
                            if link["kind"] == "difference" {
                                assert!(link["from"].as_u64().unwrap() < k as u64);
                                for part in link["subtract"].as_array().unwrap() {
                                    assert!(part.as_u64().unwrap() < k as u64);
                                }
                            }
                        }
                        if values.contains_key(&174) {
                            assert_eq!(chain.last().unwrap()["cells"], json!([191, 192, 193]));
                            assert_eq!(chain.last().unwrap()["lo"], 1);
                            assert!(chain.iter().any(|f| f["kind"] == "capacity"
                                && f["hi"] == 3
                                && f["cells"].as_array().unwrap().contains(&json!(210))));
                        }
                        hits.extend(values.iter().map(|(&i, &v)| (i, v)));
                    }
                    for (c, v) in values {
                        assert_eq!(shade[c], None);
                        assert_eq!(Some(v), answer[c], "{scene} #{step} cell {c}");
                        shade[c] = Some(v);
                    }
                }
                _ => panic!("{scene} #{step} で手筋が尽きました"),
            }
        }
        assert!(expected.iter().all(|mark| hits.contains(mark)));
        assert!(answer
            .iter()
            .zip(shade)
            .all(|(&a, v)| a != Some(STAR) || v == a));
    }
}
