use super::*;
mod black_corner;
mod black_diagonal;
mod black_sandwich;
mod clue_corner;
mod clue_diagonal;
mod corner_read;
mod edge_saturation;
mod four_knight;
mod gap_triangles;
mod l_corner;
mod nested_trial;
mod one_corner;
mod one_knight;
mod rectangle;
mod reflection;
mod saturation;
mod short_read;
mod trial;
mod wall;
mod wall_black;
mod wall_clue;
mod white_chain;
mod white_divide;
pub(super) mod window;
mod zero;
mod zero_diagonal;
pub(super) static TECHNIQUES: [TechniqueInfo; 25] = [
    zero::INFO,
    saturation::INFO,
    edge_saturation::INFO,
    wall::INFO,
    reflection::INFO,
    zero_diagonal::INFO,
    clue_diagonal::INFO,
    black_diagonal::INFO,
    wall_black::INFO,
    black_corner::INFO,
    rectangle::INFO,
    white_chain::INFO,
    white_divide::INFO,
    wall_clue::INFO,
    l_corner::INFO,
    clue_corner::INFO,
    one_corner::INFO,
    black_sandwich::INFO,
    gap_triangles::INFO,
    one_knight::INFO,
    four_knight::INFO,
    corner_read::INFO,
    short_read::INFO,
    trial::INFO,
    nested_trial::INFO,
];

pub(super) use clue_corner::{clue_pairs, pair_support};

pub(super) fn geometry_technique(r: &Rule, a: &[u8]) -> TechniqueInfo {
    if reflection::applies(r, a) {
        reflection::INFO
    } else if white_chain::applies(r, a) {
        white_chain::INFO
    } else if r.kind == 2 && r.cells.len() == 3 {
        black_corner::INFO
    } else {
        [zero::INFO, saturation::INFO, wall::INFO, rectangle::INFO][r.kind]
    }
}

pub(super) fn display_geometry_technique(
    p: &Puzzle,
    id: TechniqueInfo,
    r: &Rule,
    a: &[u8],
    b: &[u8],
) -> TechniqueInfo {
    if id.id == saturation::INFO.id && edge_saturation::applies(p, r) {
        edge_saturation::INFO
    } else if id.id == white_chain::INFO.id && white_divide::applies(r, a, b) {
        white_divide::INFO
    } else if id.id == black_corner::INFO.id {
        black_corner::display(p, r, a, b)
    } else {
        id
    }
}

pub(super) fn clue_technique(p: &Puzzle, r: &Rule) -> TechniqueInfo {
    if one_corner::applies(p, r) {
        one_corner::INFO
    } else {
        clue_corner::INFO
    }
}

pub(super) const CORNER_READ: TechniqueInfo = corner_read::INFO;
pub(super) const SHORT_READ: TechniqueInfo = short_read::INFO;
pub(super) const TRIAL: TechniqueInfo = trial::INFO;
pub(super) const NESTED_TRIAL: TechniqueInfo = nested_trial::INFO;
pub(super) const ZERO: TechniqueInfo = zero::INFO;

type ShapeMaker = fn(&window::Shape<'_>) -> Option<window::Instance>;
const SHAPES: [ShapeMaker; 6] = [
    wall_clue::make,
    l_corner::make,
    black_sandwich::make,
    gap_triangles::make,
    one_knight::make,
    four_knight::make,
];
