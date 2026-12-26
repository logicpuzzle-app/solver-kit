use serde_json::{json, Value};
use starbattle_kit::{
    count_solutions, puzsq_rating, puzzlink, solve_with_explain, summary, Limit, Puzzle,
};
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

const NODE_LIMIT: u64 = 50_000_000;
const USAGE: &str = "usage: starbattle rate <URL> [--work N | --budget-ms X]\n       starbattle count <URL>\n       starbattle trace <TSV> [--work N | --budget-ms X] [--explain]";

fn trace(p: &Puzzle, limit: Limit, explain: bool) -> Value {
    let start = Instant::now();
    let solved = solve_with_explain(p, limit, explain);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let summary = summary(&solved);
    json!({
        "h":p.h(), "w":p.w(), "k":p.k(), "open":solved.open,
        "stars":solved.stars, "steps":solved.steps.iter().map(|s| &s.hint).collect::<Vec<_>>(),
        "state":solved.state, "work":solved.steps.iter().map(|s| s.work).collect::<Vec<_>>(),
        "rating":puzsq_rating(&summary), "summary":summary, "ms":ms
    })
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let command = args.next().ok_or("missing command")?;
    let input = args.next().ok_or("missing input")?;
    let mut limit = None;
    let mut explain = false;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--work" if limit.is_none() && command != "count" => {
                limit = Some(Limit::Work(
                    args.next()
                        .ok_or("missing work")?
                        .parse()
                        .map_err(|_| "invalid work")?,
                ));
            }
            "--budget-ms" if limit.is_none() && command != "count" => {
                let ms: f64 = args
                    .next()
                    .ok_or("missing budget")?
                    .parse()
                    .map_err(|_| "invalid budget")?;
                if !ms.is_finite() || ms < 0.0 {
                    return Err("invalid budget".into());
                }
                limit = Some(Limit::Millis(ms));
            }
            "--explain" if command == "trace" && !explain => explain = true,
            _ => return Err(format!("invalid flag {flag}")),
        }
    }
    let limit = limit.unwrap_or(Limit::Work(u64::MAX));
    match command.as_str() {
        "count" | "rate" => {
            let p = puzzlink::parse(&input).map_err(|e| e.to_string())?;
            let count = count_solutions(&p, 2, NODE_LIMIT);
            let label = if count.solutions >= 2 {
                "2+"
            } else if count.exhausted {
                "?"
            } else if count.solutions == 1 {
                "1"
            } else {
                "0"
            };
            if command == "count" {
                println!("{label}");
            } else if label == "1" {
                let mut row = trace(&p, limit, false);
                row["solutions"] = json!(label);
                row["step_count"] = json!(row["steps"].as_array().unwrap().len());
                println!("{row}");
            } else {
                println!("{}", json!({"solutions":label,"state":"unrated"}));
            }
        }
        "trace" => {
            let file = std::fs::File::open(input).map_err(|e| e.to_string())?;
            let mut out = io::BufWriter::new(io::stdout().lock());
            for line in io::BufReader::new(file).lines() {
                let line = line.map_err(|e| e.to_string())?;
                if line.trim().is_empty() {
                    continue;
                }
                let id = line.split('\t').next().unwrap();
                let mut row = match line.rsplit_once('\t') {
                    Some((_, url)) => match puzzlink::parse(url) {
                        Ok(p) => trace(&p, limit, explain),
                        Err(e) => json!({"error":e.to_string()}),
                    },
                    None => json!({"error":"invalid_tsv"}),
                };
                row["id"] = json!(id);
                writeln!(out, "{row}").map_err(|e| e.to_string())?;
            }
            out.flush().map_err(|e| e.to_string())?;
        }
        _ => return Err("unknown command".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}\n{USAGE}");
        std::process::exit(2);
    }
}
