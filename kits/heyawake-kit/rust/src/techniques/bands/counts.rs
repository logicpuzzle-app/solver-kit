//! 走査中の部屋だけに黒数の桁を割り当てる。部屋の最後のマスで数字を
//! 検査したらその桁を空け、以後の部屋で再利用する。

use crate::answer_model::AnswerModel;
use crate::board::Board;

#[derive(Default, Clone, Copy)]
pub(super) struct Counter {
    shift: u32,
    mask: u64,
    min: u64,
    max: u64,
    end: bool,
}

impl Counter {
    pub(super) fn advance(&self, counts: u64, black: bool) -> Option<u64> {
        if self.mask == 0 {
            return Some(counts);
        }
        let count = ((counts & self.mask) >> self.shift) + u64::from(black);
        if count < self.min || count > self.max {
            return None;
        }
        let rest = counts & !self.mask;
        Some(if self.end {
            rest
        } else {
            rest | (count << self.shift)
        })
    }
}

pub(super) fn prepare(
    board: &Board,
    model: &AnswerModel,
    cells: &[usize],
    w: usize,
) -> Option<Vec<Counter>> {
    let mut pos = vec![None; board.cell_count()];
    for (i, &cell) in cells.iter().enumerate() {
        pos[cell] = Some(i);
    }
    let mut used = vec![0u64; cells.len()];
    let mut result = vec![Counter::default(); cells.len()];
    for (id, clue) in board.clue_rooms() {
        let mut inside = Vec::new();
        let mut lo = clue;
        let mut hi = clue;
        for &cell in &board.room(id).cells {
            if let Some(i) = pos[cell] {
                inside.push(i);
            } else {
                // 帯の外の未確定マスはどれだけ黒になってもよいとして幅を持たせる。
                lo -= i32::from(!model.is_white(cell));
                hi -= i32::from(model.is_black(cell));
            }
        }
        if inside.is_empty() || (lo <= 0 && hi >= inside.len() as i32) {
            continue;
        }
        inside.sort_unstable();
        let first = inside[0];
        let last = *inside.last()?;
        let bits = (64 - (hi.max(0) as u64).leading_zeros()).max(1);
        let busy = used[first..=last].iter().fold(0, |a, b| a | b);
        let ones = (1u64 << bits) - 1;
        let shift = (0..=64 - bits).find(|s| (ones << s) & busy == 0)?;
        let mask = ones << shift;
        for occupied in &mut used[first..=last] {
            *occupied |= mask;
        }
        // この先の黒数の上限。縦・横それぞれ、連続する候補を隣同士で組にする。
        let mut row_next = None;
        let mut col_next = vec![None; w];
        let (mut horizontal, mut vertical, mut fixed) = (0, 0, 0);
        for i in inside.into_iter().rev() {
            let cell = cells[i];
            let max = hi - fixed;
            let min = (lo - horizontal.min(vertical)).max(0);
            result[i] = Counter {
                shift,
                mask,
                min: if max < 0 { 1 } else { min as u64 },
                max: max.max(0) as u64,
                end: i == last,
            };
            fixed += i32::from(model.is_black(cell));
            if !model.is_white(cell) {
                if i % w + 1 == w || row_next != Some(i + 1) {
                    horizontal += 1;
                    row_next = Some(i);
                }
                if col_next[i % w] != Some(i + w) {
                    vertical += 1;
                    col_next[i % w] = Some(i);
                }
            }
        }
    }
    Some(result)
}
