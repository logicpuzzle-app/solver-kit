//! U1 が出力する、1 行に 1 オブジェクトの形の表を読む。
use std::collections::HashMap;
use std::sync::OnceLock;

use super::{CellState, Point, ShapeKey};

pub(in crate::human) struct Reference {
    pub placements: Option<usize>,
    pub tier: Option<String>,
    pub forced: HashMap<Point, CellState>,
}

type Table = HashMap<String, Reference>;
static TABLE: OnceLock<Result<Table, String>> = OnceLock::new();

pub(super) fn table() -> Result<&'static Table, &'static str> {
    TABLE.get_or_init(load).as_ref().map_err(String::as_str)
}

fn load() -> Result<Table, String> {
    let mut rows = Table::new();
    for (at, line) in include_str!("shapes.jsonl").lines().enumerate() {
        let (key, row) = parse(line)
            .ok_or_else(|| format!("shapes.jsonl:{}: 形の表の行を読めません", at + 1))?;
        if rows.insert(key.to_owned(), row).is_some() {
            return Err(format!("shapes.jsonl:{}: 鍵が重複しています", at + 1));
        }
    }
    if rows.is_empty() {
        return Err("形の表に行がありません".into());
    }
    Ok(rows)
}

fn parse(line: &str) -> Option<(&str, Reference)> {
    let (key, tail) = line
        .strip_prefix("{\"key\":")?
        .split_once(",\"placements\":")?;
    let (placements, tail) = tail.split_once(",\"inside\":")?;
    let (inside, tail) = tail.split_once(",\"halo\":")?;
    let (halo, tier) = tail.split_once(",\"tier\":")?;
    let tier = tier.strip_suffix('}')?;
    let mut forced = HashMap::new();
    if inside != "null" {
        let body = inside.strip_prefix('[')?.strip_suffix(']')?;
        for (y, row) in body.split(',').enumerate() {
            for (x, byte) in unquote(row)?.bytes().enumerate() {
                match byte {
                    b'.' | b'#' => {
                        forced.insert((x as i32, y as i32), state(byte)?);
                    }
                    b'?' => {}
                    _ => return None,
                }
            }
        }
    }
    if !matches!(halo, "null" | "[]") {
        let body = halo.strip_prefix("[{")?.strip_suffix("}]")?;
        for cell in body.split("},{") {
            let (x, cell) = cell.strip_prefix("\"x\":")?.split_once(",\"y\":")?;
            let (y, colour) = cell.split_once(",\"state\":")?;
            forced.insert(
                (x.parse().ok()?, y.parse().ok()?),
                state(*unquote(colour)?.as_bytes().first()?)?,
            );
        }
    }
    let optional = |field: &str| {
        if field == "null" {
            Some(None)
        } else {
            Some(Some(unquote(field)?.to_owned()))
        }
    };
    Some((
        key,
        Reference {
            placements: if placements == "null" {
                None
            } else {
                Some(placements.parse().ok()?)
            },
            forced,
            tier: optional(tier)?,
        },
    ))
}

fn unquote(value: &str) -> Option<&str> {
    value.strip_prefix('"')?.strip_suffix('"')
}

fn state(byte: u8) -> Option<CellState> {
    match byte {
        b'.' => Some(CellState::White),
        b'#' => Some(CellState::Black),
        _ => None,
    }
}

pub(in crate::human) fn lookup(key: &ShapeKey) -> Option<&'static Reference> {
    table().ok()?.get(&key.json())
}
