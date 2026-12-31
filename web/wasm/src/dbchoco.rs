use super::Pass;
use dbchoco_kit::{self as kit, Clue, Puzzle, State};
use serde::Serialize;

// Keep the uniqueness pass short. If it stops, a board the hand solver finishes still has one answer;
// the SDK asks cspuz only when that also stops.
const DBCHOCO_SEARCH_NODES: u64 = 60_000;
const DBCHOCO_RATING_MAX_CELLS: usize = 2500;

#[derive(Serialize)]
struct DbchocoTechnique {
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
struct DbchocoTechniqueInfo {
    #[serde(flatten)]
    technique: DbchocoTechnique,
    text_ja: &'static str,
    text_en: &'static str,
}

fn technique_at(rank: usize, include_names: bool) -> DbchocoTechnique {
    let info = &kit::techniques()[rank];
    DbchocoTechnique {
        id: info.id,
        tier: info.tier,
        rank,
        name_ja: include_names.then_some(info.name_ja),
        name_en: include_names.then_some(info.name_en),
    }
}

#[derive(Serialize)]
struct DbchocoAssumption {
    edge: usize,
    wall: bool,
}

#[derive(Serialize)]
struct DbchocoStep {
    technique: &'static str,
    tier: u8,
    rank: usize,
    basic: bool,
    wall: Vec<usize>,
    open: Vec<usize>,
    focus: Vec<usize>,
    /// Edges tried as wall or open for a trial or a read.
    assumed: Vec<DbchocoAssumption>,
    /// Rounds of basic moves a read needs (1 to 3).
    rounds: Option<u8>,
    /// Marks the assumption forces on the way to the contradiction.
    chain: Vec<(usize, u8)>,
    candidates: Option<u32>,
    shape_count: Option<usize>,
    shapes: Vec<DbchocoShape>,
    partial: bool,
    depth: Option<u32>,
    /// Cases a long read examined for this step; null when it examined none.
    search_nodes: Option<u64>,
    /// The step fixes the whole outline of one block found by a long read.
    proof_block: bool,
    /// The step reuses the result of an earlier long read.
    proof_reused: bool,
}

#[derive(Serialize)]
struct DbchocoShape {
    size: usize,
    name_ja: String,
    name_en: String,
    cells: kit::polyomino::ShapeKey,
}

#[derive(Serialize)]
struct DbchocoResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    gray: Vec<u8>,
    clues: Vec<i64>,
    walls: Vec<usize>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    /// The default allowance left the board open; `solve_url_more` goes on without limits.
    more_pending: bool,
    top_technique: Option<DbchocoTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    techniques: Option<Vec<DbchocoTechniqueInfo>>,
    steps: Option<Vec<DbchocoStep>>,
}

thread_local! {
    static DBCHOCO_COUNTED: std::cell::RefCell<Option<(String, Puzzle, DbchocoResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_dbchoco(input: &str, node_limit: u64) -> Result<(Puzzle, DbchocoResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let found = kit::count_solutions(&puzzle, 2, node_limit);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let out = DbchocoResult {
        kind: "dbchoco",
        cols: puzzle.w(),
        rows: puzzle.h(),
        gray: puzzle.gray().iter().map(|&gray| u8::from(gray)).collect(),
        clues: puzzle
            .clues()
            .iter()
            .map(|clue| match clue {
                Clue::None => -1,
                Clue::Unknown => -2,
                Clue::Number(n) => i64::from(*n),
            })
            .collect(),
        walls: if solutions == "1" {
            found
                .first
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(i, wall)| wall.then_some(i))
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
        rating_pending: matches!(solutions, "1" | "?") && puzzle.len() <= DBCHOCO_RATING_MAX_CELLS,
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

fn marks(edges: Vec<(usize, bool)>) -> Vec<DbchocoAssumption> {
    edges
        .into_iter()
        .map(|(edge, wall)| DbchocoAssumption { edge, wall })
        .collect()
}

fn dbchoco_step(step: kit::Step) -> DbchocoStep {
    let rank = kit::techniques()
        .iter()
        .position(|info| info.id == step.technique)
        .expect("known Dbchoco technique");
    DbchocoStep {
        technique: step.technique,
        rank,
        tier: step.tier,
        basic: step.tier == 1,
        wall: step.wall,
        open: step.open,
        focus: step.focus,
        assumed: marks(step.assumed),
        rounds: step.rounds,
        chain: step
            .chain
            .into_iter()
            .map(|(edge, wall)| (edge, u8::from(wall)))
            .collect(),
        candidates: step.candidates,
        shape_count: (step.shape_count > 0).then_some(step.shape_count),
        shapes: if step.shape_count <= 4 {
            step.shapes
                .into_iter()
                .map(|shape| {
                    let (name_ja, name_en) = shape.labels();
                    DbchocoShape {
                        size: shape.size,
                        name_ja,
                        name_en,
                        cells: shape.cells,
                    }
                })
                .collect()
        } else {
            Vec::new()
        },
        partial: step.partial,
        depth: step.depth,
        search_nodes: (step.search_nodes > 0).then_some(step.search_nodes),
        proof_block: step.proof_block,
        proof_reused: step.proof_reused,
    }
}

fn technique_infos() -> Vec<DbchocoTechniqueInfo> {
    kit::techniques()
        .iter()
        .enumerate()
        .map(|(rank, info)| DbchocoTechniqueInfo {
            technique: technique_at(rank, true),
            text_ja: info.text_ja,
            text_en: info.text_en,
        })
        .collect()
}

fn wall_edges(solved: &kit::Solved) -> Vec<usize> {
    solved
        .walls
        .iter()
        .enumerate()
        .filter_map(|(i, wall)| (*wall == Some(true)).then_some(i))
        .collect()
}

fn rate_dbchoco(puzzle: &Puzzle, mut out: DbchocoResult, pass: Pass) -> DbchocoResult {
    out.rating_pending = false;
    if !matches!(out.solutions, "1" | "?") || puzzle.len() > DBCHOCO_RATING_MAX_CELLS {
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
        let walls = wall_edges(&solved);
        if out.solutions == "1" && walls != out.walls {
            return out;
        }
        if out.solutions == "?" {
            // Every step holds in every answer, so a finished board that obeys the rules is the only one.
            let full: Vec<bool> = solved
                .walls
                .iter()
                .map(|wall| *wall == Some(true))
                .collect();
            if kit::check_solution(puzzle, &full).is_err() {
                return out;
            }
            out.solutions = "1";
            out.status = "COMPLETED";
        }
        out.walls = walls;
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
    out.unsolved = Some(solved.walls.iter().filter(|wall| wall.is_none()).count());
    if solved.state == State::Solved {
        out.techniques = Some(technique_infos());
        out.steps = Some(solved.steps.into_iter().map(dbchoco_step).collect());
    }
    out
}

pub(super) fn solve_dbchoco(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_dbchoco(input, DBCHOCO_SEARCH_NODES)?;
    serde_json::to_string(&rate_dbchoco(&puzzle, out, Pass::Both)).map_err(|e| e.to_string())
}

/// The board again without limits, for a result that came back with `more_pending`.
pub(super) fn solve_dbchoco_more(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_dbchoco(input, DBCHOCO_SEARCH_NODES)?;
    serde_json::to_string(&rate_dbchoco(&puzzle, out, Pass::More)).map_err(|e| e.to_string())
}

pub(super) fn solve_dbchoco_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_dbchoco(input, DBCHOCO_SEARCH_NODES)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    DBCHOCO_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_dbchoco_rating(input: &str) -> Result<String, String> {
    let kept = DBCHOCO_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_dbchoco(input, DBCHOCO_SEARCH_NODES)?,
    };
    serde_json::to_string(&rate_dbchoco(&puzzle, out, Pass::First)).map_err(|e| e.to_string())
}

pub(super) fn is_dbchoco(query: &str) -> bool {
    query.starts_with("dbchoco/")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const EASY: &str = "dbchoco/4/2/io1221g221";
    const HARD: &str = "dbchoco/8/8/fk2krse1j40ful6g6n1zk1i68t8";

    #[test]
    fn dbchoco_two_stages_and_steps() {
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
            let answer: Vec<usize> = serde_json::from_value(first["walls"].clone()).unwrap();
            let puzzle = kit::puzzlink::parse(input).unwrap();
            assert!(kit::check_solution(
                &puzzle,
                &(0..puzzle.edge_count())
                    .map(|i| answer.contains(&i))
                    .collect::<Vec<_>>()
            )
            .is_ok());
            let mut walls = Vec::new();
            let steps = rated["steps"].as_array().unwrap();
            for step in steps {
                walls.extend(serde_json::from_value::<Vec<usize>>(step["wall"].clone()).unwrap());
                let open: Vec<usize> = serde_json::from_value(step["open"].clone()).unwrap();
                assert!(open.iter().all(|i| !answer.contains(i)));
            }
            walls.sort_unstable();
            assert_eq!(walls, answer);
            if input == HARD {
                assert!(steps
                    .iter()
                    .any(|s| !s["assumed"].as_array().unwrap().is_empty()));
                assert!(steps
                    .iter()
                    .any(|s| !s["shapes"].as_array().unwrap().is_empty()));
            }
            assert_eq!(
                rated,
                serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap()
            );
        }
    }

    #[test]
    fn dbchoco_long_read_step_fields() {
        let step = kit::Step {
            technique: "long_read",
            tier: 7,
            wall: vec![3],
            open: vec![4],
            focus: vec![0, 1],
            assumed: vec![(3, false)],
            rounds: None,
            chain: Vec::new(),
            work: 10,
            candidates: None,
            partial: true,
            depth: Some(2),
            search_nodes: 120,
            search_work: 4000,
            proof_reused: false,
            proof_block: true,
            shapes: Vec::new(),
            shape_count: 0,
            shape_size: None,
            shape_numbered: None,
            shape_copied: None,
        };
        let proved = serde_json::to_value(super::dbchoco_step(step.clone())).unwrap();
        assert_eq!(proved["technique"], "long_read");
        assert_eq!(proved["tier"], 7);
        assert_eq!(proved["search_nodes"], 120);
        assert_eq!(proved["proof_block"], true);
        assert_eq!(proved["proof_reused"], false);
        assert_eq!(proved["assumed"][0]["edge"], 3);
        let reused = serde_json::to_value(super::dbchoco_step(kit::Step {
            assumed: Vec::new(),
            search_nodes: 0,
            search_work: 0,
            proof_reused: true,
            ..step
        }))
        .unwrap();
        assert!(reused["search_nodes"].is_null());
        assert_eq!(reused["proof_reused"], true);
        assert!(kit::techniques()
            .iter()
            .any(|info| info.id == "long_read" && info.tier == 7));
        assert!(kit::techniques()
            .iter()
            .any(|info| info.id == "partner_moves"));
    }

    #[test]
    fn dbchoco_nonunique() {
        for (url, solutions) in [("dbchoco/2/2/cj", "2+"), ("dbchoco/1/1/0g", "0")] {
            let result: Value = serde_json::from_str(&crate::solve_url(url).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["walls"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        assert!(solve_dbchoco("dbchoco/broken").is_err());
    }

    #[test]
    fn dbchoco_empty_wall_answer() {
        let rated: Value =
            serde_json::from_str(&crate::solve_url("dbchoco/2/1/8h").unwrap()).unwrap();
        assert_eq!(rated["solutions"], "1");
        assert_eq!(rated["unknown"], 0);
        assert_eq!(rated["walls"], serde_json::json!([]));
        assert_eq!(rated["unsolved"], 0);
    }

    #[test]
    fn dbchoco_search_limit() {
        let (puzzle, out) = count_dbchoco(HARD, 1).unwrap();
        assert_eq!(out.solutions, "?");
        assert!(out.rating_pending);
        assert!(out.walls.is_empty());
        let rated = rate_dbchoco(&puzzle, out, Pass::Both);
        assert!(!rated.rating_pending);
        assert!(rated.rating_hundredths.is_some());
        // The finished board settles the count that the search left open.
        let (_, counted) = count_dbchoco(HARD, DBCHOCO_SEARCH_NODES).unwrap();
        assert_eq!(rated.solutions, "1");
        assert_eq!(rated.status, "COMPLETED");
        assert_eq!(rated.unknown, 0);
        assert_eq!(rated.walls, counted.walls);
        assert!(rated.steps.is_some());
    }

    #[test]
    fn dbchoco_search_limit_stays_open() {
        // Several answers: the hand solver stops, so the count stays open for cspuz.
        let (puzzle, out) = count_dbchoco("dbchoco/2/2/cj", 1).unwrap();
        assert_eq!(out.solutions, "?");
        let rated = rate_dbchoco(&puzzle, out, Pass::Both);
        assert_eq!(rated.solutions, "?");
        assert_eq!(rated.status, "STOPPED");
        assert_eq!(rated.unknown, 1);
        assert!(rated.walls.is_empty());
        assert!(rated.steps.is_none());
    }

    #[test]
    fn dbchoco_passes() {
        // The default pass reports a board it leaves open; the pass without limits takes it from there.
        let (puzzle, out) = count_dbchoco("dbchoco/2/2/cj", 1).unwrap();
        let first = rate_dbchoco(&puzzle, out, Pass::First);
        assert!(first.more_pending);
        assert_eq!(first.solutions, "?");
        let (puzzle, out) = count_dbchoco("dbchoco/2/2/cj", 1).unwrap();
        let more = rate_dbchoco(&puzzle, out, Pass::More);
        assert!(!more.more_pending);
        assert_eq!(more.solutions, "?");
        assert!(more.steps.is_none());
        let (puzzle, out) = count_dbchoco("dbchoco/2/2/cj", 1).unwrap();
        assert!(!rate_dbchoco(&puzzle, out, Pass::Both).more_pending);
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
            assert_eq!(more["walls"], rated["walls"]);
            assert!(more["steps"].is_array());
        }
    }
}
