use super::*;
use crate::puzzlink::decode_url;

// Independently generated small boards and partial positions. The expected
// colours were also checked against every compatible completion by cspuz.
#[test]
fn small_positions() {
    let cases: &[(&str, &str, &[usize], i32, &[(usize, CellState)])] = &[
        ("heyawake/3/4/iomk0210", "?.?#.?.?.???", &[0], 3, &[]),
        (
            "heyawake/3/4/f8fu01100011",
            "..??#..???.?",
            &[0, 2, 4, 6],
            1,
            &[(3, White), (9, Black)],
        ),
        (
            "heyawake/3/4/ckai0201",
            "??..?.#....#",
            &[1],
            0,
            &[(4, Black)],
        ),
        (
            "heyawake/3/4/58t6101g",
            ".#?..?.#...?",
            &[0],
            1,
            &[(2, White)],
        ),
        (
            "heyawake/3/4/ucmug10g1g01",
            "????????????",
            &[4],
            0,
            &[(5, Black)],
        ),
        (
            "heyawake/3/4/jcss011010",
            "?#??.?..##??",
            &[0, 1],
            2,
            &[(0, White), (2, White)],
        ),
        (
            "heyawake/3/4/tgna10g011",
            "?.?.?.??.?.#",
            &[0],
            0,
            &[(0, Black)],
        ),
        (
            "heyawake/4/4/u4ovfo0101011001",
            ".#??...??.#??..?",
            &[0, 1, 2, 4],
            1,
            &[(2, White)],
        ),
        (
            "heyawake/3/4/volo0011010",
            "??##????????",
            &[0, 3],
            2,
            &[(0, White), (6, White)],
        ),
        (
            "heyawake/3/4/v0j41020",
            "?..?.?.?..??",
            &[0],
            0,
            &[(0, Black)],
        ),
        (
            "heyawake/3/4/is7a1g11g",
            "..?..?.??#.?",
            &[0, 2, 3],
            0,
            &[(2, Black), (7, Black)],
        ),
        (
            "heyawake/3/4/l4ho110g",
            "#??.?????#??",
            &[0, 1],
            2,
            &[(1, White)],
        ),
        (
            "heyawake/3/4/boqu10g11g0",
            "?#....???.?.",
            &[0],
            1,
            &[(0, White)],
        ),
        (
            "heyawake/3/4/fssg10101g",
            "?...??#?????",
            &[0],
            0,
            &[(0, Black)],
        ),
        (
            "heyawake/3/4/f8oq11g0g",
            "??.?????.???",
            &[0, 1],
            0,
            &[(0, Black), (5, Black)],
        ),
        (
            "heyawake/3/4/6cps02100",
            "????????????",
            &[2],
            0,
            &[(4, Black)],
        ),
        (
            "heyawake/3/4/74es1200g",
            "..??#..?.?.?",
            &[0, 1, 3],
            2,
            &[(2, Black), (3, White), (7, White)],
        ),
    ];
    for &(code, state, rooms, rest, expected) in cases {
        let board = decode_url(code).unwrap();
        let mut answer = AnswerModel::new(&board);
        for (i, c) in state.bytes().enumerate() {
            match c {
                b'#' => {
                    answer.set(i, Black).unwrap();
                }
                b'.' => {
                    answer.set(i, White).unwrap();
                }
                _ => {}
            }
        }
        let mut regions = Regions::new(&board);
        let region = regions
            .regions
            .iter_mut()
            .find(|r| r.rooms == rooms)
            .unwrap();
        let unknown = region
            .cells
            .iter()
            .filter(|&&c| answer.is_unknown(c))
            .count();
        let step = region
            .evaluate(&answer, unknown)
            .unwrap();
        if expected.is_empty() {
            assert!(step.is_none(), "{code}");
        } else {
            let step = step.unwrap();
            assert_eq!(step.cells(), expected, "{code}");
            let proof = step.region_penalty.unwrap();
            assert_eq!(proof.ledger.rest(), rest, "{code}");
            assert_eq!(step.level, Some((shape_level(unknown) + rest as u8).min(9)));
            if code == "heyawake/3/4/74es1200g" {
                assert!(proof
                    .deductions
                    .iter()
                    .any(|d| d.lines + d.dead <= rest && d.floating > 0));
            }
            for deduction in proof.deductions {
                assert!(deduction.lines + deduction.dead + deduction.floating > rest);
            }
        }
    }
}

#[test]
fn unnumbered_rooms_are_never_included() {
    let board = Board::new(
        3,
        2,
        vec![true; 4],
        vec![true; 3],
        vec![Some(0), None, Some(0), Some(-1), Some(0), Some(0)],
    )
    .unwrap();
    let regions = Regions::new(&board);
    assert!(regions
        .regions
        .iter()
        .all(|region| region.rooms.iter().all(|&r| r != 1 && r != 3)));
    assert!(regions.regions.iter().any(|region| region.rooms.len() > 1));
}

#[test]
fn a_one_cell_wide_board_counts_both_opposite_edges() {
    let board = Board::new(1, 3, vec![], vec![true; 2], vec![Some(1), Some(0), Some(0)]).unwrap();
    let region = Region::new(&board, &[0]).unwrap();
    assert_eq!(region.rest0, 0);
    let answer = AnswerModel::new(&board);
    let step = region
        .evaluate(&answer, 1)
        .unwrap()
        .unwrap();
    assert_eq!(step.cells(), &[(0, Black)]);
}

#[test]
fn impossible_two_colours_are_a_contradiction() {
    // The interior three-cell room needs two blacks. A black in its centre
    // makes either colour of an end cell exceed the remaining budget.
    let mut vertical = vec![true; 12];
    vertical[5] = false;
    vertical[6] = false;
    let mut clues = vec![None; 13];
    clues[6] = Some(2);
    let board = Board::new(5, 3, vertical, vec![true; 10], clues).unwrap();
    let region = Region::new(&board, &[6]).unwrap();
    assert_eq!(region.rest0, 1);
    let mut answer = AnswerModel::new(&board);
    answer.set(7, Black).unwrap();
    assert!(region.evaluate(&answer, 2).is_err());
}
