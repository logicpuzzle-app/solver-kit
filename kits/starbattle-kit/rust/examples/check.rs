//! Count solutions independently and compare every returned mark with the first solution.
use starbattle_kit::{count_solutions, puzzlink, solve, Limit, State};
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("check <TSV>");
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let id = line.split('\t').next().unwrap();
        let Some((_, url)) = line.rsplit_once('\t') else {
            println!("{id}\tparse_error");
            continue;
        };
        let Ok(p) = puzzlink::parse(url) else {
            println!("{id}\tparse_error");
            continue;
        };
        let start = Instant::now();
        let count = count_solutions(&p, 2, 50_000_000);
        let count_ms = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let solved = solve(&p, Limit::Work(u64::MAX));
        let solve_ms = start.elapsed().as_secs_f64() * 1000.0;
        let compatible = count.first.as_ref().map(|stars| {
            solved.steps.iter().all(|step| {
                step.hint["values"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .all(|(i, v)| {
                        let i: usize = i.parse().unwrap();
                        v.as_i64() == Some(i64::from(stars.contains(&i)))
                    })
            })
        });
        let label = if count.exhausted {
            "?"
        } else if count.solutions >= 2 {
            "2+"
        } else if count.solutions == 1 {
            "1"
        } else {
            "0"
        };
        let state = if solved.state == State::Solved {
            "solved"
        } else {
            "stuck"
        };
        let max_work = solved.steps.iter().map(|s| s.work).max().unwrap_or(0);
        println!(
            "{id}\t{label}\t{state}\t{}\t{}\t{max_work}\t{solve_ms:.3}\t{count_ms:.3}",
            compatible.map_or("unknown", |ok| if ok {
                "compatible"
            } else {
                "incompatible"
            }),
            solved.steps.len()
        );
    }
}
