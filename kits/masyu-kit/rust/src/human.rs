//! 人が解く順をなぞる解き方。難易度の材料を数えるために使う。
//!
//! `solver::run_all` は 1 巡で盤面全体に全部の手筋をかける。こちらは
//! 1 か所ずつ進める。
//!
//! 1. マスの次数(線の延長と行き止まりの ×)は手間なしで閉じる。
//! 2. いちばん易しい手筋から順に「いま使える場所」を集め、あれば
//!    直前に線を引いた場所にいちばん近い 1 か所だけ進めて 1. に戻る。
//! 3. どの手筋も使えなければ仮定に入る。短い読みで矛盾が出る仮定を選ぶ。
//!
//! 1 歩ごとに、使った手筋・使える場所の数・直前からの距離・小ループ禁で
//! たどった線の長さ・仮定の読みの長さを残す。

use crate::answer_methods::{AnswerMethods, Recorder};
use crate::answer_model::{AnswerModel, EdgeState};
use crate::board::{Board, NO_EDGE, WHITE};
use crate::solution::validate_solution;
use crate::solver::SolveStatus;
use crate::status::Status;
use crate::techniques::connectivity::connectivity;
use crate::techniques::cut_parity::cut_parity;
use crate::techniques::degree::degree;
use crate::techniques::inout::inout;
use crate::techniques::passage::passage;
use crate::techniques::pearl_basic::pearl_basic;
use crate::techniques::pearl_cases::{black_cases, white_cases, Case};
use crate::techniques::pinch::pinch;
use crate::techniques::region_parity::region_parity;
use crate::techniques::small_loop_ban::small_loop_ban;
use crate::techniques::white_neighbours::white_neighbours;

type Technique = fn(&mut AnswerMethods<'_>) -> Status;

/// 丸と線のすぐ近くだけを見る手筋。番号が `Step::kind` になる。
const NEAR: [Technique; 3] = [pearl_basic, white_neighbours, small_loop_ban];
/// 盤面全体を見る手筋。`Step::kind` は 3〜7(連結性・カット偶奇・領域の出入り・
/// 通路・くびれ)。
const WIDE: [Technique; 5] = [connectivity, cut_parity, region_parity, passage, pinch];
pub const KIND_SMALL_LOOP: u8 = 2;
/// 盤面全体を見る手筋の最初の番号。
pub const KIND_WIDE: u8 = 3;
/// 内と外。近くだけの読みで決まらないときに使う。
pub const KIND_INOUT: u8 = 8;
/// 読み。丸の通り方を並べる。
pub const KIND_READ_PEARL: u8 = 9;
/// 読み。線の先の辺を線か × かで読む。
pub const KIND_READ_EDGE: u8 = 10;
/// 読み。盤面全体を見る手筋まで使う(丸の通り方)。
pub const KIND_READ_WIDE_PEARL: u8 = 11;
/// 読み。盤面全体を見る手筋まで使う(線の先の辺)。
pub const KIND_READ_WIDE_EDGE: u8 = 12;
pub const KIND_COUNT: usize = 13;

/// 読みの中で 1 巡に使う手筋(マスの次数は別に閉じる)。
const READ_NEAR: [Technique; 3] = [pearl_basic, white_neighbours, small_loop_ban];
const READ_WIDE: [Technique; 8] = [
    pearl_basic,
    white_neighbours,
    small_loop_ban,
    connectivity,
    cut_parity,
    region_parity,
    passage,
    inout,
];
/// 浅い読みから順に試す打ち切りの巡数。
const CAPS: [u32; 6] = [1, 2, 4, 8, 16, u32::MAX];

pub struct HumanOptions {
    /// 読みに使う手間の上限(手筋 1 回につき盤面のマス数を数える)。
    pub budget: u64,
}

/// これを超える読みは「深い仮定が要る」と同じ扱いにする。
pub const DEFAULT_BUDGET: u64 = 400_000_000;

impl Default for HumanOptions {
    fn default() -> Self {
        HumanOptions {
            budget: DEFAULT_BUDGET,
        }
    }
}

struct Meter {
    used: u64,
    limit: u64,
    unit: u64,
}

impl Meter {
    fn tick(&mut self) {
        self.used += self.unit;
    }
    fn spent(&self) -> bool {
        self.used > self.limit
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Step {
    pub kind: u8,
    /// この 1 歩で決めた辺の数(線と ×)。
    pub edges: u16,
    /// そのうち線の数。
    pub lines: u16,
    /// 同じ手筋が使えた場所の数。仮定では、矛盾が出る仮定の数。
    pub width: u16,
    /// 直前に線を引いた場所からの距離(マスの半分が 1)。
    pub dist: u16,
    /// 小ループ禁ではたどった線の長さ、読みでは決まるまでの巡数。
    pub trace: u16,
    /// 読みで、矛盾した場合を読むのに決めた辺の数。
    pub cost: u16,
    /// この 1 歩のあと、マスの次数だけで決まった辺の数。
    pub free: u16,
    /// この 1 歩の前に残っていた未確定の辺の数。
    pub unknown: u16,
}

pub struct HumanOutcome {
    /// Stopped は「ここから先は読みの中でさらに読むことになる」か、手間の上限。
    pub status: SolveStatus,
    /// 手間の上限で止めた。
    pub out_of_budget: bool,
    pub work: u64,
    pub steps: Vec<Step>,
    /// 最初にマスの次数だけで決まった辺の数。
    pub opening_free: u16,
    pub answer: AnswerModel,
}

fn point(board: &Board, edge: usize) -> (i32, i32) {
    let [a, b] = board.edge_cells(edge);
    let (ax, ay) = board.position(a);
    let (bx, by) = board.position(b);
    ((ax + bx) as i32, (ay + by) as i32)
}

fn distance(focus: &[(i32, i32)], points: &[(i32, i32)]) -> u16 {
    let mut best = i32::MAX;
    for &(fx, fy) in focus {
        for &(px, py) in points {
            best = best.min((fx - px).abs().max((fy - py).abs()));
        }
    }
    if best == i32::MAX {
        0
    } else {
        best as u16
    }
}

/// マスの次数だけで進める。決めた辺を返す。
fn close_degree(board: &Board, answer: &mut AnswerModel) -> Result<Vec<(usize, EdgeState)>, ()> {
    let mut all = Vec::new();
    loop {
        let mut recorder = Recorder::default();
        let status = {
            let mut methods = AnswerMethods::new(board, answer, Some(&mut recorder));
            degree(&mut methods)
        };
        all.extend(recorder.entries.iter().map(|e| (e.edge, e.state)));
        match status {
            Status::Broken => return Err(()),
            Status::Advanced => continue,
            Status::Stopped => return Ok(all),
        }
    }
}

/// いまの盤面で手筋が決められる辺。盤面は変えない。
fn available(
    board: &Board,
    answer: &AnswerModel,
    technique: Technique,
) -> Result<Vec<(usize, EdgeState)>, ()> {
    let mut copy = answer.clone();
    let mut recorder = Recorder::default();
    let status = {
        let mut methods = AnswerMethods::new(board, &mut copy, Some(&mut recorder));
        technique(&mut methods)
    };
    if status == Status::Broken {
        return Err(());
    }
    Ok(recorder.entries.iter().map(|e| (e.edge, e.state)).collect())
}

/// マスを共有する辺どうしを 1 か所にまとめる。
fn clusters(board: &Board, entries: &[(usize, EdgeState)]) -> Vec<Vec<(usize, EdgeState)>> {
    let mut group: Vec<usize> = (0..entries.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut owner: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (i, &(edge, _)) in entries.iter().enumerate() {
        for cell in board.edge_cells(edge) {
            match owner.get(&cell) {
                Some(&j) => {
                    let (a, b) = (root(&mut group, i), root(&mut group, j));
                    if a != b {
                        group[a.max(b)] = a.min(b);
                    }
                }
                None => {
                    owner.insert(cell, i);
                }
            }
        }
    }
    let mut out: Vec<Vec<(usize, EdgeState)>> = Vec::new();
    let mut slot: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (i, &entry) in entries.iter().enumerate() {
        let r = root(&mut group, i);
        let at = *slot.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[at].push(entry);
    }
    out
}

/// マス a から線をたどってマス b に着くまでの線の本数。
fn segment_length(board: &Board, answer: &AnswerModel, a: usize, b: usize) -> u16 {
    let mut length = 0u16;
    let mut cell = a;
    let mut came = NO_EDGE;
    while cell != b {
        let next = board
            .incident(cell)
            .iter()
            .copied()
            .find(|&e| e != NO_EDGE && e != came && answer.is_line(e));
        let Some(edge) = next else { break };
        came = edge;
        cell = board.other_cell(edge, cell);
        length += 1;
        if length as usize > board.edge_count() {
            break;
        }
    }
    length
}

/// 読みの結果。1 通りを置いて、何巡めに矛盾したか(しなければ None)と、
/// 各辺が何巡めに決まったかを持つ。
struct Reading {
    refuted: Option<u32>,
    when: Vec<u32>,
    state: AnswerModel,
    cost: u32,
}

const NEVER: u32 = u32::MAX;

/// 1 通りを置いて読む。1 巡は「丸まわりの手筋を 1 回ずつ」で、マスの次数は
/// 巡の数に入れない(線の延長は読みの長さに数えない)。`cap` 巡で打ち切る。
fn read_case(
    board: &Board,
    base: &AnswerModel,
    case: &Case,
    techniques: &[Technique],
    cap: u32,
    meter: &mut Meter,
) -> Reading {
    let mut state = base.clone();
    let mut when = vec![NEVER; board.edge_count()];
    let mut cost = 0u32;
    for &(edge, s) in case {
        match state.set(board, edge, s) {
            Ok(true) => when[edge] = 0,
            Ok(false) => {}
            Err(_) => {
                return Reading {
                    refuted: Some(0),
                    when,
                    state,
                    cost,
                }
            }
        }
    }
    let mut wave = 0u32;
    loop {
        loop {
            let mut recorder = Recorder::default();
            let status = {
                let mut methods = AnswerMethods::new(board, &mut state, Some(&mut recorder));
                degree(&mut methods)
            };
            meter.tick();
            for e in &recorder.entries {
                when[e.edge] = wave;
            }
            match status {
                Status::Broken => {
                    return Reading {
                        refuted: Some(wave),
                        when,
                        state,
                        cost,
                    }
                }
                Status::Advanced => continue,
                Status::Stopped => break,
            }
        }
        if wave >= cap || meter.spent() {
            break;
        }
        wave += 1;
        let mut advanced = false;
        for technique in techniques {
            let mut recorder = Recorder::default();
            let status = {
                let mut methods = AnswerMethods::new(board, &mut state, Some(&mut recorder));
                technique(&mut methods)
            };
            meter.tick();
            for e in &recorder.entries {
                when[e.edge] = wave;
            }
            cost += recorder.entries.len() as u32;
            match status {
                Status::Broken => {
                    return Reading {
                        refuted: Some(wave),
                        when,
                        state,
                        cost,
                    }
                }
                Status::Advanced => advanced = true,
                Status::Stopped => {}
            }
        }
        if !advanced {
            break;
        }
    }
    Reading {
        refuted: None,
        when,
        state,
        cost,
    }
}

struct Found {
    level: u32,
    cost: u32,
    edges: Vec<(usize, EdgeState)>,
}

/// 場合分け 1 つぶん。どの場合でも(矛盾する場合を除いて)同じに決まる辺を、
/// いちばん浅い読みで決まるものだけ返す。全部の場合が矛盾したら Err。
fn analyse(
    board: &Board,
    base: &AnswerModel,
    cases: &[Case],
    techniques: &[Technique],
    cap: u32,
    meter: &mut Meter,
) -> Result<Option<Found>, ()> {
    let readings: Vec<Reading> = cases
        .iter()
        .map(|case| read_case(board, base, case, techniques, cap, meter))
        .collect();
    if meter.spent() {
        return Ok(None);
    }
    if readings.iter().all(|r| r.refuted.is_some()) {
        return Err(());
    }
    let mut best = NEVER;
    let mut edges: Vec<(usize, EdgeState)> = Vec::new();
    for edge in 0..board.edge_count() {
        if !base.is_unknown(edge) {
            continue;
        }
        for state in [EdgeState::Line, EdgeState::Bar] {
            let mut level = 0u32;
            for r in &readings {
                let seen = if r.state.edge(edge) == state {
                    r.when[edge]
                } else {
                    NEVER
                };
                level = level.max(seen.min(r.refuted.unwrap_or(NEVER)));
                if level > best {
                    break;
                }
            }
            if level == NEVER || level > best {
                continue;
            }
            if level < best {
                best = level;
                edges.clear();
            }
            edges.push((edge, state));
        }
    }
    if best == NEVER {
        return Ok(None);
    }
    let cost = readings
        .iter()
        .map(|r| match r.refuted {
            Some(d) if d <= best => r.cost,
            _ => 0,
        })
        .sum();
    Ok(Some(Found {
        level: best,
        cost,
        edges,
    }))
}

struct Pick {
    kind: u8,
    found: Found,
    dist: u16,
    width: u16,
}

/// 丸の通り方と、線の先の辺(線か × か)を読んで、いちばん浅い読みで
/// 決まるものを選ぶ。同じ深さなら直前の場所に近いもの。
fn shortest_reading(
    board: &Board,
    answer: &AnswerModel,
    focus: &[(i32, i32)],
    techniques: &[Technique],
    cap: u32,
    kinds: (u8, u8),
    meter: &mut Meter,
) -> Result<Option<Pick>, ()> {
    let mut best: Option<Pick> = None;
    let mut width = 0u16;
    let offer = |kind: u8, found: Found, best: &mut Option<Pick>, width: &mut u16| {
        let points: Vec<(i32, i32)> = found.edges.iter().map(|&(e, _)| point(board, e)).collect();
        let dist = distance(focus, &points);
        match best {
            Some(b) if found.level > b.found.level => return,
            Some(b) if found.level == b.found.level => {
                *width = width.saturating_add(1);
                if dist >= b.dist {
                    return;
                }
            }
            _ => *width = 1,
        }
        *best = Some(Pick {
            kind,
            found,
            dist,
            width: 0,
        });
    };
    for &(cell, pearl) in board.pearls() {
        if board
            .incident(cell)
            .iter()
            .all(|&e| e == NO_EDGE || !answer.is_unknown(e))
        {
            continue;
        }
        let cases = if pearl == WHITE {
            white_cases(board, cell)
        } else {
            black_cases(board, cell)
        };
        if let Some(found) = analyse(board, answer, &cases, techniques, cap, meter)? {
            offer(kinds.0, found, &mut best, &mut width);
        }
    }
    for edge in 0..board.edge_count() {
        if !answer.is_unknown(edge) {
            continue;
        }
        let [a, b] = board.edge_cells(edge);
        if answer.line_count(a) == 0
            && answer.line_count(b) == 0
            && !board.is_pearl(a)
            && !board.is_pearl(b)
        {
            continue;
        }
        let cases = [vec![(edge, EdgeState::Line)], vec![(edge, EdgeState::Bar)]];
        if let Some(found) = analyse(board, answer, &cases, techniques, cap, meter)? {
            offer(kinds.1, found, &mut best, &mut width);
        }
    }
    if meter.spent() {
        return Ok(None);
    }
    Ok(best.map(|mut b| {
        b.width = width;
        b
    }))
}

type Found1 = Result<Option<(Step, Vec<(usize, EdgeState)>)>, ()>;

pub fn solve_human(board: &Board, options: &HumanOptions) -> HumanOutcome {
    let mut answer = AnswerModel::new(board);
    let mut meter = Meter {
        used: 0,
        limit: options.budget,
        unit: board.cell_count() as u64,
    };
    let mut steps: Vec<Step> = Vec::new();
    let mut focus: Vec<(i32, i32)> = Vec::new();
    let mut broken = false;

    let opening_free = match close_degree(board, &mut answer) {
        Ok(entries) => entries.len() as u16,
        Err(()) => {
            broken = true;
            0
        }
    };

    'outer: while !broken && !answer.is_complete(board) {
        let unknown = answer.unknown_count() as u16;

        // 手筋 1 つぶん。使える場所のうち直前の場所にいちばん近い 1 か所。
        let ladder = |kind: u8, technique: Technique, answer: &AnswerModel| -> Found1 {
            let entries = available(board, answer, technique)?;
            if entries.is_empty() {
                return Ok(None);
            }
            let groups = clusters(board, &entries);
            let width = groups.len() as u16;
            let (dist, chosen) = groups
                .into_iter()
                .map(|g| {
                    let points: Vec<(i32, i32)> = g.iter().map(|&(e, _)| point(board, e)).collect();
                    (distance(&focus, &points), g)
                })
                .min_by_key(|(d, _)| *d)
                .unwrap();
            let mut trace = 0u16;
            if kind == KIND_SMALL_LOOP {
                for &(edge, _) in &chosen {
                    let [a, b] = board.edge_cells(edge);
                    trace = trace.max(segment_length(board, answer, a, b));
                }
            }
            Ok(Some((
                Step {
                    kind,
                    width,
                    dist,
                    trace,
                    unknown,
                    ..Step::default()
                },
                chosen,
            )))
        };
        let mut found: Found1 = Ok(None);
        for (kind, &technique) in NEAR.iter().chain(WIDE.iter()).enumerate() {
            found = ladder(kind as u8, technique, &answer);
            if !matches!(found, Ok(None)) {
                break;
            }
        }
        if matches!(found, Ok(None)) {
            let plans: [(&[Technique], (u8, u8)); 2] = [
                (&READ_NEAR, (KIND_READ_PEARL, KIND_READ_EDGE)),
                (&READ_WIDE, (KIND_READ_WIDE_PEARL, KIND_READ_WIDE_EDGE)),
            ];
            'plans: for (index, (techniques, kinds)) in plans.into_iter().enumerate() {
                // 近くだけの読みで決まらなければ、盤面全体の読みの前に「内と外」を見る。
                if index == 1 {
                    found = ladder(KIND_INOUT, inout, &answer);
                    if !matches!(found, Ok(None)) {
                        break 'plans;
                    }
                }
                for cap in CAPS {
                    let pick = shortest_reading(
                        board, &answer, &focus, techniques, cap, kinds, &mut meter,
                    );
                    if meter.spent() {
                        break 'outer;
                    }
                    found = pick.map(|pick| {
                        pick.map(|pick| {
                            (
                                Step {
                                    kind: pick.kind,
                                    width: pick.width,
                                    dist: pick.dist,
                                    trace: pick.found.level.min(u32::from(u16::MAX)) as u16,
                                    cost: pick.found.cost.min(u32::from(u16::MAX)) as u16,
                                    unknown,
                                    ..Step::default()
                                },
                                pick.found.edges,
                            )
                        })
                    });
                    if !matches!(found, Ok(None)) {
                        break 'plans;
                    }
                }
            }
        }
        let step = match found {
            Err(()) => {
                broken = true;
                break 'outer;
            }
            Ok(s) => s,
        };
        // ここから先は読みの中でさらに読むことになる。人の順はここで止める。
        if step.is_none() {
            break 'outer;
        }

        let (mut one, chosen) = step.unwrap();
        let mut points = Vec::new();
        for &(edge, state) in &chosen {
            match answer.set(board, edge, state) {
                Ok(true) => {
                    one.edges += 1;
                    if state == EdgeState::Line {
                        one.lines += 1;
                    }
                    points.push(point(board, edge));
                }
                Ok(false) => {}
                Err(_) => {
                    broken = true;
                    break 'outer;
                }
            }
        }
        match close_degree(board, &mut answer) {
            Ok(free) => {
                one.free = free.len() as u16;
                for (edge, state) in free {
                    if state == EdgeState::Line {
                        points.push(point(board, edge));
                    }
                }
            }
            Err(()) => broken = true,
        }
        if !points.is_empty() {
            focus = points;
        }
        steps.push(one);
    }

    let status = if broken {
        SolveStatus::Broken
    } else if answer.is_complete(board) {
        if validate_solution(board, &answer).is_empty() {
            SolveStatus::Completed
        } else {
            SolveStatus::Broken
        }
    } else {
        SolveStatus::Stopped
    };
    HumanOutcome {
        status,
        out_of_budget: meter.spent(),
        work: meter.used,
        steps,
        opening_free,
        answer,
    }
}

/// 1 行の JSON にする(調べる道具が読む)。
pub fn to_json(board: &Board, outcome: &HumanOutcome) -> String {
    let whites = board
        .pearls()
        .iter()
        .filter(|&&(_, c)| c == crate::board::WHITE)
        .count();
    let blacks = board.pearls().len() - whites;
    let turns = (0..board.cell_count())
        .filter(|&c| {
            let i = board.incident(c);
            let line = |d: usize| i[d] != NO_EDGE && outcome.answer.is_line(i[d]);
            outcome.answer.line_count(c) == 2 && !(line(0) && line(2)) && !(line(1) && line(3))
        })
        .count();
    let steps: Vec<String> = outcome
        .steps
        .iter()
        .map(|s| {
            format!(
                "[{},{},{},{},{},{},{},{},{}]",
                s.kind, s.edges, s.lines, s.width, s.dist, s.trace, s.free, s.unknown, s.cost
            )
        })
        .collect();
    format!(
        "{{\"status\":\"{}\",\"cols\":{},\"rows\":{},\"whites\":{},\"blacks\":{},\"edges\":{},\"loop\":{},\"turns\":{},\"left\":{},\"opening_free\":{},\"work\":{},\"out_of_budget\":{},\"steps\":[{}]}}",
        match outcome.status {
            SolveStatus::Completed => "COMPLETED",
            SolveStatus::Stopped => "STOPPED",
            SolveStatus::Broken => "BROKEN",
        },
        board.cols,
        board.rows,
        whites,
        blacks,
        board.edge_count(),
        outcome.answer.line_total(),
        turns,
        outcome.answer.unknown_count(),
        outcome.opening_free,
        outcome.work,
        outcome.out_of_budget,
        steps.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzlink::decode_url;

    #[test]
    fn the_pzprjs_sample_is_solved_step_by_step() {
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let outcome = solve_human(&board, &HumanOptions::default());
        assert_eq!(outcome.status, SolveStatus::Completed);
        assert!(!outcome.out_of_budget);
        assert!(!outcome.steps.is_empty());
        // 1 歩ごとに未確定の辺は減っていく。
        assert!(outcome
            .steps
            .windows(2)
            .all(|w| w[1].unknown < w[0].unknown));
    }

    #[test]
    fn every_step_agrees_with_the_answer() {
        // 人の順で決めた辺は、ふつうの解き方の答えと同じ。
        let board = decode_url("mashu/6/6/1063000i3000").unwrap();
        let human = solve_human(&board, &HumanOptions::default());
        let usual = crate::solver::run_all(&board, crate::solver::SolveOptions::default());
        for edge in 0..board.edge_count() {
            if !human.answer.is_unknown(edge) && !usual.answer.is_unknown(edge) {
                assert_eq!(human.answer.edge(edge), usual.answer.edge(edge));
            }
        }
    }

    #[test]
    fn an_empty_board_stops_instead_of_guessing() {
        // 丸のない盤面は答えが 1 つに決まらない。読みで決まる辺がなくなったら止まる。
        let board = Board::new(4, 4, vec![0; 16]).unwrap();
        let outcome = solve_human(&board, &HumanOptions::default());
        assert_eq!(outcome.status, SolveStatus::Stopped);
    }

    #[test]
    fn a_spent_budget_stops_the_reading() {
        // 盤面のまんなかに白丸が 1 つ。手筋では決まらず、すぐ読みに入る。
        let mut cells = vec![0; 36];
        cells[14] = WHITE;
        let board = Board::new(6, 6, cells).unwrap();
        let outcome = solve_human(&board, &HumanOptions { budget: 0 });
        assert_eq!(outcome.status, SolveStatus::Stopped);
        assert!(outcome.out_of_budget);
    }

    #[test]
    fn a_segment_is_measured_along_its_lines() {
        let board = Board::new(3, 3, vec![0; 9]).unwrap();
        let mut answer = AnswerModel::new(&board);
        for e in [0, 1] {
            answer.set(&board, e, EdgeState::Line).unwrap();
        }
        assert_eq!(segment_length(&board, &answer, 0, 2), 2);
    }

    #[test]
    fn edges_sharing_a_cell_form_one_place() {
        let board = Board::new(4, 4, vec![0; 16]).unwrap();
        let right = |x: usize, y: usize| board.incident(board.index(x, y))[crate::board::RIGHT];
        let entries = vec![
            (right(0, 0), EdgeState::Line),
            (right(1, 0), EdgeState::Line),
            (right(2, 3), EdgeState::Bar),
        ];
        assert_eq!(clusters(&board, &entries).len(), 2);
    }
}
