use crate::{Clue, Puzzle};

pub fn parse(text: &str) -> Result<Puzzle, String> {
    let text = text.trim();
    let text = if text.starts_with("shikaku/") {
        text
    } else {
        text.split_once('?').map_or(text, |(_, s)| s)
    };
    let mut parts = text.splitn(4, '/');
    if parts.next() != Some("shikaku") {
        return Err("invalid kind".into());
    }
    let dimension = |s: Option<&str>| {
        s.and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .ok_or("invalid dimension")
    };
    let w = dimension(parts.next())?;
    let h = dimension(parts.next())?;
    let n = w
        .checked_mul(h)
        .filter(|&n| n <= 1_000_000)
        .ok_or("board too large")?;
    let mut clues = vec![None; n];
    let mut chars = parts
        .next()
        .unwrap_or("")
        .chars()
        .take_while(|c| *c != '/' && !c.is_whitespace());
    let mut i = 0;
    while i < n {
        let Some(c) = chars.next() else { break };
        let (digits, offset) = match c {
            '0'..='9' | 'a'..='f' => {
                let v = c.to_digit(16).unwrap();
                if v == 0 {
                    return Err("zero clue".into());
                }
                clues[i] = Some(Clue::Number(v));
                i += 1;
                continue;
            }
            '.' => {
                clues[i] = Some(Clue::Unknown);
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
        if v + offset == 0 {
            return Err("zero clue".into());
        }
        clues[i] = Some(Clue::Number(v + offset));
        i += 1;
    }
    Puzzle::new(w, h, clues).ok_or("invalid board".into())
}
pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut s = format!("https://puzz.link/p?shikaku/{}/{}/", p.w(), p.h());
    let mut skip = 0;
    for &clue in p.clues() {
        if clue.is_none() {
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
            None => {}
            Some(Clue::Unknown) => s.push('.'),
            Some(Clue::Number(n)) => s.push_str(&match n {
                1..=15 => format!("{n:x}"),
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
        s.push(char::from_digit(15 + skip, 36).unwrap());
    }
    if s.ends_with('.') {
        s.push('/');
    }
    s
}
