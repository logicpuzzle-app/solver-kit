use super::*;
use crate::{gates, Puzzle};

// Synthetic layouts, independent of the offline benchmark.
fn layout(indices: &[usize]) -> Puzzle {
    let mut clues = vec![Clue::None; 49];
    for &i in indices {
        clues[i] = Clue::Unknown;
    }
    Puzzle::new(7, 7, clues).unwrap()
}
fn limits() -> Limits {
    Limits {
        trial_work: 1,
        ..Default::default()
    }
}

#[test]
fn zero_budget_and_disabled_trials_preserve_the_original_trace() {
    let p = layout(&[3, 14, 18, 34, 44, 46]);
    for (l, extra) in [
        (limits(), 0),
        (
            Limits {
                max_tier: 7,
                ..limits()
            },
            10000,
        ),
        (
            Limits {
                trial_work: 0,
                ..limits()
            },
            10000,
        ),
        (
            Limits {
                total_work: 0,
                ..limits()
            },
            10000,
        ),
    ] {
        let (s, r) = solve_with_work(&p, &l, true, extra);
        assert_eq!(s, gates::solve(&p, &l, true));
        assert_eq!(r.escape_work + r.route_work, 0);
    }
}

#[test]
fn a_partial_intersection_cannot_be_adopted() {
    let p = layout(&[3, 14, 18, 34, 44, 46]);
    let initial = gates::solve(&p, &limits(), false);
    let (s, r) = solve_with_work(&p, &limits(), false, 400_000);
    let read = &r.reads[0];
    let step = &s.steps[read.step];
    assert_eq!(step.technique, "gate_escape");
    assert_eq!(step.cases, Some(read.alternatives.len() as u32));
    assert!(read.alternatives.iter().any(|a| a.rejected));
    assert!(read.alternatives.iter().any(|a| !a.rejected));
    assert_eq!(crate::technique_stars(step.technique), Some(5));
    assert_eq!(s.work, r.normal_work + r.escape_work + r.route_work);
    let (early, partial) = solve_with_work(&p, &limits(), false, step.work);
    assert!(partial.escape_cutoff);
    assert!(partial.reads.is_empty());
    assert_eq!(early.steps, initial.steps);
    assert_eq!(early.black, initial.black);
}

#[test]
fn last_route_must_be_completed_before_returning_colours() {
    let p = layout(&[10, 20, 21, 23, 38, 40, 43, 46]);
    let (s, r) = solve_with_work(&p, &limits(), false, 400_000);
    let answer = crate::count_solutions(&p, 2, 100_000);
    assert_eq!(answer.solutions, 1);
    assert_eq!(s.state, State::Solved);
    assert!(s
        .black
        .iter()
        .zip(answer.first.unwrap())
        .all(|(a, b)| *a == Some(b)));
    assert!(s.steps.iter().any(|step| step.technique == "gate_route"));
    assert_eq!(gates::summary(&p, &s).case_splits, 0);
    let (early, cut) = solve_with_work(&p, &limits(), false, r.escape_work + r.route_work);
    assert!(cut.route_cutoff);
    assert_eq!(early.steps, gates::solve(&p, &limits(), false).steps);
    assert_eq!(early.work, s.work);
}

#[test]
fn optional_exit_through_one_connector_preserves_the_black_case() {
    // Dead room 0, narrow connector 1, optional room 2, required room 3.
    let mut graph = Graph {
        map: Map {
            count: 4,
            terminals: vec![3],
            routes: (0..3)
                .map(|i| Route {
                    rooms: [i, i + 1],
                    ends: [i, i + 1],
                    marks: vec![(i, WHITE)],
                })
                .collect(),
        },
        detail: Details {
            core: vec![vec![4, 5, 6], vec![7], vec![8, 9, 10], vec![11]],
            ..Default::default()
        },
        adj: vec![
            vec![(0, 1)],
            vec![(0, 0), (1, 2)],
            vec![(1, 1), (2, 3)],
            vec![(2, 2)],
        ],
        turns: BTreeMap::from([
            ((1, 0), vec![(1, 2)]),
            ((1, 1), vec![(0, 0)]),
            ((2, 1), vec![(2, 3)]),
            ((2, 2), vec![(1, 1)]),
        ]),
    };
    assert_eq!(graph.targets(true), BTreeSet::from([2]));
    let plans = graph.plans(
        &mut Budget {
            used: 0,
            limit: 100,
        },
        &mut GateReport::default(),
    );
    let choices = &plans.iter().find(|x| x.0 == 2).unwrap().1;
    assert!(choices.contains(&vec![(8, BLACK), (9, BLACK), (10, BLACK)]));
    assert!(choices.contains(&vec![(2, WHITE)]));
    graph.turns.remove(&(1, 0));
    assert!(!graph.targets(true).contains(&2));
}

// Called for each valid 4x4 colouring and each partial mask in the gate tests.
pub(in crate::techniques::gates) fn check_partial(g: &Geometry<'_>, cells: &[u8], answer: &[bool]) {
    let mut budget = Budget {
        used: 0,
        limit: u64::MAX,
    };
    let Some(mut graph) = Graph::new(g, cells, &mut budget) else {
        return;
    };
    graph.check_last_pairs(g, cells, &mut budget);
    let mut report = GateReport::default();
    let agrees = |marks: &Pattern| marks.iter().all(|&(i, c)| answer[i] == (c == BLACK));
    for (_, paths) in graph.plans(&mut budget, &mut report) {
        assert!(paths.iter().any(agrees));
    }
    if graph.map.terminals.len() > 1 {
        let x = routes::explore(
            g,
            &graph.map,
            cells,
            &mut budget,
            40,
            &mut BTreeSet::new(),
            &mut vec![false; graph.map.routes.len()],
        )
        .unwrap();
        assert!(x
            .iter()
            .enumerate()
            .all(|(i, &c)| c == OPEN || answer[i] == (c == BLACK)));
    }
}
