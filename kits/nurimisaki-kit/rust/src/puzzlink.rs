//! Number16 encoding used by pzpr.
use crate::{Clue, Puzzle};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    PuzzleType,
    Variant,
    Width,
    Height,
    Dimensions,
    Digit,
    Overflow,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::PuzzleType => "invalid_puzzle_type",
                Self::Variant => "unsupported_variant",
                Self::Width => "invalid_width",
                Self::Height => "invalid_height",
                Self::Dimensions => "invalid_dimensions",
                Self::Digit => "invalid_digit",
                Self::Overflow => "body_overflow",
            }
        )
    }
}
impl std::error::Error for ParseError {}

pub fn parse(text: &str) -> Result<Puzzle, ParseError> {
    let text = text.trim();
    let body = if text.starts_with("nurimisaki/") {
        text
    } else {
        text.split_once('?').map_or(text, |(_, s)| s)
    };
    let mut parts = body.splitn(4, '/');
    if parts.next() != Some("nurimisaki") {
        return Err(ParseError::PuzzleType);
    }
    let width = parts.next().ok_or(ParseError::Width)?;
    if width.ends_with(':') {
        return Err(ParseError::Variant);
    }
    let w: usize = width.parse().map_err(|_| ParseError::Width)?;
    let h: usize = parts
        .next()
        .ok_or(ParseError::Height)?
        .parse()
        .map_err(|_| ParseError::Height)?;
    let n = w
        .checked_mul(h)
        .filter(|&n| n > 0)
        .ok_or(ParseError::Dimensions)?;
    let mut clues = Vec::new();
    clues
        .try_reserve_exact(n)
        .map_err(|_| ParseError::Dimensions)?;
    let body = parts.next().unwrap_or("").as_bytes();
    let mut pos = 0;
    while clues.len() < n && pos < body.len() {
        let ch = body[pos];
        if ch == b'/' || ch.is_ascii_whitespace() {
            break;
        }
        pos += 1;
        match ch {
            b'g'..=b'z' => {
                let ending = clues.len() + usize::from(ch - b'g' + 1);
                if ending > n {
                    return Err(ParseError::Overflow);
                }
                clues.resize(ending, Clue::None);
            }
            b'.' => clues.push(Clue::Unknown),
            b'0'..=b'9' | b'a'..=b'f' => {
                clues.push(Clue::Number((ch as char).to_digit(16).unwrap() as u16))
            }
            b'-' | b'+' => {
                let len = if ch == b'-' { 2 } else { 3 };
                let digits = body.get(pos..pos + len).ok_or(ParseError::Digit)?;
                if !digits.iter().all(u8::is_ascii_hexdigit) {
                    return Err(ParseError::Digit);
                }
                let value = u16::from_str_radix(
                    std::str::from_utf8(digits).map_err(|_| ParseError::Digit)?,
                    16,
                )
                .map_err(|_| ParseError::Digit)?;
                clues.push(Clue::Number(value));
                pos += len;
            }
            _ => return Err(ParseError::Digit),
        }
    }
    clues.resize(n, Clue::None);
    Ok(Puzzle::new(w, h, clues).unwrap())
}

pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut result = format!("nurimisaki/{}/{}/", p.w(), p.h());
    let mut run = 0;
    for &clue in p.clues() {
        if clue == Clue::None {
            run += 1;
            if run == 20 {
                result.push('z');
                run = 0;
            }
            continue;
        }
        if run > 0 {
            result.push(char::from(b'g' + run - 1));
            run = 0;
        }
        match clue {
            Clue::Unknown => result.push('.'),
            Clue::Number(n) if n < 16 => result.push(char::from_digit(n.into(), 16).unwrap()),
            Clue::Number(n) if n < 256 => result.push_str(&format!("-{n:02x}")),
            Clue::Number(n) => result.push_str(&format!("+{n:03x}")),
            Clue::None => unreachable!(),
        }
    }
    if run > 0 {
        result.push(char::from(b'g' + run - 1));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn number16() {
        let p = parse("https://puzz.link/p?nurimisaki/4/2/.-10+fff0j/extra text").unwrap();
        assert_eq!(p.clues()[1], Clue::Number(16));
        assert_eq!(p.clues()[2], Clue::Number(4095));
        assert_eq!(to_puzzlink(&p), "nurimisaki/4/2/.-10+fff0j");
        assert_eq!(
            parse("nurimisaki/4/2/. text").unwrap().clues()[7],
            Clue::None
        );
    }
    #[test]
    fn invalid() {
        for (s, e) in [
            ("akari/2/2/", ParseError::PuzzleType),
            ("nurimisaki/v:/2/2/", ParseError::Variant),
            ("nurimisaki/a/2/", ParseError::Width),
            ("nurimisaki/2/a/", ParseError::Height),
            ("nurimisaki/0/2/", ParseError::Dimensions),
            ("nurimisaki/2/2/z", ParseError::Overflow),
            ("nurimisaki/2/2/-g1", ParseError::Digit),
            ("nurimisaki/2/2/!", ParseError::Digit),
            ("nurimisaki/2/2/+12", ParseError::Digit),
        ] {
            assert_eq!(parse(s), Err(e));
        }
    }
}
