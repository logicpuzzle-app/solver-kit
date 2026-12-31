mod board;
mod puzsq;
pub mod puzzlink;
mod search;
mod solution;
mod solver;
mod visibility;
pub use board::{Clue, Puzzle, Rect};
pub use puzsq::puzsq_rating;
pub use search::{count_solutions, Count};
pub use solution::{check_solution, solution_owner, RuleError};
pub use solver::{solve, summary, techniques, Limits, Solved, State, Step, Summary, TechniqueInfo};
pub const DIFFICULTY_VERSION: u32 = 1;

pub const MAX_CELLS: usize = 65_536;

fn candidate_limit(cells: usize, original: usize, per_cell: usize) -> usize {
    if cells <= 4096 {
        original
    } else {
        original.max(cells * per_cell)
    }
}
