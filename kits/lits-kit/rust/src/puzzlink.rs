use crate::Puzzle;
pub fn parse(text: &str) -> Result<Puzzle, String> {
    let text = text.trim();
    let text = if text.starts_with("lits/") {
        text
    } else {
        text.split_once('?').map_or(text, |(_, s)| s)
    };
    let mut parts = text.splitn(4, '/');
    if parts.next() != Some("lits") {
        return Err("invalid kind".into());
    }
    let dim = |s: Option<&str>| {
        s.and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .ok_or("invalid dimension".to_string())
    };
    let w = dim(parts.next())?;
    let h = dim(parts.next())?;
    w.checked_mul(h)
        .filter(|&n| n <= 1_000_000)
        .ok_or("board too large")?;
    let mut chars = parts
        .next()
        .unwrap_or("")
        .chars()
        .take_while(|c| *c != '/' && !c.is_whitespace());
    let mut read = |n: usize| -> Result<Vec<bool>, String> {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n.div_ceil(5) {
            let a = match chars.next() {
                Some(c) => c.to_digit(32).ok_or("invalid border")?,
                None => 0,
            };
            for b in [16, 8, 4, 2, 1] {
                if v.len() < n {
                    v.push(a & b != 0);
                }
            }
        }
        Ok(v)
    };
    Puzzle::new(w, h, read((w - 1) * h)?, read(w * (h - 1))?).ok_or("invalid board".into())
}
pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut s = format!("https://puzz.link/p?lits/{}/{}/", p.w(), p.h());
    for v in [&p.vertical, &p.horizontal] {
        for chunk in v.chunks(5) {
            let a = chunk
                .iter()
                .enumerate()
                .map(|(i, &b)| if b { 16 >> i } else { 0 })
                .sum();
            s.push(char::from_digit(a, 32).unwrap());
        }
    }
    s
}
