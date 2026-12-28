use super::*;
pub(super) mod black_cut;
pub(super) mod contacts;
pub(super) mod neighbour;
pub(super) mod reach;
pub(super) mod read;
pub(super) mod room_common;
pub(super) mod room_exact;
pub(super) mod room_full;
pub(super) mod room_pair;
pub(super) mod room_partition;
pub(super) mod same_shape;
pub(super) mod shape_exit;
pub(super) mod square;
pub(super) mod square_pair;
pub(super) mod trial;

pub(super) mod nested_trial;
pub(super) mod read_connect;
pub(super) mod read_room;
pub(super) mod read_shape;
pub(super) mod read_square;
pub(super) mod short_read;

#[cfg(test)]
fn assert_step(url: &str, id: &str, black: &[usize], white: &[usize]) {
    let puzzle = crate::puzzlink::parse(url).unwrap();
    let result = solve(&puzzle, &Limits::default());
    let step = result
        .steps
        .iter()
        .find(|s| s.technique == id && s.black == black && s.white == white)
        .unwrap_or_else(|| panic!("{id}: expected {black:?} {white:?}"));
    if id.starts_with("read_") || id == "short_read" {
        assert!((1..=3).contains(&step.rounds.unwrap()));
        assert!(step
            .assumed
            .iter()
            .chain(&step.chain)
            .all(|&(i, _)| step.focus.contains(&i)));
    }
}
