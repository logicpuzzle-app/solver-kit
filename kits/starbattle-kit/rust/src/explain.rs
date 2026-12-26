// 返す手だけに付ける根拠。文面と図の描き方は呼び出し側で決める。
use super::{
    bands::Tally,
    enclose::{TraceGroup, Why},
    overlap::BandInfo,
    Board, Cell, Mark, Technique, Unit,
};
use serde::Serialize;

#[derive(Clone, Serialize)]
#[serde(untagged)]
pub(super) enum Explanation {
    Trial {
        steps: Vec<Step>,
        contradiction: Box<Context>,
    },
    Placements {
        why: Vec<Why>,
    },
    Count {
        tally: Vec<Tally>,
    },
    Overlap {
        bands: [BandInfo; 2],
        hi: usize,
    },
}

#[derive(Clone, Serialize)]
pub(super) struct Step {
    pub technique: Technique,
    pub found: Vec<Mark>,
}

// 手筋を打ち切るためのエラー。通常の探索では理由の組み立てもコピーもしない。
#[derive(Debug)]
pub(super) struct Contradiction(pub Option<Box<Context>>);

impl Board {
    pub fn contradiction(&self, describe: impl FnOnce() -> Context) -> Contradiction {
        Contradiction(self.explain.then(|| Box::new(describe())))
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Label {
    pub at: Cell,
    pub n: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Context {
    #[serde(flatten)]
    pub reason: Reason,
    pub cells: Vec<Cell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<Unit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<Cell>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<Label>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub enclosures: Vec<TraceGroup>,
}

impl Context {
    pub fn new(reason: Reason, cells: Vec<Cell>) -> Self {
        Self {
            reason,
            cells,
            unit: None,
            rooms: Vec::new(),
            labels: Vec::new(),
            enclosures: Vec::new(),
        }
    }

    pub fn unit(reason: Reason, cells: &[Cell], unit: Unit) -> Self {
        Self {
            unit: Some(unit),
            ..Self::new(reason, cells.to_vec())
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Reason {
    ConflictingMark {
        existing: i8,
        value: i8,
    },
    AdjacentStars,
    TooManyStars {
        count: usize,
        limit: usize,
    },
    TooFewCells {
        need: usize,
        open: usize,
    },
    UnitNoWay {
        count: usize,
    },
    BandTooManyRooms {
        size: usize,
        count: usize,
        total: usize,
    },
    BandTooFewRooms {
        size: usize,
        count: usize,
        total: usize,
    },
    UpperBoundTooLow {
        total: usize,
        hi: usize,
    },
    LowerBoundTooHigh {
        total: usize,
        lo: usize,
    },
    IncompatibleBounds {
        least: usize,
        most: usize,
    },
    TilingTooFewBlocks {
        need: usize,
        count: usize,
    },
    RemainderNoWay {
        size: usize,
        count: usize,
    },
    EnclosureCount {
        count: isize,
    },
    EnclosureMismatch {
        previous: usize,
        count: usize,
    },
    EnclosureNoWay {
        count: usize,
    },
    EnclosureJointNoWay,
    EnclosureSplitNoWay {
        count: usize,
    },
}
