use serde::Serialize;
use shakashaka_kit::{self as kit, Clue, Puzzle, State};

const SHAKASHAKA_SEARCH_NODES: u64 = 2_000;
const SHAKASHAKA_RATING_MAX_CELLS: usize = 2500;

#[derive(Serialize)]
struct ShakashakaTechnique {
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
struct ShakashakaTechniqueInfo {
    #[serde(flatten)]
    technique: ShakashakaTechnique,
    text_ja: &'static str,
    text_en: &'static str,
}

fn technique_at(rank: usize, include_names: bool) -> ShakashakaTechnique {
    let info = &kit::techniques()[rank];
    ShakashakaTechnique {
        id: info.id,
        tier: info.tier,
        rank,
        name_ja: include_names.then_some(info.name_ja),
        name_en: include_names.then_some(info.name_en),
    }
}

#[derive(Serialize)]
struct ShakashakaAssumption {
    cell: usize,
    state: u8,
}

#[derive(Serialize)]
struct ShakashakaStep {
    technique: &'static str,
    tier: u8,
    rank: usize,
    basic: bool,
    white: Vec<usize>,
    triangles: Vec<(usize, u8)>,
    shaded: Vec<usize>,
    focus: Vec<usize>,
    assumed: Option<ShakashakaAssumption>,
    rounds: Option<usize>,
    chain: Vec<(usize, u8)>,
}

#[derive(Serialize)]
struct ShakashakaResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    clues: Vec<i32>,
    cells: Vec<u8>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    top_technique: Option<ShakashakaTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    techniques: Option<Vec<ShakashakaTechniqueInfo>>,
    steps: Option<Vec<ShakashakaStep>>,
}

thread_local! {
    static SHAKASHAKA_COUNTED: std::cell::RefCell<Option<(String, Puzzle, ShakashakaResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_shakashaka(input: &str, node_limit: u64) -> Result<(Puzzle, ShakashakaResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let found = kit::count_solutions(&puzzle, 2, node_limit);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let out = ShakashakaResult {
        kind: "shakashaka",
        cols: puzzle.w(),
        rows: puzzle.h(),
        clues: puzzle
            .clues()
            .iter()
            .map(|clue| match clue {
                Clue::None => -2,
                Clue::Unknown => -1,
                Clue::Number(n) => i32::from(*n),
            })
            .collect(),
        cells: if solutions == "1" {
            found.first.unwrap_or_default()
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
        rating_pending: matches!(solutions, "1" | "?")
            && puzzle.len() <= SHAKASHAKA_RATING_MAX_CELLS,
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

fn shakashaka_step(step: kit::Step) -> ShakashakaStep {
    let rank = kit::techniques()
        .iter()
        .position(|info| info.id == step.technique)
        .unwrap();
    ShakashakaStep {
        technique: step.technique,
        rank,
        tier: step.tier,
        basic: step.tier == 1,
        white: step.white,
        triangles: step.triangles,
        shaded: step.shaded,
        focus: step.focus,
        assumed: step
            .assumed
            .first()
            .map(|&(cell, state)| ShakashakaAssumption { cell, state }),
        rounds: (step.rounds > 0).then_some(step.rounds),
        chain: step
            .chain
            .into_iter()
            .filter(|&(_, state)| state <= 4)
            .collect(),
    }
}

fn technique_infos() -> Vec<ShakashakaTechniqueInfo> {
    kit::techniques()
        .iter()
        .enumerate()
        .map(|(rank, info)| ShakashakaTechniqueInfo {
            technique: technique_at(rank, true),
            text_ja: info.text_ja,
            text_en: info.text_en,
        })
        .collect()
}

fn rate_shakashaka(puzzle: &Puzzle, mut out: ShakashakaResult) -> ShakashakaResult {
    out.rating_pending = false;
    if !matches!(out.solutions, "1" | "?") || puzzle.len() > SHAKASHAKA_RATING_MAX_CELLS {
        return out;
    }
    let solved = kit::solve(puzzle, &kit::Limits::default());
    if solved.state == State::Broken {
        return out;
    }
    if solved.state == State::Solved {
        let cells: Vec<u8> = solved
            .cells
            .iter()
            .map(|mask| mask.trailing_zeros() as u8)
            .collect();
        if out.solutions == "1" && cells != out.cells {
            return out;
        }
        out.cells = cells;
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
    out.unsolved = Some(
        solved
            .cells
            .iter()
            .filter(|mask| mask.count_ones() != 1)
            .count(),
    );
    if solved.state == State::Solved {
        out.techniques = Some(technique_infos());
        out.steps = Some(solved.steps.into_iter().map(shakashaka_step).collect());
    }
    out
}

pub(super) fn solve_shakashaka(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_shakashaka(input, SHAKASHAKA_SEARCH_NODES)?;
    serde_json::to_string(&rate_shakashaka(&puzzle, out)).map_err(|e| e.to_string())
}

pub(super) fn solve_shakashaka_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_shakashaka(input, SHAKASHAKA_SEARCH_NODES)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    SHAKASHAKA_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_shakashaka_rating(input: &str) -> Result<String, String> {
    let kept = SHAKASHAKA_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_shakashaka(input, SHAKASHAKA_SEARCH_NODES)?,
    };
    serde_json::to_string(&rate_shakashaka(&puzzle, out)).map_err(|e| e.to_string())
}

pub(super) fn is_shakashaka(query: &str) -> bool {
    query.starts_with("shakashaka/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const EASY: &str = "shakashaka/5/5/jbh.12.hbhb2.";
    const HARD: &str = "shakashaka/9/7/gb.w2cccvdob";

    #[test]
    fn stages_and_steps() {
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
            assert_eq!(rated["cells"], first["cells"]);
            let cells: Vec<u8> = serde_json::from_value(rated["cells"].clone()).unwrap();
            let puzzle = kit::puzzlink::parse(input).unwrap();
            assert!(kit::check_solution(&puzzle, &cells).is_ok());
            let mut accumulated = vec![0; cells.len()];
            let steps = rated["steps"].as_array().unwrap();
            for step in steps {
                for (cell, state) in
                    serde_json::from_value::<Vec<(usize, u8)>>(step["triangles"].clone()).unwrap()
                {
                    accumulated[cell] = state;
                }
                for cell in serde_json::from_value::<Vec<usize>>(step["white"].clone()).unwrap() {
                    assert_eq!(cells[cell], 0);
                }
            }
            assert_eq!(accumulated, cells);
            if input == HARD {
                assert!(steps.iter().any(|step| !step["assumed"].is_null()));
            }
            assert_eq!(
                rated,
                serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap()
            );
        }
    }

    #[test]
    fn nonunique_and_limit() {
        for (input, solutions) in [("shakashaka/3/2/gggggg", "2+"), ("shakashaka/1/1/1", "0")] {
            let result: Value = serde_json::from_str(&crate::solve_url(input).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["cells"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        let (puzzle, first) = count_shakashaka(HARD, 1).unwrap();
        assert_eq!(first.solutions, "?");
        assert!(first.rating_pending);
        assert!(first.cells.is_empty());
        let rated = rate_shakashaka(&puzzle, first);
        assert!(!rated.rating_pending);
        assert_eq!(rated.unknown, 0);
        assert!(rated.rating_hundredths.is_some());
        assert!(solve_shakashaka("shakashaka/broken").is_err());
    }
}
