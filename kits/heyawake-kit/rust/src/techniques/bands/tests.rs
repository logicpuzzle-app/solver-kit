use super::*;
use crate::solution::validate_solution;
use crate::techniques::packing::board_packing;

/// 連結・白の直線・数字・隣接を独立に確かめた解だけを残す。色の番号は
/// この全探索だけのビット位置で、盤面上の位置は Board から取得する。
fn brute(board: &Board, model: &AnswerModel) -> Vec<AnswerModel> {
    let open: Vec<_> = board
        .row_lines()
        .iter()
        .flat_map(|l| l.cells.iter().copied())
        .filter(|&i| model.is_unknown(i))
        .collect();
    let mut solutions = vec![];
    for mask in 0..(1 << open.len()) {
        let mut a = model.clone();
        for (bit, &cell) in open.iter().enumerate() {
            a.set(
                cell,
                if mask & (1 << bit) != 0 {
                    CellState::Black
                } else {
                    CellState::White
                },
            )
            .unwrap();
        }
        if validate_solution(board, &a).is_empty() {
            solutions.push(a);
        }
    }
    solutions
}

fn check(board: &Board, model: &AnswerModel) -> usize {
    let solutions = brute(board, model);
    let mut a = model.clone();
    let status = board_packing(&mut AnswerMethods::new(board, &mut a, None));
    if !solutions.is_empty() {
        assert_ne!(status, Status::Broken);
        for cell in 0..board.cell_count() {
            assert!(a.is_unknown(cell) || solutions.iter().all(|s| s.state(cell) == a.state(cell)));
        }
    }
    for t in [true, false] {
        for reverse in [false, true] {
            let mut band = Band::whole(board, t);
            band.reverse = reverse;
            for trim in 0..=usize::from(band.w > 2) {
                let part = Band {
                    w: band.w - trim,
                    x: if t { 0 } else { trim as i32 },
                    y: if t { trim as i32 } else { 0 },
                    ..band
                };
                let mut work = 1_000_000;
                let result = enumerate(board, model, part, &mut work);
                match result {
                    ResultBand::Skipped => panic!("小盤面で予算切れ"),
                    ResultBand::Broken => {
                        assert!(solutions.is_empty(), "{board:?} {model:?} {part:?}")
                    }
                    ResultBand::Done(forced) => {
                        if trim == 0 {
                            assert!(!solutions.is_empty(), "{board:?} {model:?} {part:?}");
                            for c in 0..board.cell_count() {
                                let same = solutions
                                    .iter()
                                    .all(|s| s.state(c) == solutions[0].state(c));
                                assert_eq!(
                                    model.is_unknown(c) && same,
                                    forced.iter().any(|&(i, _)| c == i),
                                    "{board:?} {model:?} {part:?} {c}"
                                );
                            }
                        }
                        for (c, v) in forced {
                            assert!(
                                solutions.iter().all(|s| s.state(c) == v),
                                "{board:?} {model:?} {part:?} {c}"
                            );
                        }
                    }
                }
            }
        }
    }
    solutions.len()
}

#[test]
fn bands_agree_with_exhaustive_search() {
    // 仕切り線の集合から部屋数を求め、固定種で数字・確定色の有無を変える。
    let mut seed = 1703u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 16
    };
    let mut many = 0;
    for (w, h) in [(2, 2), (2, 4), (3, 3), (4, 3), (3, 4), (4, 4)] {
        for i in 0..if w * h == 16 { 8 } else { 48 } {
            let v: Vec<_> = (0..h * (w - 1)).map(|_| next() % 3 == 0).collect();
            let b: Vec<_> = (0..w * (h - 1)).map(|_| next() % 3 == 0).collect();
            let mut board = (1..=w * h)
                .find_map(|n| Board::new(w, h, v.clone(), b.clone(), vec![None; n as usize]).ok())
                .unwrap();
            for room in &mut board.rooms {
                if i % 3 != 0 && next() % 3 != 0 {
                    room.clue = Some((next() as usize % (1 + room.cells.len().div_ceil(2))) as i32);
                }
            }
            let mut a = AnswerModel::new(&board);
            if i % 2 == 0 {
                for cell in 0..board.cell_count() {
                    match next() % 8 {
                        0 => {
                            a.set(cell, CellState::Black).unwrap();
                        }
                        1 | 2 => {
                            a.set(cell, CellState::White).unwrap();
                        }
                        _ => {}
                    }
                }
            }
            many += usize::from(check(&board, &a) > 1);
        }
    }
    assert!(many > 50);
}

#[test]
fn line_borders_within_a_room_and_numbered_strips() {
    for n in 0..=6 {
        // 上段の途中にだけ仕切りがあり、下から回り込める。
        let mut v = vec![false; 9];
        v[0] = true;
        v[2] = true;
        let board = Board::new(4, 3, v, vec![false; 8], vec![Some(n)]).unwrap();
        check(&board, &AnswerModel::new(&board));
        let strips = Board::new(
            4,
            3,
            vec![true; 9],
            vec![false; 8],
            vec![Some(1), Some(n), None, Some(1)],
        )
        .unwrap();
        check(&strips, &AnswerModel::new(&strips));
    }
}

#[test]
fn no_inference_from_incomplete_layers() {
    let board = Board::new(4, 3, vec![false; 9], vec![false; 8], vec![Some(4)]).unwrap();
    let model = AnswerModel::new(&board);
    for work in 0..5 {
        let mut left = work;
        assert!(matches!(
            enumerate(&board, &model, Band::whole(&board, false), &mut left),
            ResultBand::Skipped
        ));
    }
}

#[test]
fn thin_boards_have_no_second_border_contact() {
    for cols in [1, 8] {
        let rows = 8 / cols;
        for clue in [None, Some(1), Some(2), Some(3)] {
            let b = Board::new(
                cols,
                rows,
                vec![false; (rows * (cols - 1)) as usize],
                vec![false; ((rows - 1) * cols) as usize],
                vec![clue],
            )
            .unwrap();
            check(&b, &AnswerModel::new(&b));
        }
    }
}

#[test]
fn links_never_exclude_a_solution() {
    for left in [0, 1, 2, 3] {
        for right in [0, 1, 2, 3] {
            let b = Board::new(
                5,
                3,
                [false, true, true, false].repeat(3),
                vec![false; 10],
                vec![Some(left), None, Some(right)],
            )
            .unwrap();
            let mut base = AnswerModel::new(&b);
            base.set(b.index(2, 0), CellState::White).unwrap();
            let actual = brute(&b, &base);
            let mut a = base.clone();
            let status = links::linked_bands(&mut AnswerMethods::new(&b, &mut a, None));
            for s in actual {
                assert_ne!(status, Status::Broken);
                for c in 0..b.cell_count() {
                    assert!(a.is_unknown(c) || s.state(c) == a.state(c));
                }
            }
        }
    }
}

#[test]
fn packed_row_transitions_keep_every_solution() {
    for (cols, rows, n) in [(3, 4, 4), (4, 3, 4), (4, 4, 5)] {
        let board = Board::new(
            cols,
            rows,
            vec![false; (rows * (cols - 1)) as usize],
            vec![false; ((rows - 1) * cols) as usize],
            vec![Some(n)],
        )
        .unwrap();
        let model = AnswerModel::new(&board);
        let solutions = brute(&board, &model);
        assert!(!solutions.is_empty());
        let band = Band::whole(&board, cols > rows);
        let mut steps = steps(&board, &model, band).unwrap();
        guide(&board, band, &mut steps);
        assert!(steps.iter().all(|s| !s.prefix.is_empty()));
        for solution in solutions {
            let mut state = State::default();
            for s in &steps {
                state = s.advance(state, solution.is_black(s.cell), None).unwrap().0;
            }
        }
    }
}
