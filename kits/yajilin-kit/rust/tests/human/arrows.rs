use super::*;
use crate::answer_model::AnswerModel;
use crate::board::{create_board, Cell};
fn p(x: i32, y: i32) -> Position {
    Position { x, y }
}

#[test]
fn dense_edges_match_individual_state_queries() {
    let mut board = create_board(5, 4);
    board.cell[5].qnum = 0;
    let mut model = AnswerModel::new();
    model.black_cells.insert(to_id(p(4, 3)));
    model.add_line(&[p(1, 0), p(2, 0), p(2, 1)]);
    model.set_line_bar(p(3, 1), p(3, 2));
    let a = AnswerMethods::new(&board, &mut model, None);
    let snapshot = Exclusions::new(&a);
    for cell in positions(&board) {
        for (next, _) in around(cell) {
            assert_eq!(
                snapshot.exits(cell) & direction_bit(cell, next) != 0,
                open(&a, cell, next)
            );
            if board.in_board(next) {
                assert_eq!(
                    snapshot.line_between(cell, next),
                    a.is_line_connection(cell, next)
                );
            }
        }
    }
}

#[test]
fn cheap_successor_enumeration_matches_filtering() {
    for seed in 0..32 {
        let mut board = create_board(8, 4);
        board.cell[8] = Cell { qnum: 2, qdir: 4 };
        let mut model = AnswerModel::new();
        for x in 1..8 {
            if (seed + x * 3) % 5 == 0 {
                model.set_line_bar(p(x, 1), p(x, 2));
            }
            if (seed + x * 7) % 11 == 0 {
                model.white_cells.insert(to_id(p(x, 1)));
            }
        }
        let a = AnswerMethods::new(&board, &mut model, None);
        let cheap = Exclusions::new(&a);
        for arrow in arrows(&a) {
            let mut reference = enumerate(&arrow).unwrap();
            reference.retain(|placement| {
                !placement.iter().enumerate().any(|(i, &x)| {
                    placement[i + 1..]
                        .iter()
                        .any(|&y| cheap.exclusion(arrow.cells[x], arrow.cells[y]).is_some())
                })
            });
            assert_eq!(
                &cheap_placements(&cheap, &arrow).unwrap().values,
                &reference
            );
        }
    }
}

#[test]
fn edge_exclusion_and_white() {
    let board = create_board(5, 4);
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(
        Exclusions::new(&a).exclusion(p(1, 0), p(3, 0)),
        Some((1, EDGE_TECHNIQUE))
    );
    assert_eq!(
        Exclusions::new(&a).exclusion(p(1, 2), p(3, 2)),
        Some((2, WALL_TECHNIQUE))
    );
    a.add_black_cell(p(1, 0), "test");
    while count(&mut a) == Status::Advanced {}
    assert!(white(&a, p(3, 0)));
}

#[test]
fn wall_exclusion_requires_both_side_exits() {
    let mut board = create_board(5, 5);
    let mut model = AnswerModel::new();
    let a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(
        Exclusions::new(&a).exclusion(p(1, 1), p(3, 1)),
        Some((2, WALL_TECHNIQUE))
    );
    board.cell[1] = Cell { qdir: 4, qnum: 0 };
    let a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(Exclusions::new(&a).exclusion(p(1, 1), p(3, 1)), None);
}

#[test]
fn general_exclusion_uses_three_basic_passes() {
    let mut board = create_board(7, 5);
    board.cell[14] = Cell { qdir: 4, qnum: 1 };
    let mut model = AnswerModel::new();
    let a = AnswerMethods::new(&board, &mut model, None);
    let (x, y) = (p(1, 2), p(4, 2));
    assert_eq!(Exclusions::new(&a).exclusion(x, y), None);
    let mut cache = PairCache::default();
    assert!(cache.forbidden_pair(&a, x, y));
    assert!(cache.forbidden_pair(&a, y, x));
    assert_eq!(cache.pairs.len(), 1);
    assert!(!cache.forbidden_pair(&a, p(1, 2), p(5, 2)));
}

#[test]
fn adjacent_arrows_share_exclusions() {
    let mut board = create_board(5, 4);
    board.cell[0] = Cell { qdir: 4, qnum: 1 };
    board.cell[5] = Cell { qdir: 4, qnum: 1 };
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    for cell in [p(3, 0), p(4, 0), p(4, 1)] {
        a.add_white_cell(cell, "test");
    }
    assert_eq!(count_pairs(&mut a), Status::Advanced);
    assert!(a.has_black_cell(p(1, 0)));
    assert!(a.has_black_cell(p(3, 1)));
}

#[test]
fn arrow_count_with_edge_exclusion() {
    let mut board = create_board(5, 4);
    board.cell[0] = Cell { qdir: 4, qnum: 2 };
    let mut model = AnswerModel::new();
    let mut a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(count(&mut a), Status::Advanced);
    assert!(a.has_black_cell(p(1, 0)));
    assert!(a.has_black_cell(p(4, 0)));
    assert!(white(&a, p(2, 0)));
    assert!(white(&a, p(3, 0)));
}

#[test]
fn parity_exclusion_rejects_two_blacks_at_an_odd_cut() {
    let board = create_board(8, 5);
    let mut model = AnswerModel::new();
    for y in [3, 4] {
        model.set_line_bar(p(3, y), p(4, y));
    }
    model.add_line(&[p(3, 1), p(4, 1)]);
    let (x, y) = (p(3, 0), p(3, 2));
    let a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(Exclusions::new(&a).exclusion(x, y), None);
    let mut cache = PairCache::default();
    assert!(!cache.forbidden_pair(&a, x, y));
    cache.parity_enabled = true;
    assert!(cache.forbidden_pair(&a, x, y));
    cache.begin_pass();
    assert!(!cache.forbidden_pair(&a, x, y));
    cache.parity_enabled = true;
    assert!(cache.forbidden_pair(&a, x, y));
    model.black_cells.insert(to_id(x));
    cache.begin_pass();
    let mut recorder = crate::answer_methods::Recorder::default();
    let mut a = AnswerMethods::new(&board, &mut model, Some(&mut recorder));
    assert_eq!(count_parity_forbidden(&mut a, &mut cache), Status::Advanced);
    assert!(white(&a, y));
    assert!(recorder.counts.contains_key(PARITY_LIMIT));
}

#[test]
fn three_arrow_count_adds_a_conclusion_after_pair_count() {
    let mut board = create_board(8, 8);
    let mut model = AnswerModel::new();
    for (row, remaining, candidates) in [
        (2, 1, &[2, 5][..]),
        (3, 2, &[2, 3, 5, 6][..]),
        (4, 1, &[2, 3][..]),
    ] {
        board.cell[(row * 8) as usize] = Cell {
            qnum: remaining,
            qdir: 4,
        };
        for x in 1..8 {
            if !candidates.contains(&x) {
                model.white_cells.insert(to_id(p(x, row)));
            }
        }
    }
    let mut a = AnswerMethods::new(&board, &mut model, None);
    assert_eq!(count(&mut a), Status::Stopped);
    assert_eq!(count_pairs(&mut a), Status::Stopped);
    assert_eq!(count_triples(&mut a, None), Status::Advanced);
    assert!(a.has_black_cell(p(5, 2)) && a.has_black_cell(p(6, 3)));
    assert!(white(&a, p(2, 2)) && white(&a, p(5, 3)));
}
