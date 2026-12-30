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
        super::solver::solve_impl(p, limits, true, false)
    }

    pub fn techniques() -> &'static [TechniqueInfo] {
        &super::techniques::all_techniques()[..super::techniques::gates::INDEX]
    }

    pub fn summary(p: &Puzzle, solved: &Solved) -> Summary {
        super::solver::summarize(p, solved, techniques())
    }
}

/// Optional required crossings, with or without the extra local deductions.
pub mod gates {
    pub use super::techniques::gates::escape::{solve_with_work, ExitCase, GateReport, RoomRead};
    /// Includes the two tier-8 route techniques, in summary slot order.
    pub fn deep_techniques() -> &'static [TechniqueInfo] {
        super::techniques::all_techniques()
    }
    use super::{Limits, Puzzle, Solved, Summary, TechniqueInfo};
    pub fn solve(p: &Puzzle, limits: &Limits, patterns: bool) -> Solved {
        super::solver::solve_impl(p, limits, patterns, true)
    }
    /// Fixed-width summary for solve_with_work, even if no gate was used.
    pub fn deep_summary(p: &Puzzle, solved: &Solved) -> Summary {
        super::solver::summarize(p, solved, deep_techniques())
    }
    /// Keeps the pattern slots even when those techniques are disabled.
    pub fn techniques() -> &'static [TechniqueInfo] {
        &super::techniques::all_techniques()[..super::techniques::gates::INDEX + 2]
    }
    pub fn summary(p: &Puzzle, solved: &Solved) -> Summary {
        super::solver::summarize(p, solved, techniques())
    }
}
