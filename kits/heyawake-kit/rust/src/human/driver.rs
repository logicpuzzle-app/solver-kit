//! 人間向けの階段。選んだ読みの結論だけを書いて、毎回 H1 から探し直す。
use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::profile::probe;
use crate::reasons::{TRIAL_ANY_CASE, TRIAL_CONTRADICTION};
use crate::solution::validate_solution;
use crate::solver::{self, SolveStatus, LEVEL_CASE_TRIAL, LEVEL_DEEP_TRIAL, LEVEL_SHALLOW_TRIAL};
use crate::status::Status;
use crate::techniques::cases::{settle, CaseCache};

use super::attribute::{json_string, symbol};
use super::shape::ShapeKey;

mod rating;
pub use rating::LevelSummary;
pub(crate) use rating::V7_STAGES;
mod basic;
mod borrowed;
mod budget;
mod maximum;
pub use maximum::{MaximumPosition, MaximumSlack};
mod penalty;
pub use penalty::Position as PenaltyPosition;
mod branches;
mod region;
mod region_penalty;
pub use region_penalty::{candidates_json as region_candidates_json, RegionOptions, RegionPenaltyInfo};
mod reserved_cut;
mod residual;
mod rooms;
mod two_patterns;
mod window_wall;
mod replaced_reading;
mod river;
mod virtual_rooms;

type Colours = Vec<(usize, CellState)>;
type Probe = Result<Option<Move>, ()>;

pub const STAGES: [&str; 21] = [
    "H1a", "H1b", "H1c", "H1d", "H2a", "H2b", "H2c", "H3a", "H3b", "H3c", "H4", "H5.1", "H5.2",
    "H5.3", "H6.1", "H6.2", "H6.3", "H7.1", "H7.2", "H7.3", "HX",
];

const ROOT_NAMES: [&str; 14] = [
    "H1a", "H1b", "H1c", "H1d", "H2a", "H2b", "H2c", "H3a", "H3b", "H3c", "H4", "H4L", "HC", "HM",
];
const H2: usize = 4;
const H3: usize = 7;
const H4: usize = 10;
const H4L: usize = 11;
const HC: usize = 12;
const HM_EARLY: usize = 13;
const H5: usize = HM_EARLY + 1;
const READINGS: usize = 4;
const MAX_ROUNDS: usize = 8;
const H6: usize = H5 + MAX_ROUNDS * READINGS;
const H6R: usize = H6 + MAX_ROUNDS * READINGS;
const H7: usize = H6R + MAX_ROUNDS * READINGS;
const H7_ALL: usize = H7 + MAX_ROUNDS * READINGS;
const HM_LATE: usize = H7_ALL + MAX_ROUNDS * READINGS;
const HP_EARLY: usize = HM_LATE + 1;
const H9A: usize = HP_EARLY + 4;
const H9B: usize = H9A + 1;
const H8N: usize = H9B + 1;
const HP_LATE: usize = H8N + 1;
const HX: usize = HP_LATE + 4;
const HW: usize = HX + 4;
const HNS: usize = HX + 5;
const H2T: usize = HX + 6;

macro_rules! branch_names {
    ($family:literal, $tail:literal; $($round:literal),+) => {
        [$(
            concat!($family, ".", $round, $tail),
            concat!($family, ".", $round, "+h2", $tail),
            concat!($family, ".", $round, "+h3", $tail),
            concat!($family, ".", $round, "+h4", $tail),
        )+]
    };
}

const BRANCH_NAMES: [[&str; MAX_ROUNDS * READINGS]; 5] = [
    branch_names!("H5", ""; "1", "2", "3", "4", "5", "6", "7", "8"),
    branch_names!("H6", ""; "1", "2", "3", "4", "5", "6", "7", "8"),
    branch_names!("H6", " (破綻 1)"; "1", "2", "3", "4", "5", "6", "7", "8"),
    branch_names!("H7", ""; "1", "2", "3", "4", "5", "6", "7", "8"),
    branch_names!("H7", ""; "1", "2", "3", "4", "5", "6", "7", "8"),
];

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum BranchReading {
    #[default]
    H1,
    H2,
    H3,
    H4,
}

impl BranchReading {
    const ALL: [Self; READINGS] = [Self::H1, Self::H2, Self::H3, Self::H4];

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "h1" => Some(Self::H1),
            "h1+h2" => Some(Self::H2),
            "h1+h3" => Some(Self::H3),
            "h1+h4" => Some(Self::H4),
            _ => None,
        }
    }

    fn stage(self, family: usize, round: usize) -> usize {
        family + (round - 1) * READINGS + self as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Seed {
    Room(usize),
    Window(usize),
    Cell(usize),
    Board,
}

impl Seed {
    fn origin(self, board: &Board) -> usize {
        match self {
            Self::Room(room) => board.room(room).cells[0],
            Self::Window(window) => board.windows()[window][0],
            Self::Cell(cell) => cell,
            Self::Board => 0,
        }
    }

    fn json(self, board: &Board) -> String {
        match self {
            Self::Room(room) => {
                let n = board.room(room).clue.unwrap();
                let key = ShapeKey::for_room(board, room, n);
                let (x, y) = board.position(self.origin(board));
                format!(
                    "{{\"kind\":\"room\",\"room\":{room},\"x\":{x},\"y\":{y},\"key\":{}}}",
                    key.json()
                )
            }
            Self::Window(id) => {
                let cells: Vec<_> = board.windows()[id]
                    .iter()
                    .map(|&cell| {
                        let (x, y) = board.position(cell);
                        format!("[{x},{y}]")
                    })
                    .collect();
                format!("{{\"kind\":\"window\",\"cells\":[{}]}}", cells.join(","))
            }
            Self::Cell(cell) => {
                let (x, y) = board.position(cell);
                format!("{{\"kind\":\"cell\",\"x\":{x},\"y\":{y}}}")
            }
            Self::Board => "{\"kind\":\"board\"}".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Move {
    stage: usize,
    amount: usize,
    level: Option<u8>,
    context: Option<river::Context>,
    replaced_reading: Option<replaced_reading::Reading>,
    seed: Seed,
    cells: Colours,
    rounds: Option<usize>,
    broken_round: Option<usize>,
    assumption: Colours,
    eliminated: Vec<Colours>,
    borrowed: Option<(u8, &'static str)>,
    borrow_detail: Option<borrowed::Detail>,
    residual: Option<residual::Residual>,
    case_reference: Option<Colours>,
    broken_branches: Option<usize>,
    nested: Option<branches::nested::Proof>,
    penalty: Option<penalty::Proof>,
    region_penalty: Option<region_penalty::Proof>,
    maximum: Option<maximum::Proof>,
    reserved_cut: Option<reserved_cut::Proof>,
    wall_proof: Option<window_wall::Proof>,
    branch_hw: bool,
    two_patterns: Option<two_patterns::Proof>,
    needed_proof: Option<region::NeededProof>,
    strip_proof: Option<region::StripProof>,
}

impl Move {
    fn new(stage: usize, amount: usize, seed: Seed, mut cells: Colours) -> Self {
        cells.sort_unstable_by_key(|&(cell, _)| cell);
        Self {
            stage,
            amount,
            level: None,
            context: None,
            replaced_reading: None,
            seed,
            cells,
            rounds: None,
            broken_round: None,
            assumption: Vec::new(),
            eliminated: Vec::new(),
            borrowed: None,
            borrow_detail: None,
            residual: None,
            case_reference: None,
            broken_branches: None,
            nested: None,
            penalty: None,
            region_penalty: None,
            maximum: None,
            reserved_cut: None,
            wall_proof: None,
            branch_hw: false,
            two_patterns: None,
            needed_proof: None,
            strip_proof: None,
        }
    }

    pub fn region_penalty_info(&self, board: &Board) -> Option<RegionPenaltyInfo> {
        self.region_penalty.as_ref().map(|proof| proof.info(board))
    }

    pub fn stage(&self) -> &'static str {
        match self.stage {
            H5..HM_LATE => {
                BRANCH_NAMES[(self.stage - H5) / (MAX_ROUNDS * READINGS)]
                    [(self.stage - H5) % (MAX_ROUNDS * READINGS)]
            }
            HP_EARLY..H9A => ["HP0", "HP1", "HP2", "HP3"][self.stage - HP_EARLY],
            HP_LATE..HX => ["HP0", "HP1", "HP2", "HP3"][self.stage - HP_LATE],
            HM_LATE => "HM",
            H9A => "H9a",
            H9B => "H9b",
            H8N => "H8n",
            HX => "HX",
            HW => "HW",
            HNS => "HNs",
            H2T => "H2T",
            virtual_rooms::SAND => "HVa",
            virtual_rooms::ZIGZAG => "HVz",
            virtual_rooms::COMBINED => "HVb",
            virtual_rooms::CONNECTED => "HVc",
            virtual_rooms::WHITENING => "HVd",
            river::TRANSVERSE => "HRt",
            river::GROUND => "HRg",
            river::CREEK => "HRe",
            region_penalty::FIRST..=region_penalty::LAST => ["HQ0", "HQ1", "HQ2", "HQ3"][self.stage - region_penalty::FIRST],
            region::NEEDED_STAGE => "HN1+2",
            region::STRIP_STAGE => "HN3",
            _ => ROOT_NAMES[self.stage],
        }
    }

    pub fn cells(&self) -> &[(usize, CellState)] {
        &self.cells
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    pub fn uses_remaining_shape(&self) -> bool {
        (H2..H4).contains(&self.stage) && self.residual.is_some()
    }

    pub fn region_windows(&self) -> impl Iterator<Item = usize> + '_ {
        self.needed_proof
            .iter()
            .flat_map(region::NeededProof::windows)
            .chain(self.strip_proof.iter().flat_map(region::StripProof::windows))
    }

    /// A single rejected branch. Common deductions across surviving branches have no assumption.
    pub fn failed_assumption(&self) -> (&[(usize, CellState)], Option<usize>) {
        if !self.assumption.is_empty() {
            (&self.assumption, self.broken_round)
        } else {
            (
                self.eliminated.first().map_or(&[], Vec::as_slice),
                self.broken_round,
            )
        }
    }

    fn order(&self, board: &Board) -> (usize, usize, usize, usize) {
        (
            self.stage,
            self.amount,
            self.seed.origin(board),
            self.cells[0].0,
        )
    }

    fn offer(self, board: &Board, best: &mut Option<Self>) {
        if !self.cells.is_empty()
            && best
                .as_ref()
                .is_none_or(|current| self.order(board) < current.order(board))
        {
            *best = Some(self);
        }
    }

    pub fn json(&self, board: &Board, number: usize) -> String {
        let number_or_null =
            |value: Option<usize>| value.map_or("null".to_owned(), |n| n.to_string());
        let borrowed = self.borrowed.map_or("null".to_owned(), |(level, reason)| {
            let detail = self
                .borrow_detail
                .as_ref()
                .map_or_else(String::new, borrowed::Detail::json);
            format!(
                "{{\"level\":{level},\"reason\":{}{detail}}}",
                json_string(reason)
            )
        });
        let mut extra = String::new();
        let level = self.rated_technique(board).0;
        extra.push_str(&format!(",\"level\":{level}"));
        if let Some(context) = self.context {
            extra.push_str(&context.json());
        }
        if let Some(reading) = self.replaced_reading {
            extra.push_str(&reading.json());
        }
        if let Some(cells) = &self.case_reference {
            extra.push_str(&format!(
                ",\"case_reference\":[{}]",
                colours_json(board, cells)
            ));
        }
        if let Some(count) = self.broken_branches {
            extra.push_str(&format!(",\"broken_branches\":{count}"));
        }
        if (H7_ALL..HM_LATE).contains(&self.stage) {
            extra.push_str(",\"unrestricted\":true");
        }
        if let Some(proof) = &self.nested {
            extra.push_str(&proof.json(board));
        }
        if let Some(proof) = &self.penalty {
            extra.push_str(&proof.json(board));
        }
        if let Some(proof) = &self.region_penalty {
            extra.push_str(&proof.json(board));
        }
        if let Some(proof) = &self.maximum {
            extra.push_str(&proof.json());
        }
        if let Some(proof) = &self.reserved_cut {
            extra.push_str(&proof.json(board));
        }
        if let Some(proof) = &self.wall_proof {
            extra.push_str(&proof.json(board));
        }
        if self.branch_hw {
            extra.push_str(",\"branch_hw\":true");
        }
        if let Some(proof) = &self.two_patterns {
            extra.push_str(&proof.json());
        }
        if let Some(proof) = self.region_json(board) {
            extra.push_str(&format!(",\"hn\":{proof}"));
        }
        format!(
            concat!(
                "{{\"move\":{},\"stage\":\"{}\",\"amount\":{},\"cells\":[{}],\"seed\":{},",
                "\"rounds\":{},\"broken_round\":{},\"assumption\":[{}],\"borrowed\":{},",
                "\"residual\":{},\"eliminated\":[{}]{}}}"
            ),
            number,
            self.stage(),
            self.amount,
            colours_json(board, &self.cells),
            self.seed.json(board),
            number_or_null(self.rounds),
            number_or_null(self.broken_round),
            colours_json(board, &self.assumption),
            borrowed,
            self.residual
                .as_ref()
                .map_or_else(|| "null".to_owned(), residual::Residual::json),
            self.eliminated
                .iter()
                .map(|branch| format!("[{}]", colours_json(board, branch)))
                .collect::<Vec<_>>()
                .join(","),
            extra,
        )
    }

    pub fn apply(&self, answer: &mut AnswerModel) -> Result<(), String> {
        for &(cell, state) in &self.cells {
            if !answer.set(cell, state)? {
                return Err(format!("確定済みのマス {cell} が再び選ばれました"));
            }
        }
        Ok(())
    }
}

fn colours_json(board: &Board, cells: &[(usize, CellState)]) -> String {
    cells
        .iter()
        .map(|&(cell, state)| {
            let (x, y) = board.position(cell);
            format!(
                "{{\"x\":{x},\"y\":{y},\"state\":\"{}\"}}",
                symbol(state) as char
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResidualRank {
    Shape,
    Above,
}

#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub window_wall: bool,
    pub branch_window_wall: bool,
    pub simple_needed: bool,
    pub two_patterns: bool,
    pub branch: BranchReading,
    pub rounds: usize,
    pub four_options: bool,
    pub no_trial: bool,
    pub u8c: u8,
    pub nested_budget: Option<usize>,
    pub nested_near: bool,
    pub penalty: PenaltyPosition,
    pub region_penalty: RegionOptions,
    pub maximum_slack: Option<MaximumSlack>,
    pub maximum_at: MaximumPosition,
    pub residual_rank: ResidualRank,
    pub h7_budget: Option<usize>,
    pub h7_legacy: bool,
    pub budget: Option<u64>,
    pub move_budget: Option<u64>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            window_wall: false,
            branch_window_wall: false,
            simple_needed: false,
            two_patterns: false,
            branch: BranchReading::H1,
            rounds: 3,
            four_options: false,
            no_trial: false,
            u8c: 0,
            nested_budget: None,
            nested_near: false,
            penalty: PenaltyPosition::Off,
            region_penalty: RegionOptions::default(),
            maximum_slack: None,
            maximum_at: MaximumPosition::Early,
            residual_rank: ResidualRank::Shape,
            h7_budget: None,
            h7_legacy: false,
            budget: None,
            move_budget: None,
        }
    }
}

pub struct Outcome {
    pub status: SolveStatus,
    pub moves: Vec<Move>,
    pub answer: AnswerModel,
    pub nested_cutoffs: usize,
    pub h7_cutoffs: usize,
    pub h7_work: usize,
    pub budget_cut_move: Option<usize>,
    pub move_budget_cuts: Vec<usize>,
    pub work_units: Vec<(&'static str, u64)>,
    pub work_total: u64,
    pub penalty_coverage: [usize; 5],
    pub penalty_rejected: Vec<(&'static str, usize)>,
}

pub fn run(board: &Board) -> Result<Outcome, String> {
    run_with_region(board, RegionOptions::default())
}

pub fn run_with_region(board: &Board, region_penalty: RegionOptions) -> Result<Outcome, String> {
    run_with_options(board, Options { region_penalty, ..crate::rating::human_options() })
}

fn run_with_options(board: &Board, options: Options) -> Result<Outcome, String> {
    if !matches!(options.rounds, 3 | 5 | 8) {
        return Err("human: 巡数は 3 / 5 / 8".into());
    }
    super::attribute::prepare()?;
    let mut driver = Driver::new(board, options);
    driver.rivers = Some(river::Geometry::new(board));
    let mut level_budget = replaced_reading::PUZZLE_WORK;
    let mut answer = AnswerModel::new(board);
    let mut moves = Vec::new();
    let mut broken = false;
    while !answer.is_complete() {
        driver.work.start_move(moves.len() + 1);
        match driver.select(&answer, HX + 1) {
            Ok(Some(mut next)) => {
                replaced_reading::assign(
                    board, options, &answer, &mut next, &driver.recent, &mut level_budget,
                );
                if (H3..=H4L).contains(&next.stage) && next.residual.is_none() {
                    if let Seed::Room(room) = next.seed {
                        next.residual =
                            Some(residual::Residual::new(board, &answer, room, &next.cells));
                    }
                }
                next.apply(&mut answer)?;
                if options.nested_near {
                    driver.recent.clone_from(&next.cells);
                }
                moves.push(next);
            }
            Ok(None) => break,
            Err(()) => {
                broken = true;
                break;
            }
        }
    }
    let status = if broken {
        SolveStatus::Broken
    } else if !answer.is_complete() {
        SolveStatus::Stopped
    } else if validate_solution(board, &answer).is_empty() {
        SolveStatus::Completed
    } else {
        SolveStatus::Broken
    };
    Ok(Outcome {
        status,
        moves,
        answer,
        nested_cutoffs: driver.nested_budget.cutoffs,
        h7_cutoffs: driver.h7_budget.cutoffs,
        h7_work: driver.h7_budget.used,
        budget_cut_move: driver.work.first_cut,
        move_budget_cuts: driver.work.move_cuts,
        work_units: driver.work.units,
        work_total: driver.work.total,
        penalty_coverage: [
            driver.penalty_counts.boards,
            driver.penalty_counts.rooms,
            driver.penalty_counts.unavailable,
            driver.penalty_counts.mismatches,
            driver.penalty_counts.checked,
        ],
        penalty_rejected: driver.penalty_counts.rejected.into_iter().collect(),
    })
}

struct Driver<'a> {
    board: &'a Board,
    options: Options,
    rooms: rooms::Rooms,
    borrow_cache: CaseCache,
    nested_budget: branches::nested::Budget,
    h7_budget: branches::AssumptionBudget,
    recent: Colours,
    penalty_counts: penalty::Counts,
    work: budget::Budget,
    rivers: Option<river::Geometry>,
    region_penalty: Option<region_penalty::Regions>,
}

impl<'a> Driver<'a> {
    fn new(board: &'a Board, options: Options) -> Self {
        Self {
            board,
            options,
            rooms: rooms::Rooms::new(board),
            borrow_cache: CaseCache::default(),
            nested_budget: branches::nested::Budget::new(options.nested_budget.unwrap_or(
                if options.penalty == PenaltyPosition::Off {
                    branches::nested::LEGACY_WORK_PER_PUZZLE
                } else {
                    branches::nested::WORK_PER_PUZZLE
                },
            )),
            h7_budget: branches::AssumptionBudget::new(options.h7_budget),
            recent: Vec::new(),
            penalty_counts: penalty::Counts::default(),
            work: budget::Budget::new(options),
            rivers: None,
            region_penalty: None,
        }
    }

    fn select(&mut self, answer: &AnswerModel, stop: usize) -> Probe {
        if let Some(step) = probe("H1", || basic::next(self.board, answer, stop))? {
            return Ok(Some(step));
        }
        if stop <= H2 {
            return Ok(None);
        }
        let shape = probe("H2", || self.rooms.shape(self.board, answer, stop))?;
        if self.options.residual_rank == ResidualRank::Above && (shape.is_some() || stop <= H3) {
            return Ok(shape);
        }
        // The existing shape wins an exact tie. A residual must beat its complete ordering key.
        let residual_stop = shape.as_ref().map_or(stop, |step| step.stage + 1);
        let residual = probe("H3", || {
            self.rooms.residual_ranked(
                self.board,
                answer,
                residual_stop,
                self.options.residual_rank,
            )
        })?;
        let mut first = shape;
        if let Some(step) = residual {
            step.offer(self.board, &mut first);
        }
        if first.is_some() {
            return Ok(first);
        }
        if stop <= H4 {
            return Ok(None);
        }
        if let Some(step) = probe("H4", || {
            self.rooms
                .outside(self.board, answer, self.options.u8c >= 3)
        })? {
            return Ok(Some(step));
        }
        if self.options.two_patterns {
            if let Some(step) = probe("H2T", || {
                two_patterns::next(self.board, answer, &mut self.rooms, self.options)
            })? {
                return Ok(Some(step));
            }
        }
        if self.options.u8c >= 3 && stop > H4L {
            if let Some(step) = probe("H4L", || self.rooms.outside_large(self.board, answer))? {
                return Ok(Some(step));
            }
        }
        if self.options.window_wall && stop > H4L {
            if let Some(step) = probe("HW", || window_wall::next(self.board, answer, true))? {
                return Ok(Some(step));
            }
        }
        if stop > HC {
            if let Some(step) = probe("HC", || {
                reserved_cut::next(self.board, answer, &self.rooms.clues)
            })? {
                return Ok(Some(step));
            }
        }
        if stop > HM_EARLY && self.options.maximum_at == MaximumPosition::Early {
            if let Some(step) = self.maximum(answer, HM_EARLY)? {
                return Ok(Some(step));
            }
        }
        if stop <= H5 {
            return Ok(None);
        }
        if self.options.simple_needed {
            if let Some(step) = region::simple(self.board, answer, &self.rooms.clues)? {
                return Ok(Some(step));
            }
        }
        // Replaying existing techniques for a level starts without river geometry.
        if let Some(rivers) = &self.rivers {
            if let Some(step) = virtual_rooms::next(self.board, answer, &self.rooms.clues)? {
                return Ok(Some(step));
            }
            if let Some(step) = rivers.next(self.board, answer)? {
                return Ok(Some(step));
            }
        }
        if self.options.region_penalty == RegionOptions::Enabled {
            if let Some(step) = self.region_penalty(answer)? { return Ok(Some(step)); }
        }
        if let Some(step) = self.branch_move(answer, stop)? {
            return Ok(Some(step));
        }
        if stop > HM_LATE && self.options.maximum_at == MaximumPosition::Late {
            if let Some(step) = self.maximum(answer, HM_LATE)? {
                return Ok(Some(step));
            }
        }
        if self.options.penalty == PenaltyPosition::Early {
            if let Some(step) = self.penalty(answer, stop)? {
                return Ok(Some(step));
            }
        }
        if self.options.u8c >= 4 && stop > H9A {
            if let Some(step) = self.work.probe("H9", || {
                branches::Search::new(self.board, &mut self.rooms, answer, self.options)
                    .after_shapes()
                    .sweep(stop)
            })? {
                return Ok(Some(step));
            }
        }
        if self.options.u8c >= 5 && stop > H8N {
            if let Some(step) = self.work.probe("H8n", || {
                branches::Search::new(self.board, &mut self.rooms, answer, self.options)
                    .after_shapes()
                    .nested(&mut self.nested_budget, &self.recent)
            })? {
                return Ok(Some(step));
            }
        }
        if self.options.penalty == PenaltyPosition::Late {
            if let Some(step) = self.penalty(answer, stop)? {
                return Ok(Some(step));
            }
        }
        if stop <= HX {
            return Ok(None);
        }
        probe("HX", || self.borrow(answer))
    }

    fn maximum(&mut self, answer: &AnswerModel, stage: usize) -> Probe {
        let Some(slack) = self.options.maximum_slack else {
            return Ok(None);
        };
        if self
            .work
            .first_cut
            .is_some_and(|cut| cut < self.work.current_move())
        {
            let slack = if slack == MaximumSlack::All {
                MaximumSlack::One
            } else {
                slack
            };
            return self
                .work
                .cheap_hm(|| maximum::next(self.board, answer, &self.rooms.clues, slack, stage));
        }
        self.work.probe("HM", || {
            maximum::next(self.board, answer, &self.rooms.clues, slack, stage)
        })
    }

    fn region_penalty(&mut self, answer: &AnswerModel) -> Probe {
        probe("HQ", || self.region_penalty.get_or_insert_with(|| region_penalty::Regions::new(self.board)).next(answer))
    }

    fn penalty(&mut self, answer: &AnswerModel, stop: usize) -> Probe {
        self.work.probe("HP", || {
            penalty::next(
                self.board,
                answer,
                self.options.penalty,
                stop,
                &mut self.penalty_counts,
                false,
            )
        })
    }

    fn branch_move(&mut self, answer: &AnswerModel, stop: usize) -> Probe {
        let options = Options {
            branch_window_wall: self.options.window_wall && V7_STAGES.branch_window_wall,
            ..self.options
        };
        let mut search =
            branches::Search::new(self.board, &mut self.rooms, answer, options).after_shapes();
        let split = self.work.probe("H5-H6", || search.split_with_seeds(stop))?;
        if split.as_ref().is_some_and(|step| step.stage < H6) {
            return Ok(split);
        }
        if stop >= H6 {
            if let Some(step) = region::needed(self.board, answer, search.clues())? {
                return Ok(Some(step));
            }
        }
        if split.is_some() {
            return Ok(split);
        }
        if stop >= H7 {
            if let Some(step) = region::strip(self.board, answer, search.clues())? {
                return Ok(Some(step));
            }
        }
        if stop <= H7 {
            return Ok(None);
        }
        if let Some(step) = self.work.probe("H7", || {
            search.assume_with_budget(stop, false, &mut self.h7_budget)
        })? {
            return Ok(Some(step));
        }
        if self.options.u8c >= 2 && stop > H7_ALL {
            return self.work.probe("H7-all", || {
                search.assume_with_budget(stop, true, &mut self.h7_budget)
            });
        }
        Ok(None)
    }

    fn borrow(&mut self, answer: &AnswerModel) -> Probe {
        let board = self.board;
        // 0/1 はいずれも段階 1。通常の手筋は段階 12 まで。
        for technique in 0..=12 {
            let mut trial = answer.clone();
            let mut recorder = Recorder {
                borrow: Some(Seed::Board),
                ..Recorder::default()
            };
            let mut methods = AnswerMethods::new(board, &mut trial, Some(&mut recorder));
            match solver::borrow_step(&mut methods, technique, &mut self.borrow_cache) {
                Status::Broken => return Err(()),
                Status::Stopped => continue,
                Status::Advanced => {}
            }
            let seed = recorder.borrow.unwrap();
            let Some(reason) = recorder.entries.first().map(|entry| entry.reason) else {
                continue;
            };
            let cells = if let Some(case) = recorder.case_steps.first() {
                case.core().collect()
            } else {
                let writes: Colours = recorder
                    .entries
                    .iter()
                    .map(|entry| (entry.index, entry.state))
                    .collect();
                if matches!(seed, Seed::Room(_)) {
                    writes
                } else {
                    borrow_core(board, answer, writes)?
                }
            };
            if !cells.is_empty() {
                let level = technique.max(1) as u8;
                let mut step = borrowed(seed, level, reason, cells);
                step.borrow_detail = Some(borrowed::Detail::new(
                    board,
                    answer,
                    seed,
                    level,
                    reason,
                    Some(&recorder),
                ));
                return Ok(Some(step));
            }
        }
        if !self.options.no_trial {
            for (level, enabled) in [
                (LEVEL_SHALLOW_TRIAL, true),
                (LEVEL_CASE_TRIAL, crate::tuning::case_trial() > 0),
                (LEVEL_DEEP_TRIAL, crate::tuning::nested_trial() > 0),
            ] {
                if !enabled {
                    continue;
                }
                let mut trial = answer.clone();
                let (status, cell) = solver::borrow_trial(board, &mut trial, level);
                match status {
                    Status::Broken => return Err(()),
                    Status::Stopped => continue,
                    Status::Advanced => {}
                }
                let writes = difference(answer, &trial);
                let reason = if trial.is_unknown(cell) {
                    TRIAL_ANY_CASE
                } else {
                    TRIAL_CONTRADICTION
                };
                let cells = borrow_core(board, answer, writes)?;
                if !cells.is_empty() {
                    let seed = Seed::Cell(cell);
                    let mut step = borrowed(seed, level, reason, cells);
                    step.borrow_detail = Some(borrowed::Detail::new(
                        board, answer, seed, level, reason, None,
                    ));
                    return Ok(Some(step));
                }
            }
        }
        Ok(None)
    }
}

fn difference(before: &AnswerModel, after: &AnswerModel) -> Colours {
    after
        .cells()
        .iter()
        .copied()
        .enumerate()
        .filter(|&(cell, state)| state != CellState::Unknown && before.is_unknown(cell))
        .collect()
}

fn borrowed(seed: Seed, level: u8, reason: &'static str, cells: Colours) -> Move {
    let mut step = Move::new(HX, cells.len(), seed, cells);
    step.borrowed = Some((level, reason));
    step
}

// U3 と同じく、芯を順に置いて短い部屋探索を含む後続を閉じる。
fn borrow_core(board: &Board, answer: &AnswerModel, writes: Colours) -> Result<Colours, ()> {
    let mut closure = answer.clone();
    let mut core = Vec::new();
    for (cell, state) in writes {
        if closure.state(cell) == state {
            continue;
        }
        closure.set(cell, state).map_err(|_| ())?;
        core.push((cell, state));
        if settle(board, &mut closure) == Status::Broken {
            return Err(());
        }
    }
    Ok(core)
}
