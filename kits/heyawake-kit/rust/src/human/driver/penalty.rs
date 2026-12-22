//! 余裕値の台帳。格子点・辺の式で候補を作り、同じ局面のキットの結論で照合する。
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::techniques::{
    packing::{self, penalty_board, BoardLedger},
    room_patterns::{penalty_rooms, RoomLedger},
};

use super::*;

mod paper;
mod room;

const EARLY: usize = HP_EARLY;
const LATE: usize = HP_LATE;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Position {
    #[default]
    Off,
    Early,
    Late,
}

impl Position {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "early" => Some(Self::Early),
            "late" => Some(Self::Late),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Charge {
    rule: &'static str,
    cells: Vec<usize>,
    point: Option<(i32, i32)>,
    amount: i64,
}

impl Charge {
    fn at(rule: &'static str, cells: Vec<usize>, amount: i64) -> Self {
        Self {
            rule,
            cells,
            point: None,
            amount,
        }
    }

    fn json(&self, board: &Board) -> String {
        format!(
            "{{\"rule\":{},\"cells\":{},\"point\":{},\"amount\":{}}}",
            json_string(self.rule),
            points_json(board, &self.cells),
            self.point
                .map_or("null".to_owned(), |(x, y)| format!("[{x},{y}]")),
            self.amount,
        )
    }
}

fn points_json(board: &Board, cells: &[usize]) -> String {
    let points = cells
        .iter()
        .map(|&cell| {
            let (x, y) = board.position(cell);
            format!("[{x},{y}]")
        })
        .collect::<Vec<_>>();
    format!("[{}]", points.join(","))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Ledger {
    region: Seed,
    points: i64,
    edge: i64,
    black: i64,
    needed: i64,
    tau: i64,
    horizontal_share: Option<i64>,
    initial_tau: Option<i64>,
    charges: Vec<Charge>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Proof {
    ledger: Rc<Ledger>,
    rule: Charge,
    assumed: Option<CellState>,
    spent: i64,
    broken: &'static str,
    continuation: Vec<(Charge, Colours)>,
    references: Vec<(u8, Colours)>,
}

impl Proof {
    pub(super) fn tau(&self) -> i64 {
        self.ledger.tau
    }

    pub fn json(&self, board: &Board) -> String {
        let ledger = &self.ledger;
        let charge = |entry: &Charge| entry.json(board);
        let references = self
            .references
            .iter()
            .map(|(level, cells)| {
                format!(
                    "{{\"level\":{level},\"cells\":[{}]}}",
                    colours_json(board, cells)
                )
            })
            .collect::<Vec<_>>();
        let continuation = self
            .continuation
            .iter()
            .map(|(rule, cells)| {
                format!(
                    "{{\"cause\":{},\"writes\":[{}]}}",
                    charge(rule),
                    colours_json(board, cells)
                )
            })
            .collect::<Vec<_>>();
        format!(
            concat!(
                ",\"penalty\":{{\"region\":{},\"points\":{},\"edge\":{},\"t\":{},\"n\":{},\"needed\":{},",
                "\"tau\":{},\"horizontal_share\":{},\"initial_tau\":{},\"charges\":[{}],\"cause\":{},\"spent\":{},\"broken\":{},",
                "\"continuation\":[{}],\"reference\":[{}]}}"
            ),
            ledger.region.json(board), ledger.points, ledger.edge, ledger.points + ledger.edge,
            ledger.black, ledger.needed, ledger.tau,
            ledger.horizontal_share.map_or("null".to_owned(), |value| value.to_string()),
            ledger.initial_tau.map_or("null".to_owned(), |value| value.to_string()),
            ledger.charges.iter().map(charge).collect::<Vec<_>>().join(","),
            charge(&self.rule), self.spent, json_string(self.broken),
            continuation.join(","), references.join(","),
        )
    }
}

#[derive(Default)]
pub(super) struct Counts {
    pub boards: usize,
    pub rooms: usize,
    pub unavailable: usize,
    pub mismatches: usize,
    pub checked: usize,
    pub rejected: BTreeMap<&'static str, usize>,
}

struct Candidate {
    cell: usize,
    colour: CellState,
    proof: Proof,
}

fn inverse(colour: CellState) -> CellState {
    match colour {
        CellState::Black => CellState::White,
        CellState::White => CellState::Black,
        CellState::Unknown => unreachable!(),
    }
}

fn candidate(
    ledger: &Rc<Ledger>,
    cell: usize,
    assumed: CellState,
    rule: Charge,
    spent: i64,
    broken: &'static str,
    continuation: Vec<(Charge, Colours)>,
) -> Candidate {
    Candidate {
        cell,
        colour: inverse(assumed),
        proof: Proof {
            ledger: ledger.clone(),
            rule,
            assumed: Some(assumed),
            spent,
            broken,
            continuation,
            references: Vec::new(),
        },
    }
}

fn lattice_cells(board: &Board, x: i32, y: i32) -> Vec<usize> {
    [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)]
        .into_iter()
        .filter(|&(a, b)| a >= 0 && a < board.cols && b >= 0 && b < board.rows)
        .map(|(a, b)| board.index(a, b))
        .collect()
}

impl BoardLedger {
    fn deductions(&self, board: &Board, answer: &AnswerModel, out: &mut Vec<Candidate>) {
        let mut tight = self
            .shares
            .iter()
            .filter(|share| (0..=3).contains(&share.rest))
            .peekable();
        if tight.peek().is_none() {
            return;
        }
        if !crate::work::spend((12 * board.cell_count()) as u64) {
            return;
        }
        let paper = paper::BoardPaper::new(board, answer);
        for share in tight {
            let charge_line = |axis, line: &crate::board::LineScan, amount| {
                Charge::at(axis, line.cells.clone(), amount)
            };
            let border_credit = -share.rows[0]
                - share.rows[share.rows.len() - 1]
                - share.cols[0]
                - share.cols[share.cols.len() - 1];
            let mut charges: Vec<_> = self
                .voids
                .iter()
                .map(|&(x, y)| Charge {
                    rule: "白の 2×2",
                    cells: lattice_cells(board, x, y),
                    point: Some((x, y)),
                    amount: 1,
                })
                .chain(
                    share
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|&(y, &n)| y > 0 && y + 1 < share.rows.len() && n != 0)
                        .map(|(y, &n)| {
                            charge_line(
                                "数字なし部屋の黒の最低負担（横）",
                                &board.row_lines()[y],
                                n,
                            )
                        }),
                )
                .chain(
                    share
                        .cols
                        .iter()
                        .enumerate()
                        .filter(|&(x, &n)| x > 0 && x + 1 < share.cols.len() && n != 0)
                        .map(|(x, &n)| {
                            charge_line(
                                "数字なし部屋の黒の最低負担（縦）",
                                &board.col_lines()[x],
                                n,
                            )
                        }),
                )
                .collect();
            let mut edge = border_credit;
            if let Some(paper) = &paper {
                edge = paper.edge;
                for (side, min) in paper.sides.iter().zip([
                    share.rows[0],
                    share.rows[share.rows.len() - 1],
                    share.cols[0],
                    share.cols[share.cols.len() - 1],
                ]) {
                    let loss = side.maximum + min;
                    if loss > 0 {
                        charges.push(Charge::at(
                            "辺に最大数の黒が入らない",
                            side.cells.clone(),
                            loss,
                        ));
                    }
                    if side.tobo > 0 {
                        // 重複する一部を二重に引かない。キットに未反映の値も根拠として記録する。
                        charges.push(Charge::at(
                            "Tobo 定理による辺の損失の下界（再計上しない）",
                            side.strip.clone(),
                            side.tobo,
                        ));
                    }
                }
            }
            let ledger = Rc::new(Ledger {
                region: Seed::Board,
                points: self.points,
                edge,
                black: self.black,
                needed: self.black,
                tau: share.rest,
                horizontal_share: Some(share.horizontal),
                initial_tau: paper
                    .as_ref()
                    .map(|paper| self.points + paper.edge - 3 * self.black),
                charges,
            });
            for cell in 0..board.cell_count() {
                if !crate::work::spend(8) {
                    return;
                }
                if !answer.is_unknown(cell) {
                    continue;
                }
                let (x, y) = board.position(cell);
                for (at, assumed) in [CellState::White, CellState::Black].into_iter().enumerate() {
                    let row = share.row_extra[cell][at];
                    let col = share.col_extra[cell][at];
                    if row + col <= share.rest {
                        continue;
                    }
                    if !crate::work::spend((3 * (board.rows + board.cols) + 125) as u64) {
                        return;
                    }
                    let h = y == 0 || y + 1 == board.rows;
                    let v = x == 0 || x + 1 == board.cols;
                    let rule = match (h, v, assumed) {
                        (true, true, CellState::White) => "カドは黒（盤面の辺）",
                        (true, _, _) | (_, true, _) => "辺の充填（盤面）",
                        _ => "数字なし部屋の黒の負担（盤面）",
                    };
                    // INF は「その線で置けない」を表す。数値のペナルティにはしない。
                    let finite = |amount: i64| amount.min(share.rest + 1);
                    let mut location = Vec::new();
                    let mut continuation = Vec::new();
                    for (extra, line, name) in [
                        (row, &board.row_lines()[y as usize], "横の最低負担の増分"),
                        (col, &board.col_lines()[x as usize], "縦の最低負担の増分"),
                    ] {
                        if extra > 0 {
                            location.extend(&line.cells);
                            continuation.push((charge_line(name, line, finite(extra)), Vec::new()));
                        }
                    }
                    location.sort_unstable();
                    location.dedup();
                    out.push(candidate(
                        &ledger,
                        cell,
                        assumed,
                        Charge::at(rule, location, finite(row) + finite(col)),
                        finite(row) + finite(col),
                        "行と列の最低負担の増分が余りを超える",
                        continuation,
                    ));
                }
            }
        }
    }
}

fn audit_board(
    board: &Board,
    answer: &AnswerModel,
    ledger: Option<&BoardLedger>,
    counts: &mut Counts,
) {
    counts.boards += 1;
    let rest = ledger.and_then(|ledger| ledger.shares.iter().map(|share| share.rest).min());
    counts.mismatches += usize::from(rest != packing::slack(board, answer));
}

fn candidates(
    board: &Board,
    answer: &AnswerModel,
    counts: &mut Counts,
    audit: bool,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    let ledger = penalty_board(board, answer);
    if audit {
        audit_board(board, answer, ledger.as_ref(), counts);
    }
    if let Some(ledger) = ledger.filter(|_| board.cols >= 2 && board.rows >= 2) {
        ledger.deductions(board, answer, &mut out);
    }
    match penalty_rooms(board, answer, |raw| {
        let tight = raw.slack.is_some_and(|tau| (0..=3).contains(&tau));
        if !audit && !tight {
            return;
        }
        let ledger = room::Region::new(board, &raw);
        counts.rooms += usize::from(audit);
        counts.mismatches += usize::from(audit && raw.slack != ledger.rest(&raw));
        if tight {
            ledger.deductions(board, answer, &raw, &mut out);
        }
    }) {
        Ok(unavailable) => counts.unavailable += unavailable * usize::from(audit),
        Err(()) => counts.unavailable += board.clue_rooms().len() * usize::from(audit),
    }
    // 予備照合で段階 5・8・9・10 の結論から外れた規則は HP の候補から除く。
    out.retain(|candidate| {
        room::enabled(candidate.proof.rule.rule)
            && candidate
                .proof
                .continuation
                .iter()
                .all(|(entry, _)| room::enabled(entry.rule))
    });
    out
}

fn references(board: &Board, answer: &AnswerModel, level: u8) -> Colours {
    let mut trial = answer.clone();
    let mut methods = AnswerMethods::new(board, &mut trial, None);
    if solver::borrow_step(&mut methods, level as usize, &mut CaseCache::default())
        == Status::Advanced
    {
        difference(answer, &trial)
    } else {
        Vec::new()
    }
}

fn fence(board: &Board, answer: &AnswerModel, out: &mut Vec<Candidate>, counts: &mut Counts) {
    let mut readings = BTreeMap::new();
    out.retain_mut(|candidate| {
        let target = (candidate.cell, candidate.colour);
        counts.checked += 1;
        let levels = if candidate.proof.ledger.region == Seed::Board {
            [10, 5, 8, 9]
        } else {
            [5, 8, 10, 9]
        };
        for level in levels {
            if crate::work::cut() {
                return false;
            }
            let cells = readings
                .entry(level)
                .or_insert_with(|| references(board, answer, level));
            if cells.contains(&target) {
                candidate.proof.references.push((level, vec![target]));
                return true;
            }
        }
        *counts
            .rejected
            .entry(candidate.proof.rule.rule)
            .or_default() += 1;
        false
    });
}

pub(super) fn next(
    board: &Board,
    answer: &AnswerModel,
    position: Position,
    stop: usize,
    counts: &mut Counts,
    audit: bool,
) -> Probe {
    let base = match position {
        Position::Off => return Ok(None),
        Position::Early => EARLY,
        Position::Late => LATE,
    };
    if stop <= base {
        return Ok(None);
    }
    let mut out = candidates(board, answer, counts, audit);
    out.retain(|candidate| base + (candidate.proof.ledger.tau as usize) < stop);
    if crate::work::cut() {
        return Ok(None);
    }
    fence(board, answer, &mut out, counts);
    let Some(candidate) = out
        .into_iter()
        .min_by_key(|candidate| candidate.proof.ledger.tau)
    else {
        return Ok(None);
    };
    let Candidate {
        cell,
        colour,
        mut proof,
    } = candidate;
    let mut step = Move::new(
        base + proof.ledger.tau as usize,
        1,
        proof.ledger.region,
        vec![(cell, colour)],
    );
    if let Some(assumed) = proof.assumed.take() {
        step.assumption.push((cell, assumed));
    }
    step.penalty = Some(proof);
    Ok(Some(step))
}
