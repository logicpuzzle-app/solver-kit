use dbchoco_kit::{
    check_solution, count_solutions, puzsq_rating, puzzlink, solve, summary, Count, Limits, Puzzle,
    Solved,
};
use serde_json::json;
use std::{env, fs, process, time::Instant};

const NODES: u64 = 5_000_000;
const LARGE_NODES: u64 = 10_000;

fn node_limit(p: &Puzzle, requested: Option<u64>) -> u64 {
    requested.unwrap_or(if p.len() > 400 { LARGE_NODES } else { NODES })
}
const USAGE: &str = "dbchoco rate|count|answer|show <URL> [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--nodes N] [--interactive] [--long-read-nodes N] [--long-read-work N]\ndbchoco trace <TSV> [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--steps] [--count] [--nodes N] [--interactive] [--long-read-nodes N] [--long-read-work N]";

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
            step.wall.iter().all(|&i| answer[i]) && step.open.iter().all(|&i| !answer[i])
        })
        && s.walls
            .iter()
            .zip(answer)
            .all(|(a, &b)| a.is_none_or(|a| a == b))
}
fn show_rooms(p: &Puzzle, cells: &[Option<bool>]) {
    use dbchoco_kit::Clue;
    let edge = |e: usize| match cells[e] {
        Some(true) => '|',
        Some(false) => '.',
        None => '?',
    };
    for y in 0..p.h() {
        for x in 0..p.w() {
            let i = y * p.w() + x;
            let number = match p.clues()[i] {
                Clue::None => String::new(),
                Clue::Unknown => "?".to_string(),
                Clue::Number(n) => n.to_string(),
            };
            print!("{}{:>2}", if p.gray()[i] { '#' } else { '_' }, number);
            if x + 1 < p.w() {
                print!("{}", edge(y * (p.w() - 1) + x));
            }
        }
        println!();
        if y + 1 < p.h() {
            for x in 0..p.w() {
                let e = (p.w() - 1) * p.h() + y * p.w() + x;
                print!(" {}  ", if edge(e) == '|' { '-' } else { edge(e) });
            }
            println!();
        }
    }
}
fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or("missing command")?;
    if !["rate", "count", "answer", "show", "trace"].contains(&cmd.as_str()) {
        return Err("invalid command".into());
    }
    let input = args.next().ok_or("missing input")?;
    let mut limits = Limits::default();
    let mut nodes = None;
    let mut steps = false;
    let mut count = false;
    let mut no_trial = false;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--interactive" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                let interactive = Limits::interactive();
                limits.total_work = interactive.total_work;
                limits.long_read_nodes = interactive.long_read_nodes;
                limits.long_read_work = interactive.long_read_work;
            }
            "--tier" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.max_tier = value()?.parse().map_err(|_| "invalid tier")?;
                if !(1..=7).contains(&limits.max_tier) {
                    return Err("invalid tier".into());
                }
            }
            "--no-trial" if ["rate", "show", "trace"].contains(&cmd.as_str()) => no_trial = true,
            "--trial-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.trial_work = value()?.parse().map_err(|_| "invalid trial work")?;
            }
            "--total-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.total_work = value()?.parse().map_err(|_| "invalid total work")?;
            }
            "--long-read-nodes" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.long_read_nodes = value()?.parse().map_err(|_| "invalid long read nodes")?;
            }
            "--long-read-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.long_read_work = value()?.parse().map_err(|_| "invalid long read work")?;
            }
            "--nodes" if ["rate", "count", "answer", "trace"].contains(&cmd.as_str()) => {
                nodes = Some(value()?.parse().map_err(|_| "invalid nodes")?)
            }
            "--steps" if cmd == "trace" => steps = true,
            "--count" if cmd == "trace" => count = true,
            _ => return Err(format!("invalid argument: {flag}")),
        }
    }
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
            let count_start = Instant::now();
            let c = count.then(|| count_solutions(&p, 2, node_limit(&p, nodes)));
            let count_ms = count_start.elapsed().as_secs_f64() * 1000.0;
            let start = Instant::now();
            let s = solve(&p, &limits);
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            let features = summary(&p, &s);
            let mut row = json!({"id":id,"w":p.w(),"h":p.h(),"state":s.state,"tier":s.tier,"steps":s.steps.len(),"summary":features,"rating":puzsq_rating(&features),"ms":elapsed});
            if steps {
                row["step_list"] = json!(s.steps);
                row["walls"] = json!(s.walls);
            }
            if let Some(c) = c {
                row["solutions"] = json!(label(&c));
                row["count_ms"] = json!(count_ms);
                row["count_nodes"] = json!(c.nodes);
                row["answer"] = json!(c.first);
                if let Some(answer) = c
                    .first
                    .as_ref()
                    .filter(|_| c.solutions == 1 && !c.exhausted)
                {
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
                println!(
                    "{}",
                    answer
                        .iter()
                        .map(|&v| if v { '1' } else { '0' })
                        .collect::<String>()
                );
            } else {
                println!("{}", label(&c));
            }
        }
        "rate" => {
            let c = count_solutions(&p, 2, node_limit(&p, nodes));
            let mut row = json!({"solutions":label(&c)});
            if matches!(label(&c), "1" | "?") {
                let s = solve(&p, &limits);
                let features = summary(&p, &s);
                row = json!({"solutions":label(&c),"state":s.state,"tier":s.tier,"summary":features,"puzsq_rating":puzsq_rating(&features),"steps":s.steps,"walls":s.walls,"sound":c.first.as_ref().filter(|_|label(&c)=="1").map(|a|sound(&p,&s,a))});
            }
            println!("{}", serde_json::to_string_pretty(&row).unwrap());
        }
        "show" => {
            let s = solve(&p, &limits);
            let mut cells = vec![None; p.edge_count()];
            show_rooms(&p, &cells);
            for step in s.steps {
                println!(
                    "{}: wall={:?} open={:?}",
                    step.technique, step.wall, step.open
                );
                if step.technique == "long_read" {
                    let text = if step.proof_reused && step.proof_block {
                        "前の長い読みの結果から、このブロックの形が決まる。"
                    } else if step.proof_reused {
                        "前の長い読みの結果から、このブロックに関わる辺が決まる。"
                    } else if step.proof_block {
                        "長い読みで、このブロックの形が決まる。"
                    } else if step.partial {
                        "長い読みで、このブロックに関わる辺が決まる。"
                    } else {
                        "この辺を仮に決めると、その先をどう決めても行き詰まる。"
                    };
                    println!("{text}");
                }
                for i in step.wall {
                    cells[i] = Some(true);
                }
                for i in step.open {
                    cells[i] = Some(false);
                }
                show_rooms(&p, &cells);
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
