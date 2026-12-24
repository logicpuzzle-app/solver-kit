//! 枝は H1a〜H1d と指定された部屋の読みを、順に一度ずつ適用して 1 巡とする。
use crate::answer_methods::AnswerMethods;
use crate::answer_model::{AnswerModel, CellState};
use crate::board::Board;
use crate::profile::measure;
use crate::solution::validate_solution;
use crate::status::Status;
use crate::techniques::{
    cases::{case_conclusion, CaseCache, BASIC},
    room_patterns::Listing,
};
use crate::work;

use super::{
    rooms::{RoomRounds, Rooms},
    BranchReading, Colours, Move, Options, Probe, Seed, H5, H6, H6R, H7, H7_ALL, H9A, H9B,
};

pub(super) mod nested;

const LIST_BUDGET: usize = 5_000;

pub(super) struct Cases(Seed, Vec<Colours>);

pub(super) fn seeds(
    board: &Board,
    answer: &AnswerModel,
    clues: &[(usize, i32)],
    four_options: bool,
) -> Result<Vec<Cases>, ()> {
    if !work::spend((board.windows().len() * 8) as u64) {
        return Ok(Vec::new());
    }
    let mut seeds = Vec::new();
    let mut listing = Listing::new(board, answer)?;
    let room_limit = if four_options { 4 } else { 3 };
    for &(room, want) in clues {
        if let Some(cases) = room_seed(board, answer, &mut listing, room, want, room_limit)? {
            seeds.push(cases);
        }
    }
    for id in 0..board.windows().len() {
        if let Some(cases) = window_seed(board, answer, id) {
            seeds.push(cases);
        }
    }
    Ok(seeds)
}

fn room_seed(
    board: &Board,
    answer: &AnswerModel,
    listing: &mut Listing<'_>,
    room: usize,
    want: i32,
    limit: usize,
) -> Result<Option<Cases>, ()> {
    if board
        .room(room)
        .cells
        .iter()
        .filter(|&&cell| answer.is_unknown(cell))
        .take(2)
        .count()
        < 2
    {
        return Ok(None);
    }
    Ok(listing
        .patterns(room, want, limit + 1, LIST_BUDGET)?
        .filter(|choices| (2..=limit).contains(&choices.len()))
        .map(|choices| Cases(Seed::Room(room), choices)))
}

fn window_seed(board: &Board, answer: &AnswerModel, id: usize) -> Option<Cases> {
    let window = &board.windows()[id];
    if window.iter().any(|&cell| answer.is_black(cell)) {
        return None;
    }
    let open: Vec<_> = window
        .iter()
        .copied()
        .filter(|&cell| answer.is_unknown(cell))
        .take(4)
        .collect();
    (2..=3).contains(&open.len()).then(|| {
        Cases(
            Seed::Window(id),
            open.into_iter()
                .map(|cell| vec![(cell, CellState::Black)])
                .collect(),
        )
    })
}

#[derive(Clone)]
struct Branch {
    trial: AnswerModel,
    unknown_after_assumption: usize,
    decided: usize,
    broken: Option<usize>,
    broken_reason: Option<&'static str>,
    settled: bool,
    assumption: Colours,
    used: BranchReading,
    hw_used: bool,
}

impl Branch {
    fn new(before: &AnswerModel, assumption: Colours) -> Result<Self, ()> {
        if !work::spend((2 * before.cells().len() + 8 * assumption.len() + 64) as u64) {
            return Err(());
        }
        let mut trial = before.clone();
        for &(cell, state) in &assumption {
            trial.set(cell, state).map_err(|_| ())?;
        }
        Ok(Self {
            unknown_after_assumption: before.unknown_count() - assumption.len(),
            trial,
            decided: 0,
            broken: None,
            broken_reason: None,
            settled: false,
            assumption,
            used: BranchReading::H1,
            hw_used: false,
        })
    }
}

#[derive(Clone)]
struct Split {
    seed: Seed,
    branches: Vec<Branch>,
}

#[derive(Clone, Copy)]
pub(super) struct AssumptionBudget {
    remaining: Option<usize>,
    pub used: usize,
    pub cutoffs: usize,
}

impl AssumptionBudget {
    pub fn new(remaining: Option<usize>) -> Self {
        Self {
            remaining,
            used: 0,
            cutoffs: 0,
        }
    }

    fn spend(&mut self, weight: usize) -> bool {
        if let Some(remaining) = &mut self.remaining {
            let Some(rest) = remaining.checked_sub(weight) else {
                self.cutoffs += 1;
                return false;
            };
            *remaining = rest;
        }
        self.used += weight;
        true
    }
}

/// 同じ仮定・同じ巡でも、弱い読みと強い読みで入口が同じときだけ共有する。
struct RoundMemo<T> {
    before: AnswerModel,
    after: AnswerModel,
    result: T,
}

fn reuse_round<T: Copy>(
    memo: Option<&mut Option<RoundMemo<T>>>,
    answer: &mut AnswerModel,
    advance: impl FnOnce(&mut AnswerModel) -> T,
) -> T {
    let Some(memo) = memo else {
        return advance(answer);
    };
    if let Some(last) = memo {
        if last.before.cells() == answer.cells() {
            answer.clone_from(&last.after);
            return last.result;
        }
    }
    let before = answer.clone();
    let result = advance(answer);
    *memo = Some(RoundMemo {
        before,
        after: answer.clone(),
        result,
    });
    result
}

#[derive(Default)]
struct AssumptionMemo {
    basic: Option<RoundMemo<(Option<&'static str>, bool)>>,
    local: Option<RoundMemo<Result<bool, ()>>>,
}

pub(super) fn one_basic_round(
    board: &Board,
    rooms: &mut Rooms,
    placed: &AnswerModel,
    options: Options,
) -> Option<(&'static str, bool)> {
    let options = Options {
        branch_window_wall: true,
        ..options
    };
    let mut search = Search::new(board, rooms, placed, options).after_shapes();
    let mut branch = Branch::new(placed, Vec::new()).ok()?;
    search.advance(&mut branch, 1, BranchReading::H1);
    branch.broken_reason.map(|rule| (rule, branch.hw_used))
}

pub(super) struct Search<'a, 'r> {
    board: &'a Board,
    rooms: &'r mut Rooms,
    answer: &'a AnswerModel,
    options: Options,
    room_rounds: RoomRounds,
    shapes_exhausted: bool,
    case_cache: CaseCache,
    references: std::collections::HashMap<Seed, Colours>,
}

impl<'a, 'r> Search<'a, 'r> {
    pub fn new(
        board: &'a Board,
        rooms: &'r mut Rooms,
        answer: &'a AnswerModel,
        options: Options,
    ) -> Self {
        Self {
            board,
            rooms,
            answer,
            options,
            room_rounds: RoomRounds::new(!options.h7_legacy),
            shapes_exhausted: false,
            case_cache: CaseCache::default(),
            references: Default::default(),
        }
    }

    pub(super) fn clues(&self) -> &[(usize, i32)] {
        &self.rooms.clues
    }

    pub fn after_shapes(mut self) -> Self {
        // H2a は全マス未確定の部屋が対象。色を足す枝では新たに対象になる部屋はない。
        self.shapes_exhausted = true;
        self
    }

    fn readings(&self) -> impl Iterator<Item = BranchReading> {
        let limit = self.options.branch;
        let exhausted = self.shapes_exhausted;
        BranchReading::ALL
            .into_iter()
            .take_while(move |&reading| reading <= limit)
            .filter(move |&reading| !exhausted || reading != BranchReading::H2)
    }

    fn room_round(
        &mut self,
        branch: &mut Branch,
        reading: BranchReading,
        profile: bool,
        local_memo: Option<&mut Option<RoundMemo<Result<bool, ()>>>>,
    ) -> Result<(), &'static str> {
        let mut apply = |level, name, writes: Result<bool, ()>| {
            if !matches!(writes, Ok(false)) {
                branch.used = branch.used.max(level);
            }
            writes.map(|_| ()).map_err(|_| name)
        };
        if reading >= BranchReading::H2 && !self.shapes_exhausted {
            apply(
                BranchReading::H2,
                "部屋の形",
                self.rooms.shape_round(self.board, &mut branch.trial),
            )?;
        }
        if reading >= BranchReading::H3 {
            apply(
                BranchReading::H3,
                "部屋の残り",
                reuse_round(local_memo, &mut branch.trial, |trial| {
                    let mut run = || self.room_rounds.residual(self.board, self.rooms, trial);
                    if profile {
                        measure("H7-residual", run)
                    } else {
                        run()
                    }
                }),
            )?;
        }
        if reading >= BranchReading::H4 {
            apply(BranchReading::H4, "周りつきの部屋", {
                let mut run = || {
                    self.room_rounds.outside(
                        self.board,
                        self.rooms,
                        &mut branch.trial,
                        self.options.u8c >= 3,
                    )
                };
                if profile {
                    measure("H7-outside", run)
                } else {
                    run()
                }
            })?;
        }
        Ok(())
    }

    fn advance(&mut self, branch: &mut Branch, round: usize, reading: BranchReading) {
        self.advance_round(branch, round, reading, false, None);
    }

    fn advance_round(
        &mut self,
        branch: &mut Branch,
        round: usize,
        reading: BranchReading,
        profile: bool,
        memo: Option<&mut AssumptionMemo>,
    ) {
        if branch.broken.is_some() || branch.settled {
            return;
        }
        let (basic, local) = match memo {
            Some(memo) => (Some(&mut memo.basic), Some(&mut memo.local)),
            None => (None, None),
        };
        if !work::spend((7 * self.board.cell_count() + 64) as u64) {
            return;
        }
        let old = branch.decided;
        let (basic_broken, hw_used) = reuse_round(basic, &mut branch.trial, |trial| {
            let mut run = || {
                let mut methods = AnswerMethods::new(self.board, trial, None);
                let broken = BASIC[..4]
                    .iter()
                    .zip(["数字", "黒の隣", "3 連続禁", "分断禁"])
                    .find_map(|(technique, name)| {
                        let status = technique(&mut methods);
                        (status == Status::Broken).then_some(name)
                    });
                if broken.is_some() || !self.options.branch_window_wall || work::cut() {
                    return (broken, false);
                }
                let Ok(Some(step)) = super::window_wall::branch(self.board, trial) else {
                    return (None, false);
                };
                step.apply(trial).expect("HW only writes unknown cells");
                (None, true)
            };
            if profile {
                measure("H7-basic", run)
            } else {
                run()
            }
        });
        branch.hw_used |= hw_used;
        let reason = basic_broken
            .or_else(|| self.room_round(branch, reading, profile, local).err())
            .or_else(|| {
                if !branch.trial.is_complete() {
                    return None;
                }
                use crate::solution::ValidationError;
                validate_solution(self.board, &branch.trial)
                    .first()
                    .map(|error| match error {
                        ValidationError::RoomClueMismatch { .. } => "数字",
                        ValidationError::AdjacentBlack { .. } => "黒の隣",
                        ValidationError::WhiteCrossesThreeRooms { .. } => "3 連続禁",
                        ValidationError::WhiteNotConnected { .. } => "分断禁",
                        ValidationError::Incomplete { .. } => unreachable!(),
                    })
            });
        branch.decided = branch.unknown_after_assumption - branch.trial.unknown_count();
        if let Some(reason) = reason {
            branch.broken = Some(round);
            branch.broken_reason = Some(reason);
        }
        branch.settled = old == branch.decided || branch.trial.is_complete();
    }

    fn splits(&self, cases: Vec<Cases>) -> Result<Vec<Split>, ()> {
        cases
            .into_iter()
            .map(|Cases(seed, choices)| {
                let branches = choices
                    .into_iter()
                    .map(|assumption| Branch::new(self.answer, assumption))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Split { seed, branches })
            })
            .collect()
    }

    fn common(&mut self, split: &Split, round: usize) -> Probe {
        let broken = split
            .branches
            .iter()
            .filter(|branch| branch.broken.is_some())
            .count();
        let reduced = self.options.u8c >= 2 && split.branches.len() == 3 && broken == 1;
        if broken != 0 && !reduced {
            return Ok(None);
        }
        if !work::spend((2 * self.board.cell_count()) as u64) {
            return Ok(None);
        }
        let mut cells = shared(self.answer, &split.branches)?;
        if cells.is_empty() {
            return Ok(None);
        }
        let amount = split.branches.iter().map(|branch| branch.decided).sum();
        let used = split
            .branches
            .iter()
            .map(|branch| branch.used)
            .max()
            .unwrap();
        let mut step = if reduced {
            let reference = match self.references.entry(split.seed) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let choices: Vec<_> = split
                        .branches
                        .iter()
                        .map(|branch| branch.assumption.clone())
                        .collect();
                    entry.insert(case_conclusion(
                        self.board,
                        self.answer,
                        &choices,
                        &mut self.case_cache,
                    )?)
                }
            };
            cells.retain(|target| reference.contains(target));
            if cells.is_empty() {
                return Ok(None);
            }
            let mut step = Move::new(used.stage(H6R, round), amount, split.seed, cells);
            step.case_reference = Some(reference.clone());
            step.broken_branches = Some(1);
            step.eliminated = split
                .branches
                .iter()
                .filter(|branch| branch.broken.is_some())
                .map(|branch| branch.assumption.clone())
                .collect();
            step.broken_round = split.branches.iter().find_map(|branch| branch.broken);
            step
        } else {
            Move::new(used.stage(H6, round), amount, split.seed, cells)
        };
        step.rounds = Some(round);
        step.branch_hw = split.branches.iter().any(|branch| branch.hw_used);
        Ok(Some(step))
    }

    fn sole_survivor(&self, split: &Split, round: usize) -> Probe {
        let mut survivors = split
            .branches
            .iter()
            .filter(|branch| branch.broken.is_none());
        let survivor = survivors.next().ok_or(())?;
        if survivors.next().is_some() {
            return Ok(None);
        }
        let failed: Vec<_> = split
            .branches
            .iter()
            .filter(|branch| branch.broken.is_some())
            .collect();
        if !failed.iter().any(|branch| branch.broken == Some(round)) {
            return Ok(None);
        }
        let used = failed.iter().map(|branch| branch.used).max().unwrap();
        let amount = failed.iter().map(|branch| branch.decided).sum();
        let mut step = Move::new(
            used.stage(H5, round),
            amount,
            split.seed,
            survivor.assumption.clone(),
        );
        step.assumption.clone_from(&failed[0].assumption);
        if failed.len() > 1 {
            step.eliminated = failed
                .iter()
                .map(|branch| branch.assumption.clone())
                .collect();
        }
        step.rounds = Some(round);
        step.broken_round = Some(round);
        step.branch_hw = split.branches.iter().any(|branch| branch.hw_used);
        Ok(Some(step))
    }

    pub fn split_with_seeds(&mut self, stop: usize) -> Probe {
        let cases = seeds(
            self.board,
            self.answer,
            &self.rooms.clues,
            self.options.four_options,
        )?;
        self.split(cases, stop)
    }

    fn split(&mut self, cases: Vec<Cases>, stop: usize) -> Probe {
        self.search_splits(cases, stop)
    }

    fn search_splits(&mut self, cases: Vec<Cases>, stop: usize) -> Probe {
        let splits = self.splits(cases)?;
        let mut variants: Vec<_> = self
            .readings()
            .map(|reading| (reading, splits.clone()))
            .collect();
        let mut best_common = None;
        for round in 1..=self.options.rounds {
            let check_broken = BranchReading::H1.stage(H5, round) < stop;
            let check_common = BranchReading::H1.stage(H6, round) < stop
                && best_common
                    .as_ref()
                    .is_none_or(|step: &Move| step.stage >= H6R || step.rounds == Some(round));
            if !check_broken && !check_common {
                break;
            }
            let mut best_broken = None;
            for (reading, splits) in &mut variants {
                for split in splits {
                    let can_eliminate = check_broken
                        && (split.branches.len() == 2
                            || self.options.four_options && matches!(split.seed, Seed::Room(_)));
                    let can_reduce =
                        self.options.u8c >= 2 && stop > H6R && split.branches.len() == 3;
                    if !can_eliminate
                        && (!check_common
                            || !can_reduce && split.branches.iter().any(|b| b.broken.is_some()))
                    {
                        continue;
                    }
                    for branch in &mut split.branches {
                        self.advance(branch, round, *reading);
                        if work::cut() {
                            return Ok(None);
                        }
                    }
                    if can_eliminate {
                        if let Some(step) = self.sole_survivor(split, round)? {
                            if step.stage < stop {
                                step.offer(self.board, &mut best_broken);
                            }
                        }
                    }
                    if check_common {
                        if let Some(step) = self.common(split, round)? {
                            if step.stage < stop {
                                step.offer(self.board, &mut best_common);
                            }
                        }
                    }
                }
                // A stronger profile cannot produce a cheaper proof at the same round.
                if best_broken
                    .as_ref()
                    .is_some_and(|step| step.stage <= reading.stage(H5, round))
                {
                    break;
                }
            }
            if best_broken.is_some() {
                return Ok(best_broken);
            }
        }
        Ok(best_common)
    }

    pub fn sweep(&mut self, stop: usize) -> Probe {
        let limit = if stop <= H9B { 8 } else { 40 };
        let mut seeds = Vec::new();
        let mut listing = Listing::new(self.board, self.answer)?;
        for &(room, want) in &self.rooms.clues {
            if let Some(choices) = listing.patterns(room, want, limit + 1, 8_000)? {
                seeds.push(Cases(Seed::Room(room), choices));
            }
        }
        seeds.sort_by_key(|Cases(seed, choices)| (choices.len(), seed.origin(self.board)));
        for Cases(seed, choices) in seeds {
            let amount = choices.len();
            let mut eliminated = Vec::new();
            let mut common: Option<Colours> = None;
            for assumption in choices {
                let mut branch = Branch::new(self.answer, assumption)?;
                // H9 は全設定で基準と同じ H1+H3・8 巡。
                for round in 1..=8 {
                    self.advance(&mut branch, round, BranchReading::H3);
                    if work::cut() {
                        return Ok(None);
                    }
                    if branch.broken.is_some() || branch.settled {
                        break;
                    }
                }
                if branch.broken.is_some() {
                    eliminated.push(branch.assumption);
                    continue;
                }
                match &mut common {
                    None => common = Some(super::difference(self.answer, &branch.trial)),
                    Some(cells) => cells.retain(|&(cell, state)| branch.trial.state(cell) == state),
                }
                if common.as_ref().is_some_and(Vec::is_empty) {
                    break;
                }
            }
            let cells = common.ok_or(())?;
            if !cells.is_empty() {
                let mut step = Move::new(if amount <= 8 { H9A } else { H9B }, amount, seed, cells);
                step.broken_branches = Some(eliminated.len());
                step.eliminated = eliminated;
                return Ok(Some(step));
            }
        }
        Ok(None)
    }

    pub fn assume_with_budget(
        &mut self,
        stop: usize,
        unrestricted: bool,
        budget: &mut AssumptionBudget,
    ) -> Probe {
        let family = if unrestricted { H7_ALL } else { H7 };
        let end = family + super::MAX_ROUNDS * super::READINGS;
        let weight = self.board.cell_count().div_ceil(100);
        let mut trials = Vec::new();
        for cell in 0..self.board.cell_count() {
            if !self.answer.is_unknown(cell) {
                continue;
            }
            let numbered = |other| {
                self.board
                    .room(self.board.room_id(other))
                    .clue
                    .is_some_and(|n| n >= 0)
            };
            let in_scope = self
                .board
                .neighbours(cell)
                .iter()
                .any(|&other| !self.answer.is_unknown(other) || numbered(other));
            if in_scope == unrestricted {
                continue;
            }
            if budget.remaining.is_some_and(|remaining| remaining < weight) {
                budget.cutoffs += 1;
                return Ok(None);
            }
            for state in [CellState::Black, CellState::White] {
                trials.push(Branch::new(self.answer, vec![(cell, state)])?);
            }
        }
        let mut variants: Vec<_> = self
            .readings()
            .map(|reading| (reading, trials.clone()))
            .collect();
        let mut memos = if self.options.h7_legacy || variants.len() < 2 {
            Vec::new()
        } else {
            (0..trials.len())
                .map(|_| AssumptionMemo::default())
                .collect::<Vec<_>>()
        };
        for round in 1..=self.options.rounds {
            if BranchReading::H1.stage(family, round) >= stop.min(end) {
                break;
            }
            let mut best = None;
            for (reading, trials) in &mut variants {
                for (at, trial) in trials.iter_mut().enumerate() {
                    if trial.settled || trial.broken.is_some() {
                        continue;
                    }
                    if !budget.spend(weight) {
                        // A partial sweep cannot choose the same cheapest proof as a full round.
                        return Ok(None);
                    }
                    self.advance_round(trial, round, *reading, true, memos.get_mut(at));
                    if work::cut() {
                        return Ok(None);
                    }
                    if trial.broken == Some(round) {
                        let stage = trial.used.stage(family, round);
                        if stage >= stop {
                            continue;
                        }
                        let (cell, state) = trial.assumption[0];
                        let other = if state == CellState::White {
                            CellState::Black
                        } else {
                            CellState::White
                        };
                        let mut step =
                            Move::new(stage, trial.decided, Seed::Cell(cell), vec![(cell, other)]);
                        step.branch_hw = trial.hw_used;
                        step.rounds = Some(round);
                        step.broken_round = Some(round);
                        step.assumption.clone_from(&trial.assumption);
                        step.offer(self.board, &mut best);
                    }
                }
                if best
                    .as_ref()
                    .is_some_and(|step| step.stage <= reading.stage(family, round))
                {
                    break;
                }
            }
            if best.is_some() {
                return Ok(best);
            }
        }
        Ok(None)
    }
}

fn shared(before: &AnswerModel, branches: &[Branch]) -> Result<Colours, ()> {
    let mut alive = branches.iter().filter(|branch| branch.broken.is_none());
    let first = alive.next().ok_or(())?;
    let rest: Vec<_> = alive.collect();
    Ok(first
        .trial
        .cells()
        .iter()
        .copied()
        .enumerate()
        .filter(|&(cell, state)| {
            state != CellState::Unknown
                && before.is_unknown(cell)
                && rest.iter().all(|branch| branch.trial.state(cell) == state)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::{attribute, shape_table::rectangle_board};

    #[test]
    fn a_residual_read_finds_a_contradiction_the_first_basic_round_misses() {
        attribute::prepare().unwrap();
        let (board, _) = rectangle_board(7, 6, (2, 2), (3, 2), 3);
        let mut before = AnswerModel::new(&board);
        before.set(board.index(4, 2), CellState::White).unwrap();
        let white = vec![(board.index(4, 3), CellState::White)];
        let mut basic = Branch::new(&before, white.clone()).unwrap();
        let mut extended = Branch::new(&before, white).unwrap();
        let mut rooms = Rooms::new(&board);
        let mut search = Search::new(&board, &mut rooms, &before, Options::default());
        search.advance(&mut basic, 1, BranchReading::H1);
        search.advance(&mut extended, 1, BranchReading::H3);
        assert_eq!(basic.broken, None);
        assert_eq!(
            (extended.broken, extended.used),
            (Some(1), BranchReading::H3)
        );
    }

    #[test]
    fn a_fifth_round_changes_the_stage_from_agreement_to_elimination() {
        let width = 20;
        let vertical = (0..2)
            .flat_map(|y| (0..width - 1).map(move |x| y == 0 && x % 2 == 1))
            .collect();
        let mut clues = vec![Some(1); width as usize / 2];
        clues.push(None);
        let board = Board::new(width, 2, vertical, vec![true; width as usize], clues).unwrap();
        let mut before = AnswerModel::new(&board);
        before
            .set(board.index(width - 1, 0), CellState::White)
            .unwrap();
        let find = |rounds| {
            let cases = Cases(
                Seed::Room(0),
                vec![
                    vec![(0, CellState::Black), (1, CellState::White)],
                    vec![(0, CellState::White), (1, CellState::Black)],
                ],
            );
            let options = Options {
                rounds,
                ..Options::default()
            };
            Search::new(&board, &mut Rooms::new(&board), &before, options)
                .split(vec![cases], H7)
                .unwrap()
                .unwrap()
        };
        assert_eq!(find(3).stage(), "H6.1");
        let deep = find(5);
        assert_eq!((deep.stage(), deep.broken_round), ("H5.5", Some(5)));
        assert_eq!(
            deep.cells,
            vec![(0, CellState::Black), (1, CellState::White)]
        );
    }
}
