use yajilin_kit::answer_model::AnswerModel;
use yajilin_kit::board::{create_board, to_id};
use yajilin_kit::position::Position;
use yajilin_kit::reasons::CLOSED_LOOP_BLACK;
use yajilin_kit::solver::{run_all, SolveOptions, SolveStatus};

#[test]
fn closed_loop_marks_remaining_cell_black() {
    let board = create_board(3, 3);
    let path = [
        (0, 0),
        (1, 0),
        (2, 0),
        (2, 1),
        (2, 2),
        (1, 2),
        (0, 2),
        (0, 1),
        (0, 0),
    ]
    .map(|(x, y)| Position { x, y });
    let mut initial = AnswerModel::new();
    for edge in path.windows(2) {
        initial.add_line(edge);
    }
    let result = run_all(
        &board,
        Some(initial),
        SolveOptions {
            human: true,
            no_trial: true,
            ..Default::default()
        },
    );
    assert_eq!(result.status, SolveStatus::Completed);
    assert!(result
        .answer
        .black_cells
        .contains(to_id(Position { x: 1, y: 1 })));
    assert_eq!(result.recorder.counts.get(CLOSED_LOOP_BLACK), Some(&1));
    // The cell shaded after the loop closed is a step of its own.
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].blacks, vec![Position { x: 1, y: 1 }]);
    assert_eq!(result.steps[0].reasons, vec![CLOSED_LOOP_BLACK]);
}

/// The steps of a solve, replayed in order, rebuild exactly the answer it ended with.
#[test]
fn steps_replay_to_the_answer() {
    use std::collections::BTreeSet;
    use yajilin_kit::answer_model::LINE_LINE;
    use yajilin_kit::puzzlink::decode_url;
    use yajilin_kit::solver::{
        HUMAN_DEEP_BUDGET, HUMAN_RESORT_BUDGET, STEP_KINDS, STEP_WIDE_ARROW_CHOICES,
    };

    // One that stalls until the last resorts are tried.
    const HARD: &str = "yajilin/10/10/g22e21c10c42n30c40zb30d1111d30a11g42d20d";
    for (code, resort, finishes) in [
        (
            "yajilin/10/10/r31d32k22b31d23b31k33r12c40c13n",
            HUMAN_RESORT_BUDGET,
            true,
        ),
        (HARD, HUMAN_RESORT_BUDGET, true),
        // With next to no work allowed for them it cannot be finished: the steps stop
        // where the solve stopped.
        (HARD, 1, false),
    ] {
        let board = decode_url(code).expect("decodes");
        let result = run_all(
            &board,
            None,
            SolveOptions {
                human: true,
                human_deep_budget: HUMAN_DEEP_BUDGET,
                human_resort_budget: resort,
                ..Default::default()
            },
        );
        assert_eq!(result.status == SolveStatus::Completed, finishes, "{code}");
        assert!(!result.steps.is_empty());
        let resorted = result
            .steps
            .iter()
            .any(|step| step.kind >= STEP_WIDE_ARROW_CHOICES);
        // The limit covers every last resort, the wide case splits too.
        assert_eq!(resorted, code == HARD && finishes, "{code}");
        // Without the last resorts the solve is what it always was.
        assert_eq!(result.stats.human_resort_work == 0, code != HARD, "{code}");

        let mut blacks = BTreeSet::new();
        let mut horizontal = BTreeSet::new();
        let mut vertical = BTreeSet::new();
        for step in &result.steps {
            assert!(!step.is_empty());
            assert!((1..STEP_KINDS).contains(&usize::from(step.kind)));
            assert!((1..=result.stats.human_level).contains(&step.level));
            // Nothing is decided twice.
            for p in &step.blacks {
                assert!(blacks.insert(to_id(*p)), "{code}: black repeated");
            }
            for p in &step.horizontal_lines {
                assert!(horizontal.insert(to_id(*p)), "{code}: line repeated");
            }
            for p in &step.vertical_lines {
                assert!(vertical.insert(to_id(*p)), "{code}: line repeated");
            }
            // A segment ruled out is never one that was drawn.
            for p in &step.horizontal_bars {
                assert!(!horizontal.contains(&to_id(*p)), "{code}: bar on a line");
            }
            for p in &step.vertical_bars {
                assert!(!vertical.contains(&to_id(*p)), "{code}: bar on a line");
            }
        }
        let lines = |map: &yajilin_kit::ordered::OrderedMap<i8>| {
            map.iter()
                .filter(|(_, state)| **state == LINE_LINE)
                .map(|(id, _)| id)
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(blacks, result.answer.black_cells.iter().collect());
        assert_eq!(horizontal, lines(&result.answer.horizontal));
        assert_eq!(vertical, lines(&result.answer.vertical));
    }
}

/// The default solver keeps no steps.
#[test]
fn default_solver_records_no_steps() {
    let board = yajilin_kit::puzzlink::decode_url("yajilin/10/10/r31d32k22b31d23b31k33r12c40c13n")
        .expect("decodes");
    let result = run_all(&board, None, SolveOptions::default());
    assert!(result.steps.is_empty());
}
