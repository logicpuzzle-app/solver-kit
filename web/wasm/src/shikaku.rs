use super::Pass;
use shikaku_kit::{self as kit, Clue, Puzzle, State};
use serde::Serialize;

// Keep the uniqueness pass short. If it stops, a board the hand solver finishes still has one answer;
// the SDK asks cspuz only when that also stops.
const SHIKAKU_SEARCH_NODES: u64 = 200_000;

#[derive(Serialize)]
struct ShikakuTechnique {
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
struct ShikakuTechniqueInfo {
    #[serde(flatten)]
    technique: ShikakuTechnique,
    text_ja: &'static str,
    text_en: &'static str,
}

fn technique_at(rank: usize, include_names: bool) -> ShikakuTechnique {
    let info = &kit::techniques()[rank];
    ShikakuTechnique {
        id: info.id,
        tier: info.tier,
        rank,
        name_ja: include_names.then_some(info.name_ja),
        name_en: include_names.then_some(info.name_en),
    }
}

#[derive(Serialize)]
struct ShikakuAssumption {
    cell: usize,
    number: usize,
}

#[derive(Serialize)]
struct ShikakuStep {
    technique: &'static str,
    tier: u8,
    rank: usize,
    basic: bool,
    cells: Vec<(usize, usize)>,
    rects: Vec<usize>,
    wall: Vec<usize>,
    open: Vec<usize>,
    focus: Vec<usize>,
    assumed: Vec<ShikakuAssumption>,
    rounds: Option<u8>,
}

#[derive(Serialize)]
struct ShikakuResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    numbers: Vec<usize>,
    rects: Vec<[usize; 4]>,
    clues: Vec<i64>,
    walls: Vec<usize>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    /// The default allowance left the board open; `solve_url_more` goes on without limits.
    more_pending: bool,
    top_technique: Option<ShikakuTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    techniques: Option<Vec<ShikakuTechniqueInfo>>,
    steps: Option<Vec<ShikakuStep>>,
}

thread_local! {
    static SHIKAKU_COUNTED: std::cell::RefCell<Option<(String, Puzzle, ShikakuResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_shikaku(input: &str, node_limit: u64) -> Result<(Puzzle, ShikakuResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    if puzzle.len() > kit::MAX_CELLS {
        return Err("board too large".into());
    }
    let found = kit::count_solutions(&puzzle, 2, node_limit);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let full = if solutions == "1" { found.first.unwrap_or_default() } else { Vec::new() };
    let rects = if solutions == "1" { answer_rects(&puzzle, &full)? } else { Vec::new() };
    let out = ShikakuResult {
        kind: "shikaku",
        cols: puzzle.w(),
        rows: puzzle.h(),
        numbers: puzzle.numbers().iter().map(|&(cell, _)| cell).collect(),
        rects,
        clues: puzzle
            .clues()
            .iter()
            .map(|clue| match clue {
                None => -1,
                Some(Clue::Unknown) => -2,
                Some(Clue::Number(n)) => i64::from(*n),
            })
            .collect(),
        walls: full.into_iter().enumerate().filter_map(|(i, wall)| wall.then_some(i)).collect(),
        status: if solutions == "?" {
            "STOPPED"
        } else {
            "COMPLETED"
        },
        solutions,
        unknown: usize::from(solutions != "1"),
        rating_hundredths: None,
        more_pending: false,
        rating_pending: matches!(solutions, "1" | "?"),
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

fn answer_rects(puzzle: &Puzzle, walls: &[bool]) -> Result<Vec<[usize; 4]>, String> {
    let owners = kit::solution_owner(puzzle, walls).map_err(|e| format!("{e:?}"))?;
    let mut bounds = vec![(puzzle.w(), puzzle.h(), 0, 0); puzzle.numbers().len()];
    for (cell, id) in owners.into_iter().enumerate() {
        let (x, y) = (cell % puzzle.w(), cell / puzzle.w());
        let (l, t, r, b) = &mut bounds[id];
        *l = (*l).min(x);
        *t = (*t).min(y);
        *r = (*r).max(x + 1);
        *b = (*b).max(y + 1);
    }
    Ok(bounds.into_iter().map(|(l, t, r, b)| [l, t, r - l, b - t]).collect())
}

fn shikaku_step(step: kit::Step) -> ShikakuStep {
    let rank = kit::techniques()
        .iter()
        .position(|info| info.id == step.technique)
        .expect("known Shikaku technique");
    ShikakuStep {
        technique: step.technique,
        rank,
        tier: step.tier,
        basic: step.tier == 1,
        cells: step.cells,
        rects: step.rects,
        wall: step.wall,
        open: step.open,
        focus: step.focus,
        assumed: step.assumed.into_iter().map(|(cell, number)| ShikakuAssumption { cell, number }).collect(),
        rounds: step.rounds,
    }
}

fn technique_infos() -> Vec<ShikakuTechniqueInfo> {
    kit::techniques()
        .iter()
        .enumerate()
        .map(|(rank, info)| ShikakuTechniqueInfo {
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

fn rate_shikaku(puzzle: &Puzzle, mut out: ShikakuResult, pass: Pass) -> ShikakuResult {
    out.rating_pending = false;
    if !matches!(out.solutions, "1" | "?") {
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
        out.rects = solved.rects.iter().map(|rect| {
            let rect = rect.expect("solved rectangle");
            [rect.x, rect.y, rect.w, rect.h]
        }).collect();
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
    out.unsolved = Some(solved.owner.iter().filter(|owner| owner.is_none()).count());
    if solved.state == State::Solved {
        out.techniques = Some(technique_infos());
        out.steps = Some(solved.steps.into_iter().map(shikaku_step).collect());
    }
    out
}

pub(super) fn solve_shikaku(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_shikaku(input, SHIKAKU_SEARCH_NODES)?;
    serde_json::to_string(&rate_shikaku(&puzzle, out, Pass::Both)).map_err(|e| e.to_string())
}

/// The board again without limits, for a result that came back with `more_pending`.
pub(super) fn solve_shikaku_more(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_shikaku(input, SHIKAKU_SEARCH_NODES)?;
    serde_json::to_string(&rate_shikaku(&puzzle, out, Pass::More)).map_err(|e| e.to_string())
}

pub(super) fn solve_shikaku_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_shikaku(input, SHIKAKU_SEARCH_NODES)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    SHIKAKU_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_shikaku_rating(input: &str) -> Result<String, String> {
    let kept = SHIKAKU_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_shikaku(input, SHIKAKU_SEARCH_NODES)?,
    };
    serde_json::to_string(&rate_shikaku(&puzzle, out, Pass::First)).map_err(|e| e.to_string())
}

pub(super) fn is_shikaku(query: &str) -> bool {
    query.starts_with("shikaku/")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const EASY: &str = "shikaku/5/5/i8l4mcg1j";
    const HARD: &str = "shikaku/11/9/h.m2kcx5kfn.s...o2k2k4i613i4";
    const MULTIPLE: &str = "shikaku/2/2/2h2";

    #[test]
    fn shikaku_two_stages_and_steps() {
        for input in [EASY, HARD, "shikaku/2/1/.g", "shikaku/2/1/11"] {
            let first: Value = serde_json::from_str(&crate::solve_url_first(input).unwrap()).unwrap();
            assert_eq!(first["solutions"], "1");
            assert_eq!(first["rating_pending"], true);
            assert!(first["steps"].is_null());
            let rated: Value = serde_json::from_str(&crate::solve_url_rating(input).unwrap()).unwrap();
            assert_eq!(rated["unsolved"], 0);
            assert_eq!(rated["walls"], first["walls"]);
            assert_eq!(rated["rects"], first["rects"]);
            assert_eq!(rated["difficulty_version"], 1);
            let p = kit::puzzlink::parse(input).unwrap();
            let answer: Vec<usize> = serde_json::from_value(first["walls"].clone()).unwrap();
            let full: Vec<_> = (0..p.edge_count()).map(|i| answer.contains(&i)).collect();
            let owners = kit::solution_owner(&p, &full).unwrap();
            let mut replay = vec![None; p.len()];
            for (id, &(cell, _)) in p.numbers().iter().enumerate() {
                replay[cell] = Some(id);
            }
            let steps = rated["steps"].as_array().unwrap();
            let mut walls = Vec::new();
            for step in steps {
                let cells: Vec<(usize, usize)> = serde_json::from_value(step["cells"].clone()).unwrap();
                for (cell, id) in cells {
                    assert_eq!(replay[cell].replace(id), None);
                }
                walls.extend(serde_json::from_value::<Vec<usize>>(step["wall"].clone()).unwrap());
                let open: Vec<usize> = serde_json::from_value(step["open"].clone()).unwrap();
                assert!(open.iter().all(|i| !answer.contains(i)));
            }
            // Edges between clue cells and around initially fixed singleton rectangles
            // are already known before the first recorded move.
            for (edge, (a, b)) in p.edges().enumerate() {
                if p.clues()[a].is_some() && p.clues()[b].is_some()
                    || p.clues()[a] == Some(Clue::Number(1)) || p.clues()[b] == Some(Clue::Number(1)) {
                    if !walls.contains(&edge) { walls.push(edge); }
                }
            }
            walls.sort_unstable();
            assert_eq!(walls, answer);
            assert_eq!(replay, owners.into_iter().map(Some).collect::<Vec<_>>());
            if input == HARD {
                assert!(steps.iter().any(|s| s["tier"].as_u64().unwrap() >= 4 && !s["assumed"].as_array().unwrap().is_empty()));
            }
            assert_eq!(rated, serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap());
            let more: Value = serde_json::from_str(&crate::solve_url_more(input).unwrap()).unwrap();
            assert_eq!(more["walls"], rated["walls"]);
            assert_eq!(more["more_pending"], false);
        }
    }

    #[test]
    fn shikaku_large_board() {
        let base = kit::puzzlink::parse(EASY).unwrap();
        let width = 65;
        let clues = (0..width * width).map(|cell| {
            base.clues()[(cell / width % base.h()) * base.w() + cell % width % base.w()]
        }).collect();
        let puzzle = Puzzle::new(width, width, clues).unwrap();
        let input = kit::puzzlink::to_puzzlink(&puzzle);
        let first: Value = serde_json::from_str(&solve_shikaku_first(&input).unwrap()).unwrap();
        assert_eq!(first["solutions"], "1");
        assert_eq!(first["rating_pending"], true);
        let rated: Value = serde_json::from_str(&solve_shikaku_rating(&input).unwrap()).unwrap();
        let rated = if rated["more_pending"] == true {
            serde_json::from_str(&solve_shikaku_more(&input).unwrap()).unwrap()
        } else { rated };
        assert_eq!(rated["solutions"], "1");
        assert_eq!(rated["walls"], first["walls"]);
        assert_eq!(rated["unsolved"], 0);
        assert!(rated["rating_hundredths"].is_number());
        assert!(!rated["steps"].as_array().unwrap().is_empty());
    }

    #[test]
    fn shikaku_over_limit() {
        for solve in [solve_shikaku, solve_shikaku_first, solve_shikaku_rating, solve_shikaku_more] {
            assert_eq!(solve("shikaku/257/256/1").unwrap_err(), "board too large");
            assert_eq!(solve("shikaku/1001/1000/1").unwrap_err(), "board too large");
        }
    }

    #[test]
    fn shikaku_nonunique() {
        for (url, solutions) in [(MULTIPLE, "2+"), ("shikaku/1/1/2", "0")] {
            let result: Value = serde_json::from_str(&crate::solve_url(url).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["walls"], serde_json::json!([]));
            assert_eq!(result["rects"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        assert!(solve_shikaku("shikaku/broken").is_err());
    }

    #[test]
    fn shikaku_search_limit_and_passes() {
        let (puzzle, out) = count_shikaku(HARD, 1).unwrap();
        assert_eq!(out.solutions, "?");
        assert!(out.rating_pending);
        let rated = rate_shikaku(&puzzle, out, Pass::Both);
        assert_eq!(rated.solutions, "1");
        assert_eq!(rated.status, "COMPLETED");
        assert_eq!(rated.unknown, 0);
        assert!(rated.steps.is_some());
        for pass in [Pass::First, Pass::More, Pass::Both] {
            let (puzzle, out) = count_shikaku(MULTIPLE, 1).unwrap();
            assert_eq!(out.solutions, "?");
            let rated = rate_shikaku(&puzzle, out, pass);
            assert_eq!(rated.solutions, "?");
            assert_eq!(rated.status, "STOPPED");
            assert_eq!(rated.more_pending, pass == Pass::First);
            assert!(rated.steps.is_none());
        }
    }
}
