use super::*;
use crate::{
    answer_model::{AnswerModel, LINE_LINE},
    board::{create_board, to_id},
    techniques::human::parity::Parity,
};
fn p(x: i32, y: i32) -> Position {
    Position { x, y }
}

#[test]
fn one_vertex_cannot_join_two_required_regions() {
    let mut board = create_board(5, 3);
    board.cell[2].qnum = 0;
    board.cell[12].qnum = 0;
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let g = Graph::new(&a);
    assert_eq!(deduce(&mut a, &g), Status::Broken);
}

#[test]
fn two_vertices_force_crossings() {
    let board = create_board(4, 2);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let g = Graph::new(&a);
    assert_eq!(deduce(&mut a, &g), Status::Advanced);
    while {
        let g = Graph::new(&a);
        deduce(&mut a, &g) == Status::Advanced
    } {}
    assert_eq!(a.get_line_state(p(1, 0), p(2, 0)), Some(LINE_LINE));
    assert_eq!(a.get_line_state(p(1, 1), p(2, 1)), Some(LINE_LINE));
}

#[test]
fn contracted_gates_save_equations_for_parity() {
    let board = create_board(5, 4);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    a.black_candidates_vertical.insert(to_id(p(2, 0)));
    a.black_candidates_vertical.insert(to_id(p(2, 2)));
    let g = Graph::new(&a);
    assert_eq!(deduce(&mut a, &g), Status::Advanced);
    assert!(a.answer.human_parity_relations.len() >= 4);
    a.set_line_bar(p(1, 0), p(2, 0));
    let g = Graph::new(&a);
    assert_eq!(
        Parity::new(&a, &g).unwrap().deduce(&mut a, &g),
        Status::Advanced
    );
    assert_eq!(a.get_line_state(p(1, 1), p(2, 1)), Some(LINE_LINE));
}

#[test]
fn fixed_gate_fast_path_matches_components_on_a_cycle() {
    let mut h = Contracted {
        representative: (0..8).collect(),
        active: vec![true; 8],
        mandatory: vec![true; 8],
        adj: vec![Vec::new(); 8],
        physical: Vec::new(),
    };
    for u in 0..8 {
        let v = (u + 1) % 8;
        h.adj[u].push((v, u));
        h.adj[v].push((u, u));
    }
    for u in 0..8 {
        let forest = h.articulations(u);
        for v in forest.vertices() {
            let components = h.components(u, v);
            assert_eq!(components.must_visit().len(), 2);
            assert_eq!(forest.fixed_cut(&h, u, v), Status::Stopped);
        }
    }
}
