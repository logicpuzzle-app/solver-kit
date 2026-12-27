// RatingSummary.ts CLI
use hashi_kit::{count_solutions, rate_mode, Board, Mode};
use serde_json::json;
use std::{
    env,
    fs::File,
    io::{self, BufRead, Write},
};
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let command = args.first().ok_or("missing_command")?;
    let input = args.get(1).ok_or("missing_input")?;
    let mut depth = 4;
    let mut mode = Mode::Technique;
    // Optional trace diagnostics are written to stderr, leaving JSONL intact.
    let timing = command == "trace" && args[2..].iter().any(|arg| arg == "--timing");
    let flags: Vec<_> = args[2..]
        .iter()
        .filter(|arg| !timing || arg.as_str() != "--timing")
        .cloned()
        .collect();
    for pair in flags.chunks(2) {
        match pair {
            [flag, n] if flag == "--depth" => {
                depth = n.parse::<u32>().map_err(|_| "invalid_depth")?
            }
            [flag, name] if flag == "--mode" => {
                mode = match name.as_str() {
                    "technique" => Mode::Technique,
                    "lookahead" => Mode::Lookahead,
                    _ => return Err("invalid_mode".into()),
                }
            }
            _ => return Err(
                "usage: hashi rate|trace|count <input> [--depth N] [--mode technique|lookahead]"
                    .into(),
            ),
        }
    }
    match command.as_str() {
        "rate" => println!(
            "{}",
            serde_json::to_string(&rate_mode(input, depth, mode)?).map_err(|e| e.to_string())?
        ),
        "trace" => {
            let file = File::open(input).map_err(|e| e.to_string())?;
            let mut out = io::BufWriter::new(io::stdout().lock());
            for line in io::BufReader::new(file).lines() {
                let line = line.map_err(|e| e.to_string())?;
                if line.trim().is_empty() {
                    continue;
                }
                let mut fields = line.splitn(3, '\t');
                let id = fields.next().unwrap_or("");
                let _ = fields.next();
                let start = std::time::Instant::now();
                let rated = fields.next().map(|url| rate_mode(url, depth, mode));
                if timing {
                    let state = rated
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .map(|r| r.state);
                    eprintln!(
                        "{}",
                        json!({"id":id,"seconds":start.elapsed().as_secs_f64(),"state":state})
                    );
                }
                let data = match rated {
                    Some(Ok(r)) => json!({"id":id,"data":r.trace_json()}),
                    Some(Err(e)) => json!({"id":id,"error":e}),
                    None => json!({"id":id,"error":"invalid_tsv"}),
                };
                writeln!(out, "{data}").map_err(|e| e.to_string())?;
            }
        }
        "count" => {
            let result = count_solutions(&Board::parse(input)?, 2, 1_000_000);
            println!(
                "{}",
                if result.solutions >= 2 {
                    "2+"
                } else if result.exhausted {
                    "?"
                } else if result.solutions == 1 {
                    "1"
                } else {
                    "0"
                }
            );
        }
        _ => return Err("unknown_command".into()),
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
