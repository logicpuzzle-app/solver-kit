use super::*;
pub(super) mod block_done;
mod bridges;
pub(super) mod clue_join;
pub(super) mod clue_packing;
pub(super) mod color_balance;
pub(super) mod color_full;
pub(super) mod corner_three;
pub(super) mod domino_pair;
pub(super) mod leftover;
pub(super) mod need_partner;
pub(super) mod nested_trial;
pub(super) mod number_differ;
pub(super) mod one_exit;
pub(super) mod partner_matching;
pub(super) mod reach;
pub(super) mod read;
pub(super) mod same_block;
pub(super) mod shape_allocation;
pub(super) mod shape_chain;
pub(super) mod shape_contact;
pub(super) mod shape_copy;
pub(super) mod shape_correspondence;
pub(super) mod shape_list;
pub(super) mod shape_overlap;
pub(super) mod shape_pair;
pub(super) mod shape_partial;
pub(super) mod shape_support;
pub(super) mod size_match;
pub(super) mod square_four;
pub(super) mod straight_three;
pub(super) mod trial;
pub(super) mod two_tiles;

#[cfg(test)]
mod fixtures {
    use super::*;
    pub(super) fn puzzle(w: usize, h: usize, gray: &[bool], numbers: &[(usize, u32)]) -> Puzzle {
        let mut clues = vec![crate::Clue::None; w * h];
        for &(i, n) in numbers {
            clues[i] = crate::Clue::Number(n)
        }
        Puzzle::new(w, h, gray.to_vec(), clues).unwrap()
    }
    pub(super) fn budget() -> Budget {
        Budget {
            work: 0,
            limit: 1_000_000,
        }
    }
}
pub(super) mod leftover_shape;

pub(super) mod long_read;
pub(super) mod partner_moves;
