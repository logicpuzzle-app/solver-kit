use nurimisaki_kit::{self as kit, Clue, Puzzle, State};
use serde::Serialize;

const NURIMISAKI_SEARCH_NODES: u64 = 20_000;
const NURIMISAKI_RATING_MAX_CELLS: usize = 2500;

#[derive(Serialize)]
struct NurimisakiTechnique {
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
struct NurimisakiTechniqueInfo {
    #[serde(flatten)]
    technique: NurimisakiTechnique,
    text_ja: &'static str,
    text_en: &'static str,
}

/// The techniques in display order, each with its place in the kit's list: by tier, then in
/// the kit's order. The page takes the hardest technique of a result to be the one with the
/// highest rank, and the kit lists the local deductions last although they sit in tiers 1 and 2.
fn ranked() -> &'static [(usize, &'static kit::TechniqueInfo)] {
    static RANKED: std::sync::OnceLock<Vec<(usize, &'static kit::TechniqueInfo)>> =
        std::sync::OnceLock::new();
    RANKED.get_or_init(|| {
        let mut all: Vec<_> = kit::patterns::techniques().iter().enumerate().collect();
        all.sort_by_key(|(index, info)| (info.tier, *index));
        all
    })
}

fn rank_of(id: &str) -> usize {
    ranked()
        .iter()
        .position(|(_, info)| info.id == id)
        .expect("known Nurimisaki technique")
}

/// The hardest technique a trace used, as a rank.
fn top_rank(summary: &kit::Summary) -> Option<usize> {
    ranked()
        .iter()
        .rposition(|(index, _)| summary.technique_counts[*index] > 0)
}

fn technique_at(rank: usize, include_names: bool) -> NurimisakiTechnique {
    let info = ranked()[rank].1;
    NurimisakiTechnique {
        id: info.id,
        tier: info.tier,
        rank,
        name_ja: include_names.then_some(info.name_ja),
        name_en: include_names.then_some(info.name_en),
    }
}

#[derive(Serialize)]
struct NurimisakiAssumption {
    cell: usize,
    black: bool,
}

#[derive(Serialize)]
struct NurimisakiStep {
    technique: &'static str,
    tier: u8,
    rank: usize,
    basic: bool,
    black: Vec<usize>,
    white: Vec<usize>,
    focus: Vec<usize>,
    /// Cells tried in a colour: one for a trial or a single-cell read, two for a cape pair.
    assumed: Vec<NurimisakiAssumption>,
    /// What a read or a refuted trial runs into: black_square, white_square, dead_end, cape,
    /// split (white cells cut apart) or no_black.
    end: Option<kit::End>,
    /// The circle whose neighbours form the assumed cape pair.
    pivot: Option<usize>,
    /// Rounds of simple moves a read needs (1 to 3): the basic moves and the tier-1 local deductions.
    rounds: Option<u8>,
    /// Marks the assumption forces on the way to the contradiction.
    chain: Vec<NurimisakiAssumption>,
    /// Nested assumptions of a trial (1), a nested trial (2 or 3) or a case analysis (tree depth).
    depth: Option<u32>,
    /// Leaves of a case analysis, all of them contradictions.
    cases: Option<u32>,
}

#[derive(Serialize)]
struct NurimisakiResult {
    kind: &'static str,
    cols: usize,
    rows: usize,
    clues: Vec<i32>,
    black: Vec<usize>,
    status: &'static str,
    solutions: &'static str,
    unknown: usize,
    rating_hundredths: Option<i32>,
    rating_pending: bool,
    top_technique: Option<NurimisakiTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    unsolved: Option<usize>,
    difficulty_version: u32,
    techniques: Option<Vec<NurimisakiTechniqueInfo>>,
    steps: Option<Vec<NurimisakiStep>>,
    /// The default limits left cells open; `solve_url_steps` may still find the steps.
    steps_pending: bool,
}

/// What the longer run adds to a rated result. The rating itself stays as first measured.
#[derive(Serialize)]
struct NurimisakiStepsResult {
    kind: &'static str,
    solved: bool,
    black: Vec<usize>,
    top_technique: Option<NurimisakiTechnique>,
    tier: Option<u8>,
    step_count: Option<usize>,
    techniques: Option<Vec<NurimisakiTechniqueInfo>>,
    steps: Option<Vec<NurimisakiStep>>,
}

thread_local! {
    static NURIMISAKI_COUNTED: std::cell::RefCell<Option<(String, Puzzle, NurimisakiResult)>> =
        const { std::cell::RefCell::new(None) };
}

fn count_nurimisaki(input: &str, node_limit: u64) -> Result<(Puzzle, NurimisakiResult), String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let found = kit::count_solutions(&puzzle, 2, node_limit);
    let solutions = match found.solutions {
        0 | 1 if found.exhausted => "?",
        0 => "0",
        1 => "1",
        _ => "2+",
    };
    let out = NurimisakiResult {
        kind: "nurimisaki",
        cols: puzzle.w(),
        rows: puzzle.h(),
        clues: puzzle
            .clues()
            .iter()
            .map(|clue| match clue {
                Clue::None => -1,
                Clue::Unknown => 0,
                Clue::Number(n) => i32::from(*n),
            })
            .collect(),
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
        rating_pending: matches!(solutions, "1" | "?")
            && puzzle.len() <= NURIMISAKI_RATING_MAX_CELLS,
        top_technique: None,
        tier: None,
        step_count: None,
        unsolved: None,
        difficulty_version: kit::patterns::DIFFICULTY_VERSION,
        techniques: None,
        steps: None,
        steps_pending: false,
    };
    Ok((puzzle, out))
}

fn marks(cells: Vec<(usize, bool)>) -> Vec<NurimisakiAssumption> {
    cells
        .into_iter()
        .map(|(cell, black)| NurimisakiAssumption { cell, black })
        .collect()
}

fn nurimisaki_step(step: kit::Step) -> NurimisakiStep {
    NurimisakiStep {
        technique: step.technique,
        rank: rank_of(step.technique),
        tier: step.tier,
        // The local deductions of tier 1 are named moves, not the basic rules the page folds together.
        basic: step.tier == 1 && kit::technique_stars(step.technique).is_none(),
        black: step.black,
        white: step.white,
        focus: step.focus,
        assumed: marks(step.assumed),
        end: step.end,
        pivot: step.pivot,
        rounds: step.rounds,
        chain: marks(step.chain),
        depth: step.depth,
        cases: step.cases,
    }
}

fn technique_infos() -> Vec<NurimisakiTechniqueInfo> {
    ranked()
        .iter()
        .enumerate()
        .map(|(rank, (_, info))| NurimisakiTechniqueInfo {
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

fn rate_nurimisaki(puzzle: &Puzzle, mut out: NurimisakiResult) -> NurimisakiResult {
    out.rating_pending = false;
    if !matches!(out.solutions, "1" | "?") || puzzle.len() > NURIMISAKI_RATING_MAX_CELLS {
        return out;
    }
    // The local deductions are on; the rating is the model fitted with them.
    let solved = kit::patterns::solve(puzzle, &kit::Limits::default());
    if solved.state == State::Broken {
        return out;
    }
    if solved.state == State::Solved {
        let black = black_cells(&solved);
        if out.solutions == "1" && black != out.black {
            return out;
        }
        out.black = black;
        out.unknown = 0;
    }
    let summary = kit::patterns::summary(puzzle, &solved);
    out.rating_hundredths =
        kit::patterns::puzsq_rating(&summary).map(|rating| (rating * 100.0).round() as i32 - 50);
    out.top_technique =
        top_rank(&summary).map(|rank| technique_at(rank, solved.state == State::Stuck));
    out.tier = (summary.tier > 0).then_some(summary.tier);
    out.step_count = Some(summary.steps);
    out.unsolved = Some(solved.black.iter().filter(|color| color.is_none()).count());
    out.steps_pending = solved.state == State::Stuck;
    if solved.state == State::Solved {
        out.techniques = Some(technique_infos());
        out.steps = Some(solved.steps.into_iter().map(nurimisaki_step).collect());
    }
    out
}

pub(super) fn solve_nurimisaki(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_nurimisaki(input, NURIMISAKI_SEARCH_NODES)?;
    serde_json::to_string(&rate_nurimisaki(&puzzle, out)).map_err(|e| e.to_string())
}

pub(super) fn solve_nurimisaki_first(input: &str) -> Result<String, String> {
    let (puzzle, out) = count_nurimisaki(input, NURIMISAKI_SEARCH_NODES)?;
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    NURIMISAKI_COUNTED.with(|slot| {
        *slot.borrow_mut() = out.rating_pending.then(|| (input.to_string(), puzzle, out));
    });
    Ok(json)
}

pub(super) fn solve_nurimisaki_rating(input: &str) -> Result<String, String> {
    let kept = NURIMISAKI_COUNTED.with(|slot| slot.borrow_mut().take());
    let (puzzle, out) = match kept {
        Some((kept_input, puzzle, out)) if kept_input == input => (puzzle, out),
        _ => count_nurimisaki(input, NURIMISAKI_SEARCH_NODES)?,
    };
    serde_json::to_string(&rate_nurimisaki(&puzzle, out)).map_err(|e| e.to_string())
}

/// The steps of a board the default limits could not finish, found with the longer limits.
pub(super) fn solve_nurimisaki_steps(input: &str) -> Result<String, String> {
    let puzzle = kit::puzzlink::parse(input).map_err(|e| e.to_string())?;
    let mut out = NurimisakiStepsResult {
        kind: "nurimisaki",
        solved: false,
        black: Vec::new(),
        top_technique: None,
        tier: None,
        step_count: None,
        techniques: None,
        steps: None,
    };
    if puzzle.len() <= NURIMISAKI_RATING_MAX_CELLS {
        let mut solved = kit::patterns::solve(&puzzle, &kit::Limits::extended());
        if solved.state != State::Solved {
            // The local deductions change the order of the search, and a board the plain
            // techniques finish can run out of work with them.
            solved = kit::solve(&puzzle, &kit::Limits::extended());
        }
        if solved.state == State::Solved {
            let summary = kit::patterns::summary(&puzzle, &solved);
            out.solved = true;
            out.black = black_cells(&solved);
            out.top_technique = top_rank(&summary).map(|rank| technique_at(rank, false));
            out.tier = (summary.tier > 0).then_some(summary.tier);
            out.step_count = Some(summary.steps);
            out.techniques = Some(technique_infos());
            out.steps = Some(solved.steps.into_iter().map(nurimisaki_step).collect());
        }
    }
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

pub(super) fn is_nurimisaki(query: &str) -> bool {
    query.starts_with("nurimisaki/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const EASY: &str = "nurimisaki/5/5/5h.k.m.g3g2g.g";
    const HARD: &str = "nurimisaki/10/10/g.g.h.h..l.i.l.l.g.i.p5g.h.m.h.q2r.g.g3g.";

    #[test]
    fn nurimisaki_two_stages_and_steps() {
        for input in [EASY, HARD] {
            let first: Value =
                serde_json::from_str(&crate::solve_url_first(input).unwrap()).unwrap();
            assert_eq!(first["solutions"], "1");
            assert_eq!(first["rating_pending"], true);
            assert!(first["steps"].is_null());
            let answer: Vec<usize> = serde_json::from_value(first["black"].clone()).unwrap();
            let puzzle = kit::puzzlink::parse(input).unwrap();
            assert!(kit::check_solution(
                &puzzle,
                &(0..puzzle.len())
                    .map(|i| answer.contains(&i))
                    .collect::<Vec<_>>()
            )
            .is_ok());
            let rated: Value =
                serde_json::from_str(&crate::solve_url_rating(input).unwrap()).unwrap();
            assert_eq!(rated["rating_pending"], false);
            assert_eq!(rated["unsolved"], 0);
            assert_eq!(rated["difficulty_version"], 3);
            assert!((50..=549).contains(&rated["rating_hundredths"].as_i64().unwrap()));
            assert_eq!(rated["techniques"].as_array().unwrap().len(), 37);
            assert_eq!(rated["steps_pending"], false);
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
            let mut black = Vec::new();
            for step in steps {
                black.extend(serde_json::from_value::<Vec<usize>>(step["black"].clone()).unwrap());
                let white: Vec<usize> = serde_json::from_value(step["white"].clone()).unwrap();
                assert!(white.iter().all(|cell| !answer.contains(cell)));
            }
            black.sort_unstable();
            assert_eq!(black, answer);
            for step in steps {
                // A read names its rounds and what it runs into; a refuted trial names only the latter.
                if !step["rounds"].is_null() {
                    assert!(!step["end"].is_null());
                }
                if !step["end"].is_null() {
                    assert!(!step["assumed"].as_array().unwrap().is_empty());
                }
                assert_eq!(step["depth"].is_null(), step["tier"].as_u64().unwrap() < 6);
                assert_eq!(step["cases"].is_null(), step["technique"] != "case_split");
            }
            if input == HARD {
                assert!(steps
                    .iter()
                    .any(|s| !s["assumed"].as_array().unwrap().is_empty()));
            }
            assert_eq!(
                rated,
                serde_json::from_str::<Value>(&crate::solve_url(input).unwrap()).unwrap()
            );
            // The longer limits solve what the default limits solve, with the same answer.
            let more: Value =
                serde_json::from_str(&crate::solve_url_steps(input).unwrap()).unwrap();
            assert_eq!(more["solved"], true);
            assert_eq!(more["black"], rated["black"]);
            assert_eq!(more["techniques"].as_array().unwrap().len(), 37);
            assert_eq!(
                more["steps"].as_array().unwrap().len() as u64,
                more["step_count"].as_u64().unwrap()
            );
        }
    }

    #[test]
    fn nurimisaki_techniques_are_ranked_by_tier() {
        let infos = technique_infos();
        assert_eq!(infos.len(), kit::patterns::techniques().len());
        for (rank, pair) in infos.windows(2).enumerate() {
            assert_eq!(pair[0].technique.rank, rank);
            assert!(pair[0].technique.tier <= pair[1].technique.tier);
        }
        // The plain techniques keep their order among themselves.
        let plain: Vec<_> = infos
            .iter()
            .map(|info| info.technique.id)
            .filter(|id| kit::technique_stars(id).is_none())
            .collect();
        let kit_order: Vec<_> = kit::techniques().iter().map(|info| info.id).collect();
        assert_eq!(plain, kit_order);
        assert_eq!(infos.last().unwrap().technique.id, "case_split");
    }

    #[test]
    fn nurimisaki_local_deductions_in_steps() {
        // A board of the kit's own test data whose steps use several local deductions.
        let input = "nurimisaki/7/7/3g4q3j.k4m2g2g.g3g6i4i";
        let rated: Value = serde_json::from_str(&crate::solve_url(input).unwrap()).unwrap();
        assert_eq!(rated["solutions"], "1");
        assert_eq!(rated["unsolved"], 0);
        let steps = rated["steps"].as_array().unwrap();
        let local: Vec<_> = steps
            .iter()
            .filter(|s| kit::technique_stars(s["technique"].as_str().unwrap()).is_some())
            .collect();
        assert!(!local.is_empty());
        for step in &local {
            assert_eq!(step["basic"], false);
            assert!(step["tier"].as_u64().unwrap() <= 2);
            let id = step["technique"].as_str().unwrap();
            let info = rated["techniques"]
                .as_array()
                .unwrap()
                .iter()
                .find(|info| info["id"] == id)
                .unwrap();
            assert_eq!(info["rank"], step["rank"]);
            assert!(!info["name_ja"].as_str().unwrap().is_empty());
            assert!(!info["text_ja"].as_str().unwrap().is_empty());
        }
        // The hardest technique is the one with the highest rank among the steps.
        let top = steps.iter().map(|s| s["rank"].as_u64().unwrap()).max();
        assert_eq!(rated["top_technique"]["rank"].as_u64(), top);
    }

    #[test]
    fn nurimisaki_nonunique() {
        for (input, solutions) in [("nurimisaki/2/2/j", "2+"), ("nurimisaki/1/1/1", "0")] {
            let result: Value = serde_json::from_str(&crate::solve_url(input).unwrap()).unwrap();
            assert_eq!(result["solutions"], solutions);
            assert_eq!(result["black"], serde_json::json!([]));
            assert!(result["rating_hundredths"].is_null());
        }
        assert!(solve_nurimisaki("nurimisaki/broken").is_err());
    }

    #[test]
    fn nurimisaki_search_limit() {
        let (puzzle, first) = count_nurimisaki(HARD, 1).unwrap();
        assert_eq!(first.solutions, "?");
        assert_eq!(first.status, "STOPPED");
        assert!(first.rating_pending);
        assert!(first.black.is_empty());
        let rated = rate_nurimisaki(&puzzle, first);
        assert_eq!(rated.solutions, "?");
        assert!(!rated.rating_pending);
        assert!(rated.rating_hundredths.is_some());
        assert!(!rated.black.is_empty());
        assert_eq!(rated.unknown, 0);
    }
}
