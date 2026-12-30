use crate::{Clue, Puzzle};
pub fn parse(text: &str) -> Result<Puzzle, String> {
    let text = text.trim();
    let text = if text.starts_with("dbchoco/") {
        text
    } else {
        text.split_once('?').map_or(text, |(_, s)| s)
    };
    let mut parts = text.splitn(4, '/');
    if parts.next() != Some("dbchoco") {
        return Err("invalid kind".into());
    }
    let dimension = |s: Option<&str>| {
        s.and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .ok_or("invalid dimension".to_string())
    };
    let w = dimension(parts.next())?;
    let h = dimension(parts.next())?;
    let n = w
        .checked_mul(h)
        .filter(|&n| n <= 1_000_000)
        .ok_or("board too large")?;
    let mut chars = parts
        .next()
        .unwrap_or("")
        .chars()
        .take_while(|c| *c != '/' && !c.is_whitespace());
    let mut gray = Vec::with_capacity(n);
    for _ in 0..n.div_ceil(5) {
        let v = chars
            .next()
            .map(|c| c.to_digit(32).ok_or("invalid color"))
            .transpose()?
            .unwrap_or(0);
        for bit in [16, 8, 4, 2, 1] {
            if gray.len() < n {
                gray.push(v & bit != 0)
            }
        }
    }
    let mut clues = vec![Clue::None; n];
    let mut i = 0;
    while i < n {
        let Some(c) = chars.next() else { break };
        let (digits, offset) = match c {
            '0'..='9' | 'a'..='f' => {
                clues[i] = Clue::Number(c.to_digit(16).unwrap());
                i += 1;
                continue;
            }
            '.' => {
                clues[i] = Clue::Unknown;
                i += 1;
                continue;
            }
            'g'..='z' => {
                i += c as usize - 'g' as usize + 1;
                continue;
            }
            '-' => (2, 0),
            '+' => (3, 0),
            '=' => (3, 4096),
            '%' | '@' => (3, 8192),
            '*' => (4, 12240),
            '$' => (5, 77776),
            _ => return Err("invalid clue".into()),
        };
        let mut v = 0;
        for _ in 0..digits {
            v = v * 16
                + chars
                    .next()
                    .and_then(|c| c.to_digit(16))
                    .ok_or("invalid extended clue")?;
        }
        clues[i] = Clue::Number(v + offset);
        i += 1;
    }
    Puzzle::new(w, h, gray, clues).ok_or("invalid board".into())
}
pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut s = format!("https://puzz.link/p?dbchoco/{}/{}/", p.w(), p.h());
    for five in p.gray().chunks(5) {
        let v = five
            .iter()
            .enumerate()
            .map(|(i, &b)| if b { 16 >> i } else { 0 })
            .sum();
        s.push(char::from_digit(v, 32).unwrap());
    }
    let mut skip = 0;
    for &clue in p.clues() {
        if clue == Clue::None {
            skip += 1;
            if skip < 20 {
                continue;
            }
        }
        if skip > 0 {
            s.push(char::from_digit(15 + skip, 36).unwrap());
            skip = 0;
        }
        match clue {
            Clue::None => {}
            Clue::Unknown => s.push('.'),
            Clue::Number(n) => s.push_str(&match n {
                0..=15 => format!("{n:x}"),
                16..=255 => format!("-{n:02x}"),
                256..=4095 => format!("+{n:03x}"),
                4096..=8191 => format!("={:03x}", n - 4096),
                8192..=12239 => format!("@{:03x}", n - 8192),
                12240..=77775 => format!("*{:04x}", n - 12240),
                _ => format!("${:05x}", n - 77776),
            }),
        }
    }
    if skip > 0 {
        s.push(char::from_digit(15 + skip, 36).unwrap())
    }
    s
}
