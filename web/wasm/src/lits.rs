use super::Pass;
use lits_kit::{self as kit, Puzzle, State};
use serde::Serialize;

const LITS_SEARCH_NODES: u64 = 150;
const LITS_RATING_MAX_CELLS: usize = 20_000;

#[derive(Serialize)]
struct LitsTechnique {
    id: &'static str,
    tier: u8,
    rank: usize,
    // Stuck results have no technique catalogue, so keep the localized name here.
    #[serde(skip_serializing_if = "Option::is_none")]
    name_ja: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_en: Option<&'static str>,
}

#[derive(Serialize)]
struct LitsTechniqueInfo {
    #[serde(flatten)]
    technique: LitsTechnique,
    text_ja: &'static str,
    text_en: &'static str,
}

fn technique_at(rank: usize, include_names: bool) -> LitsTechnique {
    let info = &kit::techniques()[rank];
    LitsTechnique {
        id: info.id,
        tier: info.tier,
        rank,
        name_ja: include_names.then_some(info.name_ja),
        name_en: include_names.then_some(info.name_en),
    }
}

#[derive(Serialize)]
struct LitsAssumption {
    cell: usize,
    black: bool,
}

#[derive(Serialize)]
struct LitsStep {
    technique: &'static str,
    tier: u8,
    rank: usize,
    basic: bool,
    black: Vec<usize>,
    white: Vec<usize>,
    focus: Vec<usize>,
    /// Cells tried in a colour for a trial or a read.
    assumed: Vec<LitsAssumption>,
    rooms: Vec<usize>,
    /// Rounds of basic moves a read needs (1 to 3).
    rounds: Option<u8>,
    /// Marks the assumption forces on the way to the contradiction.
    chain: Vec<(usize, u8)>,
}

#[derive(Serialize)]
struct LitsResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    rooms: Vec<usize>,
    black: Vec<usize>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    /// The default allowance left the board open; `solve_url_more` goes on without limits.
    more_pending: bool,
    top_technique: Option<LitsTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    techniques: Option<Vec<LitsTechniqueInfo>>,
    steps: Option<Vec<LitsStep>>,
}

thread_local! {
    static LITS_COUNTED: std::cell::RefCell<Option<(String, Puzzle, LitsResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_lits(input: &str, node_limit: u64) -> Result<(Puzzle, LitsResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let found = kit::count_solutions(&puzzle, 2, node_limit);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let out = LitsResult {
        kind: "lits",
        cols: puzzle.w(),
        rows: puzzle.h(),
        rooms: puzzle.room_ids().to_vec(),
        black: if solutions == "1" {
            found
                .first
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(i, black)| black.then_some(i))
                .collect()
        } else {
            Vec::new()
        },
        status: if solutions == "?" {
            "STOPPED"
        } else {
            "COMPLETED"
        },
        solutions,
        unknown: usize::from(solutions != "1"),
        rating_hundredths: None,
        more_pending: false,
        rating_pending: matches!(solutions, "1" | "?") && puzzle.len() <= LITS_RATING_MAX_CELLS,
        top_technique: None,
        tier: None,
        step_count: None,
        unsolved: None,
        difficulty_version: kit::DIFFICULTY_VERSION,
        techniques: None,
        steps: None,
    };
    Ok((puzzle, out))
}

fn marks(cells: Vec<(usize, bool)>) -> Vec<LitsAssumption> {
    cells
        .into_iter()
        .map(|(cell, black)| LitsAssumption { cell, black })
        .collect()
}

fn lits_step(step: kit::Step) -> LitsStep {
    let rank = kit::techniques()
        .iter()
        .position(|info| info.id == step.technique)
        .expect("known Lits technique");
    LitsStep {
        technique: step.technique,
        rank,
        tier: step.tier,
        basic: step.tier == 1,
        black: step.black,
        white: step.white,
        focus: step.focus,
        assumed: marks(step.assumed),
        rooms: step.rooms,
        rounds: step.rounds,
        chain: step
            .chain
            .into_iter()
            .map(|(cell, black)| (cell, u8::from(black)))
            .collect(),
    }
}

fn technique_infos() -> Vec<LitsTechniqueInfo> {
    kit::techniques()
        .iter()
        .enumerate()
        .map(|(rank, info)| LitsTechniqueInfo {
            technique: technique_at(rank, true),
            text_ja: info.text_ja,
            text_en: info.text_en,
        })
        .collect()
}

fn black_cells(solved: &kit::Solved) -> Vec<usize> {
    solved
        .black
        .iter()
        .enumerate()
        .filter_map(|(i, color)| (*color == Some(true)).then_some(i))
        .collect()
}

fn rate_lits(puzzle: &Puzzle, mut out: LitsResult, pass: Pass) -> LitsResult {
    out.rating_pending = false;
    if !matches!(out.solutions, "1" | "?") || puzzle.len() > LITS_RATING_MAX_CELLS {
        return out;
    }
    let mut solved = kit::solve(
        puzzle,
        &if pass == Pass::More {
            kit::Limits::unlimited()
        } else {
            kit::Limits::default()
        },
    );
    // The default allowance keeps the steps of the boards it finishes as they were.
    // A board it leaves open goes on without limits: in a later call for the page,
    // which runs cspuz beside it, or at once for a single call.
    if solved.state == State::Stuck && pass == Pass::First {
        out.more_pending = true;
    } else if solved.state == State::Stuck && pass == Pass::Both {
        let more = kit::solve(puzzle, &kit::Limits::unlimited());
        if more.state == State::Solved {
            solved = more;
        }
    }
    if solved.state == State::Broken {
        return out;
    }
    if solved.state == State::Solved {
        let black = black_cells(&solved);
        if out.solutions == "1" && black != out.black {
            return out;
        }
        if out.solutions == "?" {
            // Every step holds in every answer, so a finished board that obeys the rules is the only one.
            let full: Vec<bool> = solved.black.iter().map(|c| *c == Some(true)).collect();
            if kit::check_solution(puzzle, &full).is_err() {
                return out;
            }
            out.solutions = "1";
            out.status = "COMPLETED";
        }
        out.black = black;
        out.unknown = 0;
    }
    let summary = kit::summary(puzzle, &solved);
    out.rating_hundredths = Some((kit::puzsq_rating(&summary) * 100.0).round() as i32 - 50);
    out.top_technique = summary
        .technique_counts
        .iter()
        .rposition(|&count| count > 0)
        .map(|rank| technique_at(rank, solved.state == State::Stuck));
    out.tier = (summary.tier > 0).then_some(summary.tier);
    out.step_count = Some(summary.steps);
    out.unsolved = Some(solved.black.iter().filter(|color| color.is_none()).count());
    if solved.state == State::Solved {
        out.techniques = Some(technique_infos());
        out.steps = Some(solved.steps.into_iter().map(lits_step).collect());
    }
    out
}

pub(super) fn solve_lits(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_lits(input, LITS_SEARCH_NODES)?;
    serde_json::to_string(&rate_lits(&puzzle, out, Pass::Both)).map_err(|e| e.to_string())
}

/// The board again without limits, for a result that came back with `more_pending`.
pub(super) fn solve_lits_more(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_lits(input, LITS_SEARCH_NODES)?;
    serde_json::to_string(&rate_lits(&puzzle, out, Pass::More)).map_err(|e| e.to_string())
}

pub(super) fn solve_lits_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_lits(input, LITS_SEARCH_NODES)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    LITS_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_lits_rating(input: &str) -> Result<String, String> {
    let kept = LITS_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_lits(input, LITS_SEARCH_NODES)?,
    };
    serde_json::to_string(&rate_lits(&puzzle, out, Pass::First)).map_err(|e| e.to_string())
}

pub(super) fn is_lits(query: &str) -> bool {
    query.starts_with("lits/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const EASY: &str = "lits/5/5/5mhga6hu";
    const HARD: &str = "lits/5/5/3qjoak9a";

    #[test]
    fn lits_two_stages_and_steps() {
        for input in [EASY, HARD] {
            let first: Value =
                serde_json::from_str(&crate::solve_url_first(input).unwrap()).unwrap();
            assert_eq!(first["solutions"], "1");
            assert_eq!(first["rating_pending"], true);
            assert!(first["steps"].is_null());
            let rated: Value =
                serde_json::from_str(&crate::solve_url_rating(input).unwrap()).unwrap();
            assert_eq!(rated["unsolved"], 0);
            assert_eq!(rated["difficulty_version"], 1);
            let answer: Vec<usize> = serde_json::from_value(first["black"].clone()).unwrap();
            let puzzle = kit::puzzlink::parse(input).unwrap();
            assert!(kit::check_solution(
                &puzzle,
                &(0..puzzle.len())
                    .map(|i| answer.contains(&i))
                    .collect::<Vec<_>>()
            )
            .is_ok());
            let mut black = Vec::new();
            let steps = rated["steps"].as_array().unwrap();
            for step in steps {
                black.extend(serde_json::from_value::<Vec<usize>>(step["black"].clone()).unwrap());
                let white: Vec<usize> = serde_json::from_value(step["white"].clone()).unwrap();
                assert!(white.iter().all(|i| !answer.contains(i)));
            }
            black.sort_unstable();
            assert_eq!(black, answer);
            if input == HARD {
                assert!(steps
                    .iter()
                    .any(|s| !s["assumed"].as_array().unwrap().is_empty()));
            }
            assert_eq!(
                rated,
                serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap()
            );
        }
    }

    #[test]
    fn lits_nonunique() {
        for (url, solutions) in [("lits/3/2/00", "2+"), ("lits/1/1/", "0")] {
            let result: Value = serde_json::from_str(&crate::solve_url(url).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["black"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        assert!(solve_lits("lits/broken").is_err());
    }

    #[test]
    fn lits_search_limit() {
        let (puzzle, out) = count_lits(HARD, 1).unwrap();
        assert_eq!(out.solutions, "?");
        assert!(out.rating_pending);
        assert!(out.black.is_empty());
        let rated = rate_lits(&puzzle, out, Pass::Both);
        assert!(!rated.rating_pending);
        assert!(rated.rating_hundredths.is_some());
        // The finished board settles the count that the search left open.
        let (_, counted) = count_lits(HARD, LITS_SEARCH_NODES).unwrap();
        assert_eq!(rated.solutions, "1");
        assert_eq!(rated.status, "COMPLETED");
        assert_eq!(rated.unknown, 0);
        assert_eq!(rated.black, counted.black);
        assert!(rated.steps.is_some());
    }

    #[test]
    fn lits_search_limit_stays_open() {
        // Several answers: the hand solver stops, so the count stays open for cspuz.
        let (puzzle, out) = count_lits("lits/3/2/00", 1).unwrap();
        assert_eq!(out.solutions, "?");
        let rated = rate_lits(&puzzle, out, Pass::Both);
        assert_eq!(rated.solutions, "?");
        assert_eq!(rated.status, "STOPPED");
        assert_eq!(rated.unknown, 1);
        assert!(rated.black.is_empty());
        assert!(rated.steps.is_none());
    }

    #[test]
    fn lits_passes() {
        // The default pass reports a board it leaves open; the pass without limits takes it from there.
        let (puzzle, out) = count_lits("lits/3/2/00", 1).unwrap();
        let first = rate_lits(&puzzle, out, Pass::First);
        assert!(first.more_pending);
        assert_eq!(first.solutions, "?");
        let (puzzle, out) = count_lits("lits/3/2/00", 1).unwrap();
        let more = rate_lits(&puzzle, out, Pass::More);
        assert!(!more.more_pending);
        assert_eq!(more.solutions, "?");
        assert!(more.steps.is_none());
        let (puzzle, out) = count_lits("lits/3/2/00", 1).unwrap();
        assert!(!rate_lits(&puzzle, out, Pass::Both).more_pending);
        // A board the default pass finishes asks for nothing more, and gets the same answer either way.
        for input in [EASY, HARD] {
            let first: Value =
                serde_json::from_str(&crate::solve_url_first(input).unwrap()).unwrap();
            assert_eq!(first["more_pending"], false);
            let rated: Value =
                serde_json::from_str(&crate::solve_url_rating(input).unwrap()).unwrap();
            assert_eq!(rated["more_pending"], false);
            let more: Value = serde_json::from_str(&crate::solve_url_more(input).unwrap()).unwrap();
            assert_eq!(more["more_pending"], false);
            assert_eq!(more["solutions"], "1");
            assert_eq!(more["black"], rated["black"]);
            assert!(more["steps"].is_array());
        }
    }

    #[test]
    fn lits_two_columns_stay_open() {
        // Two columns, 25 pairs of rooms that can each be filled two ways (one of them with an S piece
        // that runs over a row end). The count stops at its limit and no pass may finish the board.
        let input = "lits/2/150/mb5ipcmb5ipcmb5ipcmb5ipcmb5ipc1hoce33gos671hoce33gos671hoce33gos671hoce33gos671hoce33gos64";
        let puzzle = kit::puzzlink::parse(input).unwrap();
        assert_eq!(kit::count_solutions(&puzzle, 2, 100_000).solutions, 2);
        let json = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let first = json(crate::solve_url_first(input).unwrap());
        assert_eq!(first["solutions"], "?");
        let rated = json(crate::solve_url_rating(input).unwrap());
        assert_eq!(rated["more_pending"], true);
        for result in [
            rated,
            json(crate::solve_url_more(input).unwrap()),
            json(crate::solve_url(input).unwrap()),
        ] {
            assert_eq!(result["solutions"], "?");
            assert_eq!(result["status"], "STOPPED");
            assert_eq!(result["black"], serde_json::json!([]));
            assert!(result["steps"].is_null());
        }
    }
}
