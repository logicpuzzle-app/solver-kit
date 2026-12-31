use shikaku_kit::{count_solutions, puzzlink, solution_owner, solve, Limits};
use std::{env, fs};
fn main() {
    let file = env::args().nth(1).expect("check <TSV>");
    for line in fs::read_to_string(file).unwrap().lines() {
        let id = line.split('\t').next().unwrap();
        let p = puzzlink::parse(line.rsplit('\t').next().unwrap()).unwrap();
        let c = count_solutions(&p, 2, 5_000_000);
        let s = solve(&p, &Limits::default());
        let valid = c
            .first
            .as_ref()
            .filter(|_| c.solutions == 1 && !c.exhausted)
            .map(|a| {
                let owners = solution_owner(&p, a).unwrap();
                s.steps.iter().all(|step| {
                    step.cells.iter().all(|&(i, id)| owners[i] == id)
                        && step.open.iter().all(|&i| !a[i])
                        && step.wall.iter().all(|&i| a[i])
                })
            });
        let label = if c.exhausted {
            "?"
        } else if c.solutions >= 2 {
            "2+"
        } else if c.solutions == 1 {
            "1"
        } else {
            "0"
        };
        println!("{id}\t{label}\t{:?}\t{}\t{:?}", s.state, s.tier, valid);
    }
}
