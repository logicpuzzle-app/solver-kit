use serde_json::json;
use shakashaka_kit::*;
use std::{env, fs, process, time::Instant};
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
fn compatible(s: &Solved, a: &[u8]) -> bool {
    s.cells.iter().zip(a).all(|(&m, &v)| m & (1 << v) != 0)
        && s.steps.iter().all(|r| {
            r.white.iter().all(|&i| a[i] == 0)
                && r.triangles.iter().all(|&(i, v)| a[i] == v)
                && r.shaded.iter().all(|&i| a[i] != 0)
                && r.narrowed.iter().all(|&(i, m)| m & (1 << a[i]) != 0)
        })
}
fn show(p: &Puzzle, masks: &[u8]) {
    for row in masks.chunks(p.w()).enumerate() {
        for (x, &m) in row.1.iter().enumerate() {
            let c = p.clues()[row.0 * p.w() + x];
            let ch = match c {
                Clue::Unknown => '#',
                Clue::Number(n) => char::from_digit(n as u32, 10).unwrap(),
                Clue::None => {
                    if m.count_ones() == 1 {
                        ['.', '◤', '◥', '◢', '◣'][m.trailing_zeros() as usize]
                    } else if m & 1 == 0 {
                        '△'
                    } else {
                        '?'
                    }
                }
            };
            print!("{ch} ")
        }
        println!();
    }
}
fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or("missing command")?;
    let input = args.next().ok_or("missing input")?;
    let mut limits = Limits::default();
    let mut nodes = None;
    let mut steps = false;
    let mut count = false;
    let mut no_trial = false;
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or("missing value");
        match flag.as_str() {
            "--tier" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.max_tier = value()?.parse().map_err(|_| "invalid tier")?;
                if !(1..=7).contains(&limits.max_tier) {
                    return Err("invalid tier".into());
                }
            }
            "--trial-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.trial_work = value()?.parse().map_err(|_| "invalid work")?
            }
            "--total-work" if ["rate", "show", "trace"].contains(&cmd.as_str()) => {
                limits.total_work = value()?.parse().map_err(|_| "invalid work")?;
                limits.large_total_work = None;
            }
            "--nodes" if ["rate", "count", "answer", "trace"].contains(&cmd.as_str()) => {
                nodes = Some(value()?.parse().map_err(|_| "invalid nodes")?)
            }
            "--no-trial" if ["rate", "show", "trace"].contains(&cmd.as_str()) => no_trial = true,
            "--steps" if cmd == "trace" => steps = true,
            "--count" if cmd == "trace" => count = true,
            _ => return Err("invalid flag".into()),
        }
    }
    if no_trial {
        limits.trial_work = 0;
    }
    let node_limit = |p: &Puzzle| nodes.unwrap_or(if p.len() > 900 { 100_000 } else { 5_000_000 });
    let trace = |id: &str, p: &Puzzle, count: bool, steps: bool| {
        let c = count.then(|| count_solutions(p, 2, node_limit(p)));
        let t = Instant::now();
        let s = solve(p, &limits);
        let ms = t.elapsed().as_secs_f64() * 1000.;
        let f = summary(p, &s);
        let mut row = json!({"id":id,"w":p.w(),"h":p.h(),"state":s.state,"tier":s.tier,"steps":s.steps.len(),"summary":f,"rating":puzsq_rating(&f),"ms":ms});
        if steps {
            row["step_list"] = json!(s.steps);
            row["initial_cells"] = json!(s.initial_cells);
            row["cells"] = json!(s.cells)
        }
        if let Some(c) = c {
            row["solutions"] = json!(label(&c));
            row["nodes"] = json!(c.nodes);
            if let Some(a) = c.first.filter(|_| c.solutions == 1 && !c.exhausted) {
                row["sound"] = json!(compatible(&s, &a));
            }
        }
        row
    };
    if cmd == "trace" {
        for line in fs::read_to_string(input)
            .map_err(|e| e.to_string())?
            .lines()
        {
            let id = line.split('\t').next().unwrap_or("");
            match puzzlink::parse(line.rsplit('\t').next().unwrap_or("")) {
                Ok(p) => println!("{}", trace(id, &p, count, steps)),
                Err(e) => println!("{}", json!({"id":id,"error":e.to_string()})),
            }
        }
        return Ok(());
    }
    let p = puzzlink::parse(&input).map_err(|e| e.to_string())?;
    match cmd.as_str() {
        "rate" => {
            let c = count_solutions(&p, 2, node_limit(&p));
            let mut row = json!({"solutions":label(&c)});
            if label(&c) == "1" {
                let s = solve(&p, &limits);
                let f = summary(&p, &s);
                row = json!({"solutions":"1","state":s.state,"tier":s.tier,"summary":f,"puzsq_rating":puzsq_rating(&f),"steps":s.steps,"cells":s.cells,"sound":compatible(&s,c.first.as_ref().unwrap())});
            }
            println!("{}", serde_json::to_string_pretty(&row).unwrap());
        }
        "count" => println!("{}", label(&count_solutions(&p, 2, node_limit(&p)))),
        "answer" => {
            let c = count_solutions(&p, 1, node_limit(&p));
            if let Some(a) = c.first {
                show(&p, &a.iter().map(|&v| 1 << v).collect::<Vec<_>>())
            } else {
                println!("{}", label(&c))
            }
        }
        "show" => {
            let s = solve(&p, &limits);
            let mut cells = s.initial_cells.clone();
            show(&p, &cells);
            for step in &s.steps {
                println!("{}", serde_json::to_string(step).unwrap());
                for &i in &step.white {
                    cells[i] = 1;
                }
                for &(i, v) in &step.triangles {
                    cells[i] = 1 << v;
                }
                for &i in &step.shaded {
                    cells[i] = 30;
                }
                for &(i, m) in &step.narrowed {
                    cells[i] = m;
                }
                show(&p, &cells);
            }
            println!("{:?} tier {}", s.state, s.tier);
        }
        _ => return Err("invalid command".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}\nshakashaka rate|count|answer|show <URL> or trace <TSV> [--tier N] [--no-trial] [--trial-work N] [--total-work N] [--nodes N] [--steps] [--count]");
        process::exit(2)
    }
}
