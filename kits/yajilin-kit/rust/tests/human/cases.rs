use super::*;
use crate::answer_methods::Recorder;
use crate::board::{create_board, Cell};
fn p(x: i32, y: i32) -> Position {
    Position { x, y }
}

#[test]
fn deep_trial_uses_common_shallow_colors() {
    let board = create_board(4, 4);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let mut left = AnswerModel::new();
    left.white_cells.insert(to_id(p(1, 1)));
    let right = left.clone();
    let pair = ShallowPair {
        decision: Decision::Cell {
            p: p(0, 0),
            black: true,
        },
        left: Summary::new(
            &a,
            Branch {
                model: left,
                status: Status::Stopped,
                passes: 1,
                candidates: Default::default(),
                g2_used: false,
            },
        ),
        right: Summary::new(
            &a,
            Branch {
                model: right,
                status: Status::Stopped,
                passes: 2,
                candidates: Default::default(),
                g2_used: false,
            },
        ),
    };
    let mut stats = TrialStats::default();
    assert_eq!(
        deep_trial(&mut a, &mut stats, vec![pair], 0),
        Status::Advanced
    );
    assert!(model_white(a.answer, p(1, 1)));
    assert_eq!(stats.deep_deductions, 1);
    assert_eq!(stats.max_trial_count, 2);
}

#[test]
fn short_black_assumption_records_the_opposite_color() {
    let mut board = create_board(6, 6);
    board.cell[31] = Cell { qnum: 0, qdir: 1 };
    let mut model = AnswerModel::new();
    let mut recorder = Recorder::default();
    let mut a = AnswerMethods::new(&board, &mut model, Some(&mut recorder));
    let mut stats = TrialStats::default();
    let decision = Decision::Cell {
        p: p(1, 2),
        black: true,
    };
    let branch = propagate(&a, &[decision], 2);
    assert_eq!(branch.status, Status::Broken);
    assert!(apply_short(&mut a, &mut stats, decision, branch.passes));
    assert!(model_white(a.answer, p(1, 2)));
    assert_eq!(stats.short_deductions, 1);
    assert!(stats.max_trial_count <= 2);
    assert!(recorder.counts.contains_key(SHORT_BLACK));
}

#[test]
fn arrow_placements_leave_one_surviving_branch() {
    let mut board = create_board(6, 6);
    board.cell[12] = Cell { qnum: 1, qdir: 4 };
    board.cell[31] = Cell { qnum: 0, qdir: 1 };
    let mut model = AnswerModel::new();
    let mut recorder = Recorder::default();
    let mut a = AnswerMethods::new(&board, &mut model, Some(&mut recorder));
    for x in 3..6 {
        a.add_white_cell(p(x, 2), "test");
    }
    assert_eq!(
        arrow_choices(&mut a, &mut PairCache::default()),
        Status::Advanced
    );
    assert!(a.has_black_cell(p(2, 2)));
    assert!(model_white(a.answer, p(1, 2)));
    assert!(recorder.counts.contains_key(ARROW_CASE_ONE));
}

#[test]
fn one_of_two_black_positions_contradicts_zero_arrow() {
    let mut board = create_board(6, 6);
    board.cell[12] = Cell { qnum: 1, qdir: 4 };
    board.cell[31] = Cell { qnum: 0, qdir: 1 };
    let mut model = AnswerModel::new();
    let mut recorder = Recorder::default();
    let mut a = AnswerMethods::new(&board, &mut model, Some(&mut recorder));
    a.add_white_cell(p(3, 2), "test");
    a.add_white_cell(p(4, 2), "test");
    a.add_white_cell(p(5, 2), "test");
    a.black_candidates_horizontal.insert(to_id(p(1, 2)));
    assert_eq!(two_choices(&mut a), Status::Advanced);
    assert!(a.has_black_cell(p(2, 2)));
    assert!(a.has_white_cell(p(1, 2)));
    assert!(recorder.counts.contains_key(TWO_CHOICE_CONTRADICTION));
}

#[test]
fn resumed_branch_matches_fresh_propagation() {
    let mut board = create_board(6, 6);
    board.cell[12] = Cell { qnum: 1, qdir: 4 };
    let mut model = AnswerModel::new();
    let a = AnswerMethods::new(&board, &mut model, None);
    let decision = Decision::Cell {
        p: p(2, 2),
        black: true,
    };
    let short = propagate(&a, &[decision], 2);
    let resumed = Summary::with_continuation(&a, short, true).resume(&a, decision, 4, true);
    let fresh = Summary::new(&a, propagate(&a, &[decision], 4));
    assert_eq!(resumed.status, fresh.status);
    assert_eq!(resumed.passes, fresh.passes);
    assert_eq!(resumed.colors, fresh.colors);
}

#[test]
fn cell_path_cases_reject_a_premature_loop() {
    let board = create_board(4, 4);
    let mut model = AnswerModel::new();
    model.add_line(&[p(1, 1), p(1, 0), p(2, 0), p(2, 1)]);
    model.white_cells.insert(to_id(p(3, 3)));
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let graph = Graph::new(&a);
    let parity = Parity::new(&a, &graph).unwrap();
    assert_eq!(
        path_choices_at(&mut a, &graph, &parity, p(1, 1), PATH_CASES, CASE_PASSES),
        Status::Advanced
    );
    assert!(model_bar(a.answer, p(1, 1), p(2, 1)));
}

#[test]
fn joint_arrow_cases_disallow_edges_between_diagonal_blacks() {
    let mut board = create_board(8, 8);
    board.cell[24] = Cell { qnum: 1, qdir: 4 };
    board.cell[32] = Cell { qnum: 1, qdir: 4 };
    let mut model = AnswerModel::new();
    for y in [3, 4] {
        for x in [1, 2, 5, 6, 7] {
            model.white_cells.insert(to_id(p(x, y)));
        }
    }
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let mut cache = PairCache::default();
    let pairs = case_pair_placements(&a, &mut cache);
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].1.len(), 2);
    assert_eq!(arrow_pair_choices(&mut a, &mut cache), Status::Advanced);
    assert!(model_bar(a.answer, p(3, 3), p(3, 4)));
    assert!(model_bar(a.answer, p(4, 3), p(4, 4)));
}

#[test]
fn deep_work_budget_stops_before_an_incomplete_round() {
    let board = create_board(4, 4);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let pairs = |a: &AnswerMethods<'_>| {
        (0..2)
            .map(|_| {
                let branch = || {
                    let mut model = AnswerModel::new();
                    model.white_cells.insert(to_id(p(1, 1)));
                    Branch {
                        model,
                        status: Status::Stopped,
                        passes: 2,
                        candidates: Default::default(),
                        g2_used: false,
                    }
                };
                ShallowPair {
                    decision: Decision::Cell {
                        p: p(0, 0),
                        black: true,
                    },
                    left: Summary::new(a, branch()),
                    right: Summary::new(a, branch()),
                }
            })
            .collect::<Vec<_>>()
    };
    let mut stats = TrialStats::default();
    let snapshots = pairs(&a);
    assert_eq!(
        deep_trial(&mut a, &mut stats, snapshots, 1),
        Status::Stopped
    );
    assert_eq!(stats.human_deep_work, 1);
    assert!(!model_white(a.answer, p(1, 1)));
    let mut stats = TrialStats::default();
    let snapshots = pairs(&a);
    assert_eq!(
        deep_trial(&mut a, &mut stats, snapshots, 2),
        Status::Advanced
    );
    assert_eq!(stats.human_deep_work, 2);
    assert_eq!(stats.human_first_deep_reason, TRIAL_ANY_CASE);
    assert_eq!(stats.human_first_deep_passes, 2);
    assert!(model_white(a.answer, p(1, 1)));
}
