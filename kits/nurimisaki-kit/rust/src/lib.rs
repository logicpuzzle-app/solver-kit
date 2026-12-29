//! Nurimisaki. Cell indices are row-major, starting at zero.
mod board;
mod puzsq;
mod stars;
pub use stars::{technique_stars, TechniqueDifficulty};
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

pub const DIFFICULTY_VERSION: u32 = 2;

/// Extra local deductions. The existing rating model was fitted without them.
pub mod patterns {
    use super::{Limits, Puzzle, Solved, Summary, TechniqueInfo};

    pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
        super::solver::solve_impl(p, limits, true)
    }

    pub fn techniques() -> &'static [TechniqueInfo] {
        super::techniques::all_techniques()
    }

    pub fn summary(p: &Puzzle, solved: &Solved) -> Summary {
        super::solver::summarize(p, solved, techniques())
    }
}
