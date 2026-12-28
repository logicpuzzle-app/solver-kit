use super::*;
use crate::{
    answer_model::{AnswerModel, LINE_BAR},
    board::create_board,
    board::to_id,
};

#[test]
fn affine_elimination_matches_exhaustive_assignments() {
    for seed in 0..256u32 {
        let mut rng = seed + 1;
        let equations: Vec<_> = (0..5)
            .map(|_| {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                (
                    (0..5)
                        .filter(|&i| rng & (1 << (i + 16)) != 0)
                        .collect::<Vec<_>>(),
                    rng & (1 << 25) != 0,
                )
            })
            .collect();
        let valid: Vec<_> = (0..32)
            .filter(|&mask| {
                equations
                    .iter()
                    .all(|(v, r)| v.iter().fold(false, |b, &i| b ^ (mask & (1 << i) != 0)) == *r)
            })
            .collect();
        let result = Solution::new(5, equations);
        assert_eq!(result.is_none(), valid.is_empty());
        if let Some(solution) = result {
            for i in 0..5 {
                for j in 0..5 {
                    let parity = |mask: i32| (mask & (1 << i) != 0) ^ (mask & (1 << j) != 0);
                    let first = parity(valid[0]);
                    assert_eq!(
                        solution.relation(i, j),
                        valid.iter().all(|&m| parity(m) == first).then_some(first)
                    );
                }
            }
            for i in 0..5 {
                let first = valid[0] & (1 << i) != 0;
                assert_eq!(
                    solution.fixed(i),
                    valid
                        .iter()
                        .all(|&m| (m & (1 << i) != 0) == first)
                        .then_some(first)
                );
            }
        }
    }
}

#[test]
fn adjacent_choice_bars_its_edge() {
    let board = create_board(4, 4);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let p = Position { x: 1, y: 1 };
    let q = Position { x: 2, y: 1 };
    a.black_candidates_horizontal.insert(to_id(p));
    let g = Graph::new(&a);
    assert_eq!(
        Parity::new(&a, &g).unwrap().deduce(&mut a, &g),
        Status::Advanced
    );
    assert_eq!(a.get_line_state(p, q), Some(LINE_BAR));
}

#[test]
fn contradictory_fixed_odd_degree() {
    let board = create_board(2, 2);
    let mut model = AnswerModel::new();
    let p = Position { x: 0, y: 0 };
    let q = Position { x: 1, y: 0 };
    model.add_line(&[p, q]);
    model.set_line_bar(p, Position { x: 0, y: 1 });
    let a = AnswerMethods::new(&board, &mut model, None);
    assert!(Parity::new(&a, &Graph::new(&a)).is_none());
}

#[test]
fn two_black_pairs_fix_an_additional_crossing() {
    let board = create_board(5, 4);
    let mut model = AnswerModel::new();
    let p = |x, y| Position { x, y };
    for x in 0..4 {
        model.set_line_bar(p(x, 1), p(x + 1, 1));
    }
    let mut a = AnswerMethods::new(&board, &mut model, None);
    let g = Graph::new(&a);
    let crossing = g.adj[g.index(p(2, 1))]
        .iter()
        .find(|&&(v, _)| v == g.index(p(2, 2)))
        .unwrap()
        .1;
    a.black_candidates_horizontal.insert(to_id(p(0, 1)));
    let single = Parity::new(&a, &g).unwrap();
    assert_eq!(single.solution.fixed(single.edges[crossing].unwrap()), None);
    a.black_candidates_horizontal.insert(to_id(p(3, 1)));
    let combined = Parity::new(&a, &g).unwrap();
    assert_eq!(
        combined.solution.fixed(combined.edges[crossing].unwrap()),
        Some(false)
    );
    assert_eq!(combined.deduce(&mut a, &g), Status::Advanced);
    assert_eq!(a.get_line_state(p(2, 1), p(2, 2)), Some(LINE_BAR));
}

#[test]
fn equal_adjacent_black_variables_are_both_white() {
    let mut board = create_board(5, 4);
    board.cell[5] = crate::board::Cell { qnum: 1, qdir: 4 };
    let mut model = AnswerModel::new();
    let p = |x, y| Position { x, y };
    let mut a = AnswerMethods::new(&board, &mut model, None);
    a.black_candidates_horizontal.insert(to_id(p(3, 1)));
    let g = Graph::new(&a);
    let parity = Parity::new(&a, &g).unwrap();
    let (x, y) = (
        parity.cells[g.index(p(1, 1))].unwrap(),
        parity.cells[g.index(p(2, 1))].unwrap(),
    );
    assert_eq!(parity.solution.fixed(x), None);
    assert_eq!(parity.solution.relation(x, y), Some(false));
    assert_eq!(parity.deduce(&mut a, &g), Status::Advanced);
    assert!(white(&a, p(1, 1)) && white(&a, p(2, 1)));
}
