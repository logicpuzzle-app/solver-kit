use nurimisaki_kit::{count_solutions, puzzlink, solve, Limits, State};
fn main() {
    let path = std::env::args().nth(1).expect("check <TSV>");
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let id = line.split('\t').next().unwrap();
        let p = match puzzlink::parse(line.rsplit('\t').next().unwrap()) {
            Ok(p) => p,
            Err(e) => {
                println!("{id}\terror\t{e}");
                continue;
            }
        };
        let c = count_solutions(&p, 2, 5_000_000);
        let label = if c.solutions >= 2 {
            "2+"
        } else if c.exhausted {
            "?"
        } else if c.solutions == 1 {
            "1"
        } else {
            "0"
        };
        let s = solve(&p, &Limits::default());
        let sound = if label == "1" {
            let a = c.first.as_ref().unwrap();
            (s.state != State::Broken
                && s.steps
                    .iter()
                    .all(|t| t.black.iter().all(|&i| a[i]) && t.white.iter().all(|&i| !a[i])))
            .to_string()
        } else {
            "-".to_string()
        };
        println!("{id}\t{label}\t{:?}\t{}\t{sound}", s.state, s.tier);
    }
}
