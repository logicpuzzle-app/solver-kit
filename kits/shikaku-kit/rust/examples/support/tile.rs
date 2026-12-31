use shikaku_kit::{puzzlink, Puzzle};

pub fn tile(id: &str, across: usize, down: usize) -> Option<Puzzle> {
    let url = include_str!("../../../testdata/own.tsv")
        .lines()
        .chain(include_str!("../../../testdata/own-extra.tsv").lines())
        .filter_map(|line| line.split_once('\t'))
        .find(|&(name, _)| name == id)?
        .1;
    let base = puzzlink::parse(url).ok()?;
    let w = base.w().checked_mul(across)?;
    let h = base.h().checked_mul(down)?;
    let mut clues = Vec::with_capacity(w.checked_mul(h)?);
    for y in 0..h {
        let start = (y % base.h()) * base.w();
        for _ in 0..across {
            clues.extend_from_slice(&base.clues()[start..start + base.w()]);
        }
    }
    Puzzle::new(w, h, clues)
}
