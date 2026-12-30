//! Difficulty of the explanations actually used, independent of search order.
use crate::Solved;
use serde::Serialize;
use std::collections::BTreeMap;

/// Provisional human difficulty. None means ungraded, never zero stars.
pub fn technique_stars(id: &str) -> Option<u8> {
    match id {
        "gate_escape" | "gate_route" => Some(5),
        "required_gate" => Some(2),
        "diagonal_gate" => Some(4),
        "hole_two" | "white_bend" | "double_hit" | "number_wall" => Some(3),
        "unavoidable_hit" | "number_diagonal" | "three_turn" => Some(4),
        "three_square" => Some(5),
        "three_partial" => Some(4),
        "corner_wall" | "corner_near" => Some(3),
        "corner_capes" | "corner_inset" | "corner_pair" | "corner_diagonal" => Some(4),
        _ => None,
    }
}

/// Only graded IDs appearing in the public solution trace are included.
#[derive(Debug, Serialize)]
pub struct TechniqueDifficulty {
    pub stars: BTreeMap<&'static str, u8>,
    pub peak: Option<u8>,
}

impl TechniqueDifficulty {
    /// Supply a custom mapping to evaluate a different scale without solving again.
    pub fn from_trace(solved: &Solved, grade: impl Fn(&str) -> Option<u8>) -> Self {
        let mut stars = BTreeMap::new();
        for step in &solved.steps {
            if let Some(n @ 1..=5) = grade(step.technique) {
                stars.insert(step.technique, n);
            }
        }
        Self {
            peak: stars.values().copied().max(),
            stars,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{patterns, Clue, Limits, Puzzle};

    #[test]
    fn grade_only_adopted_steps_and_allow_overrides() {
        for info in &patterns::techniques()[22..] {
            assert!(matches!(technique_stars(info.id), Some(3..=5)));
        }
        let mut clues = vec![Clue::None; 81];
        clues[22] = Clue::Number(3);
        let p = Puzzle::new(9, 9, clues).unwrap();
        let run = |max_tier| {
            patterns::solve(
                &p,
                &Limits {
                    max_tier,
                    ..Default::default()
                },
            )
        };
        let early = TechniqueDifficulty::from_trace(&run(1), technique_stars);
        assert_eq!(early.peak, None);
        let solved = run(2);
        let report = TechniqueDifficulty::from_trace(&solved, technique_stars);
        assert_eq!(report.stars["number_wall"], 3);
        assert_eq!(report.peak, Some(3));
        let custom =
            TechniqueDifficulty::from_trace(&solved, |id| (id == "number_wall").then_some(5));
        assert_eq!(custom.peak, Some(5));
        assert_eq!(solved.tier, 2);
        assert_eq!(
            TechniqueDifficulty::from_trace(&solved, |_| Some(6)).peak,
            None
        );
    }
}
