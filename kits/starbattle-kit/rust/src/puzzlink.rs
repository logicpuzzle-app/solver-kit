//! Star Battle URLs use two independently padded groups of border bits.
use crate::Puzzle;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    PuzzleType,
    Variant,
    Width,
    Height,
    NotSquare,
    Dimensions,
    Stars,
    StarRange,
    ShortBorders,
    BorderDigit,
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
                Self::NotSquare => "not_square",
                Self::Dimensions => "invalid_dimensions",
                Self::Stars => "invalid_k",
                Self::StarRange => "invalid_k_range",
                Self::ShortBorders => "short_borders",
                Self::BorderDigit => "invalid_border_digit",
            }
        )
    }
}
impl std::error::Error for ParseError {}

pub fn parse(text: &str) -> Result<Puzzle, ParseError> {
    let text = text.trim();
    let body = if text.starts_with("starbattle/") {
        text
    } else {
        text.split_once('?').map_or(text, |(_, body)| body)
    };
    let mut parts = body.splitn(5, '/');
    if parts.next() != Some("starbattle") {
        return Err(ParseError::PuzzleType);
    }
    let width = parts.next().ok_or(ParseError::Width)?;
    if width.ends_with(':') {
        return Err(ParseError::Variant);
    }
    let w: i128 = width.parse().map_err(|_| ParseError::Width)?;
    let h: i128 = parts
        .next()
        .ok_or(ParseError::Height)?
        .parse()
        .map_err(|_| ParseError::Height)?;
    let k: i128 = parts
        .next()
        .ok_or(ParseError::Stars)?
        .parse()
        .map_err(|_| ParseError::Stars)?;
    if w < 1 || h < 1 {
        return Err(ParseError::Dimensions);
    }
    if w != h {
        return Err(ParseError::NotSquare);
    }
    let w = usize::try_from(w).map_err(|_| ParseError::Dimensions)?;
    let h = w;
    if w.checked_mul(h).and_then(|n| n.checked_mul(2)).is_none() {
        return Err(ParseError::Dimensions);
    }
    let k = usize::try_from(k).map_err(|_| ParseError::StarRange)?;
    if k == 0 || k > w.div_ceil(2) {
        return Err(ParseError::StarRange);
    }
    let edges = (w - 1) * h;
    let chars = edges.div_ceil(5);
    let body = parts.next().unwrap_or("").as_bytes();
    if body.len() < 2 * chars {
        return Err(ParseError::ShortBorders);
    }
    let mut borders = Vec::new();
    for group in [0, 1] {
        for (i, &ch) in body[group * chars..(group + 1) * chars].iter().enumerate() {
            let digit = match ch {
                b'0'..=b'9' => ch - b'0',
                b'a'..=b'v' => ch - b'a' + 10,
                b'/' | b' ' | b'\t' | b'\n' | b'\r' => return Err(ParseError::ShortBorders),
                _ => return Err(ParseError::BorderDigit),
            };
            for bit in 0..5.min(edges - i * 5) {
                borders.push((digit >> (4 - bit)) & 1);
            }
        }
    }
    Ok(Puzzle::new(h, w, k, borders))
}

pub fn to_puzzlink(p: &Puzzle) -> String {
    let mut url = format!("starbattle/{}/{}/{}/", p.w(), p.h(), p.k());
    let borders = p.borders();
    let (horizontal, vertical) = borders.split_at((p.w() - 1) * p.h());
    for group in [horizontal, vertical] {
        for chunk in group.chunks(5) {
            let digit = chunk
                .iter()
                .enumerate()
                .fold(0, |n, (i, bit)| n | (bit << (4 - i)));
            url.push(char::from_digit(digit as u32, 32).unwrap());
        }
    }
    url
}
