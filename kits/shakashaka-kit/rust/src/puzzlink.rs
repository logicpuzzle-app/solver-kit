//! Number4 encoding used by pzpr.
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
    let mut parts = text.split_once('?').map_or(text, |(_, s)| s).splitn(4, '/');
    if parts.next() != Some("shakashaka") {
        return Err(ParseError::PuzzleType);
    }
    let w = parts.next().ok_or(ParseError::Width)?;
    if w.contains(':') {
        return Err(ParseError::Variant);
    }
    let w: usize = w.parse().map_err(|_| ParseError::Width)?;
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
    for ch in parts.next().unwrap_or("").bytes() {
        if clues.len() == n || ch == b'/' || ch.is_ascii_whitespace() {
            break;
        }
        let (clue, skip) = match ch {
            b'.' => (Some(Clue::Unknown), 0),
            b'0'..=b'9' | b'a'..=b'e' => {
                let v = (ch as char).to_digit(16).unwrap();
                (Some(Clue::Number((v % 5) as u16)), (v / 5) as usize)
            }
            b'g'..=b'z' => (None, (ch - b'g' + 1) as usize),
            _ => return Err(ParseError::Digit),
        };
        if let Some(c) = clue {
            clues.push(c)
        }
        if clues.len() + skip > n && clue.is_none() {
            return Err(ParseError::Overflow);
        }
        // pzpr pads a final numbered clue with up to two implicit whites.
        clues.resize((clues.len() + skip).min(n), Clue::None);
    }
    clues.resize(n, Clue::None);
    Ok(Puzzle::new(w, h, clues).unwrap())
}
pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut s = format!("shakashaka/{}/{}/", p.w(), p.h());
    let mut i = 0;
    while i < p.len() {
        match p.clues()[i] {
            Clue::Unknown => {
                s.push('.');
                i += 1;
            }
            Clue::Number(n) => {
                let skip = (1..=2)
                    .take_while(|&k| p.clues().get(i + k).is_none_or(|&c| c == Clue::None))
                    .count();
                s.push(char::from_digit(n as u32 + 5 * skip as u32, 16).unwrap());
                i += 1 + skip;
            }
            Clue::None => {
                let run = p.clues()[i..]
                    .iter()
                    .take(20)
                    .take_while(|&&c| c == Clue::None)
                    .count();
                s.push((b'g' + run as u8 - 1) as char);
                i += run;
            }
        }
    }
    s
}
