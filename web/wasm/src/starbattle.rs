use serde::Serialize;
use starbattle_kit::{self as kit, Puzzle, State, Technique};

const STARBATTLE_TRIAL_WORK: u64 = 5_000;
const STARBATTLE_TRIAL_COST: u64 = 16_000_000;
const STARBATTLE_SEARCH_NODES: u64 = 5_000_000;
const STARBATTLE_RATING_MAX_CELLS: usize = 900;

#[derive(Serialize)]
struct StarbattleTechnique {
    id: Technique,
    rank: usize,
}

#[derive(Serialize)]
struct StarbattleAssumption {
    cell: usize,
    star: bool,
}

#[derive(Serialize)]
struct StarbattleStep {
    technique: Technique,
    rank: usize,
    basic: bool,
    stars: Vec<usize>,
    crosses: Vec<usize>,
    focus: Vec<usize>,
    assumed: Option<StarbattleAssumption>,
}

#[derive(Serialize)]
struct StarbattleResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    star_count: usize,
    rooms: Vec<usize>,
    stars: Vec<usize>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    top_technique: Option<StarbattleTechnique>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    steps: Option<Vec<StarbattleStep>>,
}

thread_local! {
    static STARBATTLE_COUNTED: std::cell::RefCell<Option<(String, Puzzle, StarbattleResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_starbattle(input: &str) -> Result<(Puzzle, StarbattleResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let found = kit::count_solutions(&puzzle, 2, STARBATTLE_SEARCH_NODES);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let out = StarbattleResult {
        kind: "star_battle",
        cols: puzzle.w(),
        rows: puzzle.h(),
        star_count: puzzle.k(),
        rooms: puzzle.rooms(),
        stars: if solutions == "1" {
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
        rating_pending: solutions == "1",
        top_technique: None,
        step_count: None,
        unsolved: None,
        difficulty_version: kit::DIFFICULTY_VERSION,
        steps: None,
    };
    Ok((puzzle, out))
}

fn starbattle_step(record: &kit::StepRecord) -> StarbattleStep {
    let hint = &record.hint;
    let (rank, technique) = kit::techniques()
        .enumerate()
        .find(|(_, id)| serde_json::to_value(id).unwrap() == hint["technique"])
        .expect("known Star Battle technique");
    let cells: Vec<usize> = serde_json::from_value(hint["cells"].clone()).unwrap();
    let (stars, crosses) = cells
        .into_iter()
        .partition(|cell| hint["values"][cell.to_string()].as_i64() == Some(i64::from(kit::STAR)));
    let focus: Vec<usize> = serde_json::from_value(hint["focus"].clone()).unwrap();
    let assumed = hint["assumed"].as_i64().map(|value| StarbattleAssumption {
        cell: focus[0],
        star: value == i64::from(kit::STAR),
    });
    StarbattleStep {
        technique,
        rank,
        basic: rank <= 2,
        stars,
        crosses,
        focus,
        assumed,
    }
}

fn rate_starbattle(puzzle: &Puzzle, mut out: StarbattleResult) -> StarbattleResult {
    out.rating_pending = false;
    let cells = out.rooms.len();
    if out.solutions != "1" || cells > STARBATTLE_RATING_MAX_CELLS {
        return out;
    }
    let solved = kit::solve_within(
        puzzle,
        STARBATTLE_TRIAL_WORK,
        STARBATTLE_TRIAL_COST / cells as u64,
    );
    if solved.state == State::Stuck {
        out.unsolved = Some(solved.open);
        return out;
    }
    if solved.stars != out.stars {
        return out;
    }
    let summary = kit::summary(&solved);
    out.rating_hundredths = Some((kit::puzsq_rating(&summary) * 100.0).round() as i32 - 50);
    out.top_technique = summary.top.and_then(|id| {
        kit::techniques()
            .position(|t| t == id)
            .map(|rank| StarbattleTechnique { id, rank })
    });
    out.step_count = Some(summary.steps);
    out.unsolved = Some(0);
    out.steps = Some(solved.steps.iter().map(starbattle_step).collect());
    out
}

pub(super) fn solve_starbattle(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_starbattle(input)?;
    serde_json::to_string(&rate_starbattle(&puzzle, out)).map_err(|e| e.to_string())
}

pub(super) fn solve_starbattle_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_starbattle(input)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    STARBATTLE_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_starbattle_rating(input: &str) -> Result<String, String> {
    let kept = STARBATTLE_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_starbattle(input)?,
    };
    serde_json::to_string(&rate_starbattle(&puzzle, out)).map_err(|e| e.to_string())
}

pub(super) fn is_starbattle(query: &str) -> bool {
    query.starts_with("starbattle/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn starbattle_two_stages_and_steps() {
        for input in [
            "starbattle/7/7/1/0qo9h64ggcj2eehq38",
            "starbattle/9/9/2/1188rllq4964iggp0jp59k8g4o0ovg",
        ] {
            let first: Value =
                serde_json::from_str(&crate::solve_url_first(input).unwrap()).unwrap();
            assert_eq!(first["solutions"], "1");
            assert_eq!(first["rating_pending"], true);
            assert!(first["steps"].is_null());
            let answer: Vec<usize> = serde_json::from_value(first["stars"].clone()).unwrap();
            let puzzle = kit::puzzlink::parse(input).unwrap();
            assert_eq!(answer.len(), puzzle.k() * puzzle.h());
            let rated: Value =
                serde_json::from_str(&crate::solve_url_rating(input).unwrap()).unwrap();
            assert_eq!(rated["rating_pending"], false);
            assert_eq!(rated["unsolved"], 0);
            assert_eq!(rated["difficulty_version"], 1);
            assert!((50..=549).contains(&rated["rating_hundredths"].as_i64().unwrap()));
            let steps = rated["steps"].as_array().unwrap();
            assert_eq!(steps.len() as u64, rated["step_count"].as_u64().unwrap());
            assert_eq!(
                steps
                    .iter()
                    .map(|s| s["rank"].as_u64().unwrap())
                    .max()
                    .unwrap(),
                rated["top_technique"]["rank"].as_u64().unwrap()
            );
            let mut stars = Vec::new();
            for step in steps {
                stars.extend(serde_json::from_value::<Vec<usize>>(step["stars"].clone()).unwrap());
                let crosses: Vec<usize> = serde_json::from_value(step["crosses"].clone()).unwrap();
                assert!(crosses.iter().all(|cell| !answer.contains(cell)));
            }
            stars.sort_unstable();
            assert_eq!(stars, answer);
            assert_eq!(
                rated,
                serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap()
            );
        }
    }

    #[test]
    fn starbattle_nonunique() {
        // Four row-shaped rooms, and a 2x2 board without enough space for two stars.
        for (input, solutions) in [
            ("starbattle/4/4/1/000vvo", "2+"),
            ("starbattle/2/2/1/0o", "0"),
        ] {
            let result: Value = serde_json::from_str(&crate::solve_url(input).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["stars"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        assert!(solve_starbattle("starbattle/broken").is_err());
    }
}
