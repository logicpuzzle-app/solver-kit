use super::*;
mod clue_corner;
mod corner_read;
mod edge_saturation;
mod nested_trial;
mod one_corner;
mod rectangle;
mod reflection;
mod saturation;
mod short_read;
mod trial;
mod wall;
mod white_chain;
mod white_divide;
mod zero;
pub(super) static TECHNIQUES: [TechniqueInfo; 14] = [
    zero::INFO,
    saturation::INFO,
    edge_saturation::INFO,
    wall::INFO,
    reflection::INFO,
    rectangle::INFO,
    white_chain::INFO,
    white_divide::INFO,
    clue_corner::INFO,
    one_corner::INFO,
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
