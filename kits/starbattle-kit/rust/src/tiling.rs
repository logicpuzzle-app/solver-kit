use super::board::stars;
use super::{
    App, Board, Cell, Context, Details, Emit, Mark, Reason, Scan, Technique, Unit, CROSS, OPEN,
    STAR,
};
use std::ops::Range;

// 空きのある位置を 2 本、1 本の順でまとめる。need より少ない塊で覆えたら矛盾。
// 分け方をすべてメモリに置かず、見つけた順に採点する。
fn split(
    slots: &[usize],
    need: usize,
    blocks: &mut Vec<Range<usize>>,
    visit: &mut impl FnMut(&[Range<usize>]) -> Scan,
) -> Scan {
    if slots.is_empty() {
        return visit(blocks);
    }
    if slots.len() > 2 * (need - blocks.len()) {
        return Ok(());
    }
    let c = slots[0];
    if slots.get(1) == Some(&(c + 1)) {
        blocks.push(c..c + 2);
        split(&slots[2..], need, blocks, visit)?;
        blocks.pop();
    }
    blocks.push(c..c + 1);
    split(&slots[1..], need, blocks, visit)?;
    blocks.pop();
    Ok(())
}

impl Board {
    // tiling は最も印の多い分け方を選び、enclose はすべての分け方を順に使う。
    pub fn covers(
        &self,
        s: &[i8],
        pair: &[Vec<Cell>],
        dir: Unit,
        mut visit: impl FnMut(&[Range<usize>]) -> Scan,
    ) -> Scan {
        let placed = stars(s, &pair[0]) + stars(s, &pair[1]);
        let need = (2 * self.k).saturating_sub(placed);
        if need == 0 {
            return Ok(());
        }
        let slots: Vec<_> = (0..pair[0].len())
            .filter(|&c| s[pair[0][c]] == OPEN || s[pair[1][c]] == OPEN)
            .collect();
        split(&slots, need, &mut Vec::new(), &mut |blocks| {
            if blocks.len() < need {
                return Err(self.contradiction(|| Context {
                    unit: Some(dir),
                    ..Context::new(
                        Reason::TilingTooFewBlocks {
                            need,
                            count: blocks.len(),
                        },
                        pair.concat(),
                    )
                }));
            }
            visit(blocks)
        })
    }

    // open は位置ごとに 2 本を交互にたどる。図に使う rect は各行（列）順。
    pub fn open_block(s: &[i8], pair: &[Vec<Cell>], range: Range<usize>) -> Vec<Cell> {
        range
            .flat_map(|c| [pair[0][c], pair[1][c]])
            .filter(|&i| s[i] == OPEN)
            .collect()
    }

    fn tiled_marks(&self, s: &[i8], pair: &[Vec<Cell>], cover: &[Range<usize>]) -> Vec<Mark> {
        let mut found = Vec::new();
        for range in cover {
            let block = Self::open_block(s, pair, range.clone());
            if block.len() == 1 {
                let i = block[0];
                if let Some((_, v)) = found.iter_mut().find(|(j, _)| *j == i) {
                    *v = STAR;
                } else {
                    found.push((i, STAR));
                }
                continue;
            }
            for &i in &self.near[block[0]] {
                if s[i] == OPEN
                    && !block.contains(&i)
                    && block.iter().all(|&j| self.touch(j, i))
                    && !found.iter().any(|&(j, _)| j == i)
                {
                    found.push((i, CROSS));
                }
            }
        }
        found
    }

    pub fn tiling(&self, s: &[i8], emit: &mut Emit) -> Scan {
        for (dir, lines) in self.lines() {
            for pair in lines.windows(2) {
                let mut found = Vec::new();
                let mut best = Vec::new();
                self.covers(s, pair, dir, |cover| {
                    let marks = self.tiled_marks(s, pair, cover);
                    if marks.len() > found.len() {
                        found = marks;
                        best = cover.to_vec();
                    }
                    Ok(())
                })?;
                if found.is_empty() {
                    continue;
                }
                let blocks = best
                    .into_iter()
                    .map(|r| [&pair[0][r.clone()], &pair[1][r]].concat())
                    .collect();
                if emit(App {
                    id: Technique::Tiling,
                    found,
                    details: Details {
                        focus: pair.concat(),
                        blocks: Some(blocks),
                        ..Details::default()
                    },
                }) {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}
