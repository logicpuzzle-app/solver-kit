//! スターバトルのヒント探索。盤面の添字は左上から行優先。
mod bands;
mod board;
pub mod count;
pub mod puzsq;
pub mod puzzlink;
pub mod solve;
pub use count::{count_solutions, Count};
pub use puzsq::{puzsq_rating, step_points};
pub use solve::{
    solve, solve_with_explain, solve_within, summary, Solved, State, StepRecord, Summary,
};
pub const DIFFICULTY_VERSION: u32 = 1;
mod bounds;
mod enclose;
mod explain;
mod overlap;
mod remainder;
mod search;
mod techniques;
mod tiling;

use std::collections::BTreeMap;

#[cfg(feature = "wasm")]
use serde::Deserialize;
use serde::Serialize;
#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

use board::Board;
pub use board::Puzzle;
use explain::{Context, Contradiction, Explanation, Reason};
pub use search::clear_cache;

pub type Cell = usize;
pub type Mark = (Cell, i8);
pub const OPEN: i8 = -1;
pub const CROSS: i8 = 0;
pub const STAR: i8 = 1;
const WAY_LIMIT: usize = 20_000;

#[cfg(feature = "wasm")]
#[derive(Deserialize)]
struct Input {
    p: Puzzle,
    shade: Vec<Option<i8>>,
    answer: Option<Vec<Option<i8>>>,
    budget: Option<f64>,
    #[serde(default)]
    explain: bool,
}

// 宣言順に探索する。シリアライズ名は表示・計測でも使う手筋の ID。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Technique {
    Around,
    Full,
    Last,
    Placements,
    Band,
    Block,
    Tiling,
    Reserve,
    Count,
    Remainder,
    Enclose,
    Bounds,
    Overlap,
    Trial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Row,
    Col,
    Room,
    Enclosure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Via {
    Near,
    Row,
    Col,
}

// band・reserve・count は真偽値、remainder は束に収まる部屋の数（0 も含む）。
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Whole {
    InBand(bool),
    Count(usize),
}

// false、0、空配列は省かず、未指定だけを省く。
#[derive(Clone, Default, Serialize)]
pub struct Details {
    focus: Vec<Cell>,
    rooms: Vec<Cell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<Unit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    need: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dir: Option<Unit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    whole: Option<Whole>,
    // 逆向きの余りでは、束に掛かる部屋の合計から束の分を引く。
    #[serde(skip_serializing_if = "Option::is_none")]
    span: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocks: Option<Vec<Vec<Cell>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    via: Option<Vec<Via>>,
    #[serde(flatten)]
    enclosed: Option<Box<enclose::Enclosed>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chain: Option<Vec<bounds::Link>>,
    // 再検査には帯の組だけを残し、説明用のマスは返す手にだけ付ける。
    #[serde(skip)]
    overlap: Option<Box<overlap::Overlap>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assumed: Option<i8>,
    #[serde(flatten)]
    explanation: Option<Box<Explanation>>,
}

#[derive(Clone)]
struct App {
    id: Technique,
    // 発見順を保つ。目標の印を選び、手順をさかのぼってから出力時にだけ並べ替える。
    found: Vec<Mark>,
    details: Details,
}

impl App {
    fn covers(&self, must: &[Mark]) -> bool {
        must.iter().all(|mark| self.found.contains(mark))
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Reply {
    Done {
        done: bool,
    },
    Wrong {
        wrong: Vec<Cell>,
    },
    Hint {
        technique: Option<Technique>,
        cells: Vec<Cell>,
        values: BTreeMap<Cell, i8>,
        #[serde(flatten)]
        details: Box<Details>,
    },
}

impl Reply {
    fn hint(technique: Option<Technique>, found: Vec<Mark>, details: Details) -> Self {
        // 返却するマス番号は昇順。
        let values: BTreeMap<_, _> = found.into_iter().collect();
        Self::Hint {
            technique,
            cells: values.keys().copied().collect(),
            values,
            details: Box::new(details),
        }
    }
}

// true が返った時点で手筋の列挙を打ち切る。
type Emit<'a> = dyn FnMut(App) -> bool + 'a;
type Scan = Result<(), Contradiction>;

/// 仮置きも含めて、使用回数が 0 の手筋も計測結果に載せる。
pub fn techniques() -> impl Iterator<Item = Technique> {
    search::ORDER.into_iter().chain([Technique::Trial])
}

/// ネイティブ計測と Wasm で共有する、1 手分の探索。
pub fn next_hint(
    p: &Puzzle,
    shade: &[Option<i8>],
    answer: Option<&[Option<i8>]>,
    budget: Option<f64>,
    explain: bool,
) -> Result<Reply, &'static str> {
    next_hint_with(
        p,
        shade,
        answer,
        Limit::Millis(budget.unwrap_or(10000.0)),
        explain,
    )
    .map(|result| result.reply)
}

/// Per-call limit on trial search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Millis(f64),
    Work(u64),
}

pub struct HintResult {
    pub reply: Reply,
    pub work: u64,
}

pub fn next_hint_with(
    p: &Puzzle,
    shade: &[Option<i8>],
    answer: Option<&[Option<i8>]>,
    limit: Limit,
    explain: bool,
) -> Result<HintResult, &'static str> {
    if shade.is_empty() || p.h.checked_mul(p.w) != Some(shade.len()) {
        return Err("expected h * w cells in shade");
    }
    Ok(search::hint_with(p, shade, answer, limit, explain))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn star_hint(input_json: &str) -> Result<String, JsError> {
    let input: Input = serde_json::from_str(input_json)?;
    let reply = next_hint(
        &input.p,
        &input.shade,
        input.answer.as_deref(),
        input.budget,
        input.explain,
    )
    .map_err(JsError::new)?;
    Ok(serde_json::to_string(&reply)?)
}

#[cfg(test)]
fn fixture(name: &str) -> Option<serde_json::Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../testdata")
        .join(name);
    match std::fs::read_to_string(path) {
        Ok(text) => Some(serde_json::from_str(&text).unwrap()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("skipping missing fixture {name}");
            None
        }
        Err(e) => panic!("{name}: {e}"),
    }
}
