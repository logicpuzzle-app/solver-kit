//! Nurimisaki. Cell indices are row-major, starting at zero.
mod board;
mod puzsq;
pub mod puzzlink;
mod search;
mod solution;
mod solver;
mod techniques;

pub use board::{Clue, Puzzle};
pub use puzsq::puzsq_rating;
pub use search::{count_solutions, Count};
pub use solution::{check_solution, RuleError};
pub use solver::{solve, summary, End, Limits, Solved, State, Step, Summary};
pub use techniques::{techniques, TechniqueInfo};

pub const DIFFICULTY_VERSION: u32 = 1;
