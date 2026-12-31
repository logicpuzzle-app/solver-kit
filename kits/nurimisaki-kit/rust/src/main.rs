use nurimisaki_kit::{
    check_solution, count_solutions, puzsq_rating, puzzlink, solve, summary, Clue, Count, Limits,
    Puzzle, Solved,
};
use serde_json::json;
use std::{env, fs, process, time::Instant};

const NODES: u64 = 5_000_000;
const LARGE_NODES: u64 = 100_000;

fn node_limit(p: &Puzzle, requested: Option<u64>) -> u64 {
    requested.unwrap_or(if p.len() > 900 { LARGE_NODES } else { NODES })
}
const USAGE: &str = "nurimisaki rate|count|answer|show <URL> [--patterns (show only)] [--gates [--gate-work N] (show only)] [--extended] [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--case-work N] [--nodes N]\nnurimisaki trace <TSV> [--patterns] [--gates [--gate-work N]] [--extended] [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--case-work N] [--steps] [--count] [--nodes N]";

fn label(c: &Count) -> &'static str {
    if c.solutions >= 2 {
        "2+"
    } else if c.exhausted {
        "?"
    } else if c.solutions == 1 {
        "1"
    } else {
        "0"
    }
}
fn sound(p: &Puzzle, s: &Solved, answer: &[bool]) -> bool {
    check_solution(p, answer).is_ok()
        && s.steps.iter().all(|step| {
            step.black.iter().all(|&i| answer[i]) && step.white.iter().all(|&i| !answer[i])
        })
        && s.black
            .iter()
            .zip(answer)
            .all(|(a, &b)| a.is_none_or(|a| a == b))
}
fn show(p: &Puzzle, cells: &[Option<bool>]) {
    for y in 0..p.h() {
        for x in 0..p.w() {
            let i = y * p.w() + x;
            let text = match p.clues()[i] {
                Clue::Unknown => "o".to_string(),
                Clue::Number(n) => n.to_string(),
                Clue::None => match cells[i] {
                    Some(true) => "#",
                    Some(false) => ".",
                    None => "?",
                }
                .to_string(),
            };
            print!("{text:>3}");
        }
        println!();
    }
}
fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or("missing command")?;
    if !["rate", "count", "answer", "show", "trace"].contains(&cmd.as_str()) {
        return Err("invalid command".into());
    }
    let input = args.next().ok_or("missing input")?;
    let extended = env::args().skip(3).any(|arg| arg == "--extended");
    let mut limits = if extended {
        Limits::extended()
    } else {
        Limits::default()
    };
    let mut nodes = None;
    let mut steps = false;
    let mut count = false;
    let mut no_trial = false;
    let mut patterns = false;
    let mut gates = false;
    let mut gate_work = 0u64;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--tier" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.max_tier = value()?.parse().map_err(|_| "invalid tier")?;
                if !(1..=8).contains(&limits.max_tier) {
                    return Err("invalid tier".into());
                }
            }
            "--gate-work" if ["show", "trace"].contains(&cmd.as_str()) => {
                gate_work = value()?.parse().map_err(|_| "invalid gate work")?;
            }
            "--gates" if ["show", "trace"].contains(&cmd.as_str()) => gates = true,
            "--patterns" if ["show", "trace"].contains(&cmd.as_str()) => patterns = true,
            "--extended" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {}
            "--case-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.case_work = value()?.parse().map_err(|_| "invalid case work")?;
            }
            "--no-trial" if ["rate", "show", "trace"].contains(&cmd.as_str()) => no_trial = true,
            "--trial-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.trial_work = value()?.parse().map_err(|_| "invalid trial work")?;
                limits.small_trial_work = None;
            }
            "--total-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.total_work = value()?.parse().map_err(|_| "invalid total work")?;
                limits.large_total_work = None;
            }
            "--nodes" if ["rate", "count", "answer", "trace"].contains(&cmd.as_str()) => {
                nodes = Some(value()?.parse().map_err(|_| "invalid nodes")?)
            }
            "--steps" if cmd == "trace" => steps = true,
            "--count" if cmd == "trace" => count = true,
            _ => return Err(format!("invalid argument: {flag}")),
        }
    }
    if gate_work > 0 && !gates {
        return Err("--gate-work requires --gates".into());
    }
    let solve =
        |p: &Puzzle, limits: &Limits| -> (Solved, Option<nurimisaki_kit::gates::GateReport>) {
            if gate_work > 0 {
                let (s, r) = nurimisaki_kit::gates::solve_with_work(p, limits, patterns, gate_work);
                return (s, Some(r));
            }
            let s = if gates {
                nurimisaki_kit::gates::solve(p, limits, patterns)
            } else if patterns {
                nurimisaki_kit::patterns::solve(p, limits)
            } else {
                solve(p, limits)
            };
            (s, None)
        };
    if no_trial {
        limits.trial_work = 0;
    }
    if cmd == "trace" {
        let text = fs::read_to_string(input).map_err(|e| e.to_string())?;
        for line in text.lines() {
            let id = line.split('\t').next().unwrap_or("");
            let result = line
                .rsplit_once('\t')
                .ok_or_else(|| "missing puzzle column".to_string())
                .and_then(|(_, url)| puzzlink::parse(url).map_err(|e| e.to_string()));
            let p = match result {
                Ok(p) => p,
                Err(e) => {
                    println!("{}", json!({"id":id,"error":e}));
                    continue;
                }
            };
            let c = count.then(|| count_solutions(&p, 2, node_limit(&p, nodes)));
            let start = Instant::now();
            let (s, report) = solve(&p, &limits);
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            let features = if gate_work > 0 {
                nurimisaki_kit::gates::deep_summary(&p, &s)
            } else if gates {
                nurimisaki_kit::gates::summary(&p, &s)
            } else if patterns {
                nurimisaki_kit::patterns::summary(&p, &s)
            } else {
                summary(&p, &s)
            };
            let mut row = json!({"id":id,"w":p.w(),"h":p.h(),"state":s.state,"tier":s.tier,"steps":s.steps.len(),"summary":features,"rating":puzsq_rating(&features),"ms":elapsed});
            if let Some(mut r) = report {
                if !steps {
                    r.reads.clear();
                }
                row["gate_work"] = json!(r);
            }
            if patterns || gates {
                row["experimental_rating"] = row["rating"].take();
                row["technique_difficulty"] =
                    json!(nurimisaki_kit::TechniqueDifficulty::from_trace(
                        &s,
                        nurimisaki_kit::technique_stars
                    ));
            }
            if patterns && !gates {
                // The model fitted with the local deductions; gates have no fitted model.
                row["rating"] = json!(nurimisaki_kit::patterns::puzsq_rating(&features));
                row["difficulty_version"] = json!(nurimisaki_kit::patterns::DIFFICULTY_VERSION);
            }
            if steps {
                row["step_list"] = json!(s.steps);
                row["black"] = json!(s.black);
            }
            if let Some(c) = c {
                row["solutions"] = json!(label(&c));
                if let Some(answer) = c.first.as_ref().filter(|_| c.solutions == 1) {
                    row["sound"] = json!(sound(&p, &s, answer));
                }
            }
            println!("{row}");
        }
        return Ok(());
    }
    let p = puzzlink::parse(&input).map_err(|e| e.to_string())?;
    match cmd.as_str() {
        "count" => println!("{}", label(&count_solutions(&p, 2, node_limit(&p, nodes)))),
        "answer" => {
            let c = count_solutions(&p, 1, node_limit(&p, nodes));
            if let Some(answer) = c.first {
                show(&p, &answer.into_iter().map(Some).collect::<Vec<_>>());
            } else {
                println!("{}", label(&c));
            }
        }
        "rate" => {
            let c = count_solutions(&p, 2, node_limit(&p, nodes));
            let mut row = json!({"solutions":label(&c)});
            if label(&c) == "1" {
                let (s, _) = solve(&p, &limits);
                let features = summary(&p, &s);
                row = json!({"solutions":"1","state":s.state,"tier":s.tier,"summary":features,"puzsq_rating":puzsq_rating(&features),"steps":s.steps,"black":s.black,"sound":sound(&p,&s,c.first.as_ref().unwrap())});
            }
            println!("{}", serde_json::to_string_pretty(&row).unwrap());
        }
        "show" => {
            let (s, report) = solve(&p, &limits);
            let mut cells: Vec<_> = p
                .clues()
                .iter()
                .map(|&c| (c != Clue::None).then_some(false))
                .collect();
            show(&p, &cells);
            for (index, step) in s.steps.into_iter().enumerate() {
                if let Some(read) = report
                    .as_ref()
                    .and_then(|r| r.reads.iter().find(|v| v.step == index))
                {
                    println!(
                        "room={:?} alternatives={}",
                        step.focus,
                        json!(read.alternatives)
                    );
                }
                println!(
                    "{}: black={:?} white={:?}",
                    step.technique, step.black, step.white
                );
                for i in step.black {
                    cells[i] = Some(true);
                }
                for i in step.white {
                    cells[i] = Some(false);
                }
                show(&p, &cells);
            }
            if let Some(mut r) = report {
                r.reads.clear();
                println!("gate_work={} total_work={}", json!(r), s.work);
            }
            println!("{:?} tier {}", s.state, s.tier);
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}\n{USAGE}");
        process::exit(2);
    }
}
