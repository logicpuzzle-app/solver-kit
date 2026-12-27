// HashiController.ts, HashiBaseConstants.ts, Types.ts
mod ab;
mod board;
mod color_balance;
mod cut_edges;
mod diagonal_ab;
mod difficulty;
mod distributions;
mod end_evidence;
mod island;
pub mod labels;
mod num;
mod number_reasons;
mod parity_chain;
mod puzsq;
pub mod puzzlink;
mod rating;
mod rating_summary;
mod route_capacity;
pub mod search;
mod spanning_tree;
mod stars;
mod thinking_cost;
mod three_edge_cut;
mod trial_history;
mod trial_order;
mod white_hints;
mod wide_balance;
pub use difficulty::SearchCost;
pub use end_evidence::{EndComparison, EndSource};
pub use puzsq::puzsq_rating;
pub use puzzlink::{Board, Bridge, Island};
pub use rating::{
    rate, rate_checked, rate_checked_mode, rate_mode, Adjustment, History, Leader, Mode,
    PuzzleRating, Rating, State,
};
pub use rating_summary::{AbInfo, Explanation, Guarantee, ProofHints};
pub use search::{count_solutions, Count};
pub use stars::display_stars;
pub use trial_history::{TrialHistory, TrialRow};

pub(crate) const DIRS: [usize; 4] = [0, 1, 2, 3];
pub(crate) const NONE: usize = usize::MAX;
pub(crate) const OPP: [usize; 4] = [2, 3, 0, 1];
pub(crate) const NEXT: [usize; 4] = [1, 2, 3, 0];
pub(crate) const PREV: [usize; 4] = [3, 0, 1, 2];
pub(crate) type Draw = [i32; 4];
pub(crate) fn one(dir: usize, n: i32) -> Draw {
    std::array::from_fn(|d| if d == dir { n } else { 0 })
}
pub(crate) fn where_draw(f: impl FnMut(usize) -> bool) -> Draw {
    DIRS.map(f).map(i32::from)
}
pub(crate) fn blocked(dir: usize) -> Vec<Draw> {
    vec![one(dir, -1), one(OPP[dir], -1)]
}
pub(crate) fn insert<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) {
        v.push(x);
    }
}
