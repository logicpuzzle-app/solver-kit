use serde_json::json;
use shikaku_kit::{
    check_solution, count_solutions, puzsq_rating, puzzlink, solution_owner, solve, summary, Count,
    Limits, Puzzle, Solved,
};
use std::{
    env, fs,
    io::{self, Read},
    process,
    time::Instant,
};
const USAGE:&str="shikaku rate|count|answer|show <URL> [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--nodes N] [--unlimited]\nshikaku trace <TSV> [--steps] [--count] [same limits]";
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
    let Ok(owner) = solution_owner(p, answer) else {
        return false;
    };
    s.steps.iter().all(|step| {
        step.cells.iter().all(|&(i, id)| owner[i] == id)
            && step.wall.iter().all(|&i| answer[i])
            && step.open.iter().all(|&i| !answer[i])
    }) && s
        .owner
        .iter()
        .zip(&owner)
        .all(|(a, &b)| a.is_none_or(|a| a == b))
        && s.walls
            .iter()
            .zip(answer)
            .all(|(a, &b)| a.is_none_or(|a| a == b))
        && check_solution(p, answer).is_ok()
}
fn show(p: &Puzzle, owner: &[Option<usize>]) {
    for row in owner.chunks(p.w()) {
        for v in row {
            match v {
                Some(id) => print!("{id:>3} "),
                None => print!("  ? "),
            }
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
    let mut limits = Limits::default();
    let mut nodes = 5_000_000;
    let mut steps = false;
    let mut count = false;
    let mut no_trial = false;
    let solving = ["rate", "show", "trace"].contains(&cmd.as_str());
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--tier" if solving => {
                limits.max_tier = value()?.parse().map_err(|_| "invalid tier")?;
                if !(1..=7).contains(&limits.max_tier) {
                    return Err("invalid tier".into());
                }
            }
            "--trial-work" if solving => {
                limits.trial_work = value()?.parse().map_err(|_| "invalid trial work")?
            }
            "--total-work" if solving => {
                limits.total_work = value()?.parse().map_err(|_| "invalid total work")?
            }
            "--no-trial" if solving => no_trial = true,
            "--unlimited" if solving => {
                let tier = limits.max_tier;
                limits = Limits::unlimited();
                limits.max_tier = tier;
            }
            "--nodes" if cmd != "show" => nodes = value()?.parse().map_err(|_| "invalid nodes")?,
            "--steps" if cmd == "trace" => steps = true,
            "--count" if cmd == "trace" => count = true,
            _ => return Err(format!("invalid argument: {flag}")),
        }
    }
    if no_trial {
        limits.trial_work = 0;
    }
    if cmd == "trace" {
        let text = if input == "-" {
            let mut text = String::new();
            io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| e.to_string())?;
            text
        } else {
            fs::read_to_string(input).map_err(|e| e.to_string())?
        };
        for line in text.lines() {
            let id = line.split('\t').next().unwrap_or("");
            let p = match line
                .rsplit_once('\t')
                .ok_or("missing puzzle column".to_string())
                .and_then(|(_, url)| puzzlink::parse(url))
            {
                Ok(p) => p,
                Err(e) => {
                    println!("{}", json!({"id":id,"error":e}));
                    continue;
                }
            };
            let c = count.then(|| count_solutions(&p, 2, nodes));
            let start = Instant::now();
            let s = solve(&p, &limits);
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let summary_start = Instant::now();
            let features = summary(&p, &s);
            let summary_ms = summary_start.elapsed().as_secs_f64() * 1000.0;
            let mut row = json!({"id":id,"w":p.w(),"h":p.h(),"state":s.state,"tier":s.tier,"steps":s.steps.len(),"summary":features,"rating":puzsq_rating(&features),"ms":ms,"summary_ms":summary_ms});
            if steps {
                row["step_list"] = json!(s.steps);
                row["owner"] = json!(s.owner);
                row["walls"] = json!(s.walls);
                row["rects"] = json!(s.rects);
                row["clues"] = json!(p.numbers());
            }
            if let Some(c) = c {
                row["solutions"] = json!(label(&c));
                row["count_nodes"] = json!(c.nodes);
                if let Some(answer) = c.first.as_ref().filter(|_| label(&c) == "1") {
                    row["sound"] = json!(sound(&p, &s, answer));
                    if steps {
                        row["answer"] = json!(answer);
                    }
                }
            }
            println!("{row}");
        }
        return Ok(());
    }
    let p = puzzlink::parse(&input)?;
    match cmd.as_str() {
        "count" => println!("{}", label(&count_solutions(&p, 2, nodes))),
        "answer" => {
            let c = count_solutions(&p, 1, nodes);
            if let Some(a) = c.first {
                let owner = solution_owner(&p, &a).map_err(|e| format!("{e:?}"))?;
                show(&p, &owner.into_iter().map(Some).collect::<Vec<_>>());
            } else {
                println!("{}", label(&c));
            }
        }
        "rate" => {
            let c = count_solutions(&p, 2, nodes);
            if matches!(label(&c), "0" | "2+") {
                println!("{}", json!({"solutions":label(&c)}));
                return Ok(());
            }
            let s = solve(&p, &limits);
            let features = summary(&p, &s);
            println!("{}",serde_json::to_string_pretty(&json!({"solutions":label(&c),"state":s.state,"tier":s.tier,"summary":features,"puzsq_rating":puzsq_rating(&features),"steps":s.steps,"owner":s.owner,"walls":s.walls,"rects":s.rects,"sound":c.first.as_ref().filter(|_|label(&c)=="1").map(|a|sound(&p,&s,a))})).unwrap());
        }
        "show" => {
            let s = solve(&p, &limits);
            let mut owner = vec![None; p.len()];
            for (id, &(i, _)) in p.numbers().iter().enumerate() {
                owner[i] = Some(id);
            }
            show(&p, &owner);
            for step in s.steps {
                println!("{} {:?}", step.technique, step.cells);
                for (i, id) in step.cells {
                    owner[i] = Some(id);
                }
                show(&p, &owner);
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
