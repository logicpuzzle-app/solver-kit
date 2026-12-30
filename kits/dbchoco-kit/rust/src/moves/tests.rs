use super::*;
use crate::{puzzlink, Clue};

fn canonical(p: &Puzzle, answer: &[bool]) -> bool {
    let (id, _) = p.groups(|_, _, e| !answer[e]);
    p.edges()
        .iter()
        .enumerate()
        .all(|(e, &(a, b))| answer[e] == (id[a] != id[b]))
}

fn verify(p: &Puzzle, answer: &[bool], walls: &[Option<bool>]) {
    let g = Geometry::new(p);
    let mut d = g.domains();
    let mut state = walls.to_vec();
    let info = g
        .propagate(p, &mut d, &mut state, &mut 0, u64::MAX)
        .unwrap()
        .unwrap();
    let (_, groups) = p.groups(|_, _, e| !answer[e]);
    for group in groups {
        let white: Vec<_> = group.iter().copied().filter(|&i| !p.gray()[i]).collect();
        let gray: Vec<_> = group.iter().copied().filter(|&i| p.gray()[i]).collect();
        let coord = |i: usize| ((i % p.w()) as i32, (i / p.w()) as i32);
        for r in 0..8 {
            let (ax, ay) = transform(coord(white[0]), r);
            for &b in &gray {
                let (bx, by) = coord(b);
                let mapped: Vec<_> = white
                    .iter()
                    .map(|&a| {
                        let (x, y) = transform(coord(a), r);
                        (x + bx - ax, y + by - ay)
                    })
                    .collect();
                if mapped.iter().all(|&v| gray.iter().any(|&i| coord(i) == v)) {
                    for (&a, &(x, y)) in white.iter().zip(&mapped) {
                        let b = y as usize * p.w() + x as usize;
                        assert!(info.partners[a].contains(&b));
                        assert!(d.active.iter().any(|&k| g.pairs[k].cells == [a, b]
                            && g.pairs[k].motion == (r, bx - ax, by - ay)));
                    }
                }
            }
        }
    }
    assert!(state
        .iter()
        .zip(answer)
        .all(|(v, &a)| v.is_none_or(|v| v == a)));
}

#[test]
fn brute_force_small() {
    for mask in 0..64 {
        let p = Puzzle::new(
            3,
            2,
            (0..6).map(|i| mask >> i & 1 != 0).collect(),
            vec![Clue::None; 6],
        )
        .unwrap();
        let answers: Vec<_> = (0..1usize << p.edge_count())
            .map(|mask| {
                (0..p.edge_count())
                    .map(|e| mask >> e & 1 != 0)
                    .collect::<Vec<_>>()
            })
            .filter(|a| canonical(&p, a) && check_solution(&p, a).is_ok())
            .collect();
        for answer in &answers {
            verify(&p, answer, &vec![None; p.edge_count()]);
            verify(
                &p,
                answer,
                &answer
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (i % 2 == 0).then_some(v))
                    .collect::<Vec<_>>(),
            );
        }
        let result = search(&p, &vec![None; p.edge_count()], usize::MAX, 10000, u64::MAX);
        assert!(!result.exhausted);
        assert_eq!(result.answers.len(), answers.len());
        let result = cover_search(&p, &vec![None; p.edge_count()], usize::MAX, 10000, u64::MAX);
        assert!(!result.exhausted);
        assert_eq!(result.answers.len(), answers.len());
    }
}

#[test]
fn conflict_driven_counts_match_exhaustive_boards() {
    for mask in 0..64 {
        for number in 0..=3 {
            let mut clues = vec![Clue::None; 6];
            if number != 0 {
                clues[0] = Clue::Number(number);
            }
            let p = Puzzle::new(3, 2, (0..6).map(|i| mask >> i & 1 != 0).collect(), clues).unwrap();
            let mut expected: Vec<_> = (0..1usize << p.edge_count())
                .map(|mask| {
                    (0..p.edge_count())
                        .map(|e| mask >> e & 1 != 0)
                        .collect::<Vec<_>>()
                })
                .filter(|a| canonical(&p, a) && check_solution(&p, a).is_ok())
                .collect();
            expected.sort();
            cover::compare_symbolic(&p, &vec![None; p.edge_count()], &expected);
        }
    }
}

#[test]
fn remainder_filters_match_exhaustive_boards() {
    for colors in 0..64 {
        for number in 0..=3 {
            let mut clues = vec![Clue::None; 6];
            if number != 0 {
                clues[0] = Clue::Number(number);
            }
            let p =
                Puzzle::new(3, 2, (0..6).map(|i| colors >> i & 1 != 0).collect(), clues).unwrap();
            let mut expected: Vec<_> = (0..1usize << p.edge_count())
                .map(|mask| {
                    (0..p.edge_count())
                        .map(|e| mask >> e & 1 != 0)
                        .collect::<Vec<_>>()
                })
                .filter(|a| canonical(&p, a) && check_solution(&p, a).is_ok())
                .collect();
            expected.sort();
            cover::compare_remainder_filters(&p, &expected);
        }
    }
}

#[test]
fn single_contact_requires_large_half() {
    let p = Puzzle::new(
        20,
        1,
        (0..20).map(|i| i >= 10).collect(),
        vec![Clue::None; 20],
    )
    .unwrap();
    let partial = vec![None; p.edge_count()];
    let flows = RegionFlows::new(&p, &partial);
    assert_eq!(flows.minimum(0, 19), 10);
    assert_eq!(flows.forced, vec![9]);
    let answer = vec![false; p.edge_count()];
    verify(&p, &answer, &partial);
    let found = cover_search(&p, &partial, 2, 10_000, u64::MAX);
    assert!(!found.exhausted);
    assert_eq!(found.answers, vec![answer]);
}

#[test]
fn larger_partial_boards_all_solutions() {
    for (w, h) in [(4, 4), (4, 6), (6, 6), (6, 8), (8, 8)] {
        let tile = |i: usize| (i / w / 2) * (w / 2) + (i % w / 2);
        let p = Puzzle::new(
            w,
            h,
            (0..w * h).map(|i| i % w % 2 == 1).collect(),
            (0..w * h)
                .map(|i| {
                    if tile(i) > 2 && i % w % 2 == 0 && i / w % 2 == 0 {
                        Clue::Number(2)
                    } else {
                        Clue::None
                    }
                })
                .collect(),
        )
        .unwrap();
        let partial: Vec<_> = p
            .edges()
            .iter()
            .map(|&(a, b)| {
                if tile(a) != tile(b) {
                    Some(true)
                } else if tile(a) > 2 {
                    Some(false)
                } else {
                    None
                }
            })
            .collect();
        let unknown: Vec<_> = partial
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.is_none().then_some(i))
            .collect();
        let mut answers = Vec::new();
        for subset in 0..1usize << unknown.len() {
            let mut answer: Vec<_> = partial.iter().map(|v| v.unwrap_or(false)).collect();
            for (k, &e) in unknown.iter().enumerate() {
                answer[e] = subset >> k & 1 != 0;
            }
            if canonical(&p, &answer) && check_solution(&p, &answer).is_ok() {
                verify(&p, &answer, &partial);
                let mut intermediate = partial.clone();
                for &e in unknown.iter().step_by(3) {
                    intermediate[e] = Some(answer[e]);
                }
                verify(&p, &answer, &intermediate);
                answers.push(answer);
            }
        }
        assert_eq!(answers.len(), 8);
        let mut expected = answers.clone();
        expected.sort();
        for mut actual in [
            search(&p, &partial, usize::MAX, 100_000, u64::MAX),
            cover_search(&p, &partial, usize::MAX, 100_000, u64::MAX),
        ] {
            assert!(!actual.exhausted);
            actual.answers.sort();
            assert_eq!(actual.answers, expected);
        }
        cover::compare_cover_methods(&p, &partial, &expected);
        cover::compare_symbolic(&p, &partial, &expected);
    }
}

#[test]
fn known_sparse_answers() {
    for (puzzles, answers) in [
        (
            include_str!("../../../testdata/own-extra.tsv"),
            include_str!("../../../testdata/own-extra-answers.tsv"),
        ),
        (
            include_str!("../../../testdata/own.tsv"),
            include_str!("../../../testdata/own-answers.tsv"),
        ),
    ] {
        let urls: BTreeMap<_, _> = puzzles.lines().filter_map(|l| l.split_once('\t')).collect();
        let expected: BTreeMap<_, _> = answers.lines().filter_map(|l| l.split_once('\t')).collect();
        for (id, url) in urls {
            let p = puzzlink::parse(url).unwrap();
            let answer: Vec<_> = if let Some(a) = expected.get(id) {
                a.bytes().map(|v| v == b'1').collect()
            } else {
                crate::count_solutions(&p, 2, 5_000_000).first.unwrap()
            };
            verify(&p, &answer, &vec![None; p.edge_count()]);
            let solved = crate::solve(&p, &crate::Limits::default());
            let mut state = vec![None; p.edge_count()];
            for (i, step) in solved.steps.iter().enumerate() {
                for &e in &step.wall {
                    state[e] = Some(true);
                }
                for &e in &step.open {
                    state[e] = Some(false);
                }
                if i == solved.steps.len() / 3 || i == solved.steps.len() * 2 / 3 {
                    verify(&p, &answer, &state);
                }
            }
            verify(&p, &answer, &state);
        }
    }
}

// Optional private measurement. Input lines are URL, and the partial
// edge string (0/1/?), separated by a tab.
#[test]
#[ignore]
fn probe() {
    let path = std::env::var("DBCHOCO_PROBE").unwrap();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (url, partial) = line.split_once('\t').unwrap();
        let p = puzzlink::parse(url).unwrap();
        if p.len() > 400 {
            println!("skip");
            continue;
        }
        let base: Vec<_> = partial
            .bytes()
            .map(|v| match v {
                b'0' => Some(false),
                b'1' => Some(true),
                _ => None,
            })
            .collect();
        let g = Geometry::new(&p);
        let mut state = base.clone();
        let mut d = g.domains();
        let start = std::time::Instant::now();
        let info = g
            .propagate(&p, &mut d, &mut state, &mut 0, u64::MAX)
            .unwrap()
            .unwrap();
        let ms = start.elapsed().as_secs_f64() * 1000.;
        let start = std::time::Instant::now();
        let mut bad = 0;
        let mut branches = 0;
        for e in 0..state.len() {
            if std::env::var_os("DBCHOCO_COVER_ONLY").is_some() {
                break;
            }
            if state[e].is_some() {
                continue;
            }
            for v in [false, true] {
                let mut branch = state.clone();
                branch[e] = Some(v);
                branches += 1;
                if g.propagate(&p, &mut d.clone(), &mut branch, &mut 0, 10_000_000)
                    .is_err()
                {
                    bad += 1;
                }
            }
        }
        let branch_ms = start.elapsed().as_secs_f64() * 1000.;
        if std::env::var_os("DBCHOCO_LIGHT_ONLY").is_some() {
            println!(
                "probe {} {ms:.3} {bad} {branches} {branch_ms:.3}",
                info.marks.len()
            );
            continue;
        }
        let start = std::time::Instant::now();
        let result = cover_search(&p, &base, 2, 5_000_000, 5_000_000_000);
        println!(
            "probe {} {ms:.3} {bad} {branches} {branch_ms:.3} {} {} {} {:.3} {}",
            info.marks.len(),
            result.answers.len(),
            result.exhausted,
            result.nodes,
            start.elapsed().as_secs_f64() * 1000.,
            result.work
        );
    }
}
