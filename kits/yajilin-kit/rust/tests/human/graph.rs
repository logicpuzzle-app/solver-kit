use super::*;
use crate::answer_model::{AnswerModel, LINE_BAR, LINE_LINE};
use crate::board::create_board;
fn p(x: i32, y: i32) -> Position {
    Position { x, y }
}

#[test]
fn bridge_with_no_fixed_crossing_is_bar() {
    let board = create_board(4, 2);
    let mut model = AnswerModel::new();
    model.set_line_bar(p(1, 0), p(2, 0));
    let mut a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(Analysis::new(&a).parity(&mut a), Status::Advanced);
    assert_eq!(a.get_line_state(p(1, 1), p(2, 1)), Some(LINE_BAR));
}

#[test]
fn cycle_masks_match_deleted_edge_bridges() {
    for seed in 0..30u32 {
        let board = create_board(5, 4);
        let mut model = AnswerModel::new();
        for y in 0..4 {
            for x in 0..5 {
                for (d, i) in [(p(1, 0), 0), (p(0, 1), 1)] {
                    let q = add(p(x, y), d);
                    if board.in_board(q)
                        && (seed.wrapping_mul(37) + (x * 17 + y * 13 + i * 11) as u32)
                            .is_multiple_of(7)
                    {
                        model.set_line_bar(p(x, y), q);
                    }
                }
            }
        }
        let a = AnswerMethods::new(&board, &mut model, None);
        let g = Graph::new(&a);
        let forest = Forest::new(&g, false, None);
        let (masks, _) = cycle_masks(&g, &forest);
        for (e, edge) in g.edges.iter().enumerate() {
            let deleted = Forest::new(&g, false, Some(e));
            for f in e + 1..g.edges.len() {
                let reference = !forest.bridges.iter().any(|&(b, _)| b == e || b == f)
                    && deleted.bridges.iter().any(|&(b, child)| {
                        b == f
                            && deleted.contains(child, edge.ends[0])
                                != deleted.contains(child, edge.ends[1])
                    });
                let actual = masks[e] == masks[f] && masks[e].iter().any(|&w| w != 0);
                assert_eq!(actual, reference);
            }
        }
    }
}

#[test]
fn checkerboard_upper_bound_forces_center_black() {
    let board = create_board(3, 3);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    for corner in [p(0, 0), p(0, 2), p(2, 0), p(2, 2)] {
        a.add_white_cell(corner, "test");
    }
    assert_eq!(Analysis::new(&a).checkerboard(&mut a), Status::Advanced);
    assert!(a.has_black_cell(p(1, 1)));
    assert!(white(&a, p(1, 0)));
}

#[test]
fn articulation_with_required_components_is_white() {
    let mut board = create_board(5, 3);
    board.cell[2].qnum = 0;
    board.cell[12].qnum = 0;
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    while Analysis::new(&a).articulation_white(&mut a) == Status::Advanced {}
    assert!(white(&a, p(2, 1)));
}

#[test]
fn two_unknown_edges_between_required_sides_are_lines() {
    let board = create_board(4, 2);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    while Analysis::new(&a).global_loop(&mut a) == Status::Advanced {}
    assert_eq!(a.get_line_state(p(1, 0), p(2, 0)), Some(LINE_LINE));
    assert_eq!(a.get_line_state(p(1, 1), p(2, 1)), Some(LINE_LINE));
}

#[test]
fn bridge_with_odd_fixed_crossing_is_line() {
    let board = create_board(4, 2);
    let mut model = AnswerModel::new();
    model.add_line(&[p(1, 0), p(2, 0)]);
    let mut a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(Analysis::new(&a).parity(&mut a), Status::Advanced);
    assert_eq!(a.get_line_state(p(1, 1), p(2, 1)), Some(LINE_LINE));
}
