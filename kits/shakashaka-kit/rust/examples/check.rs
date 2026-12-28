use shakashaka_kit::*;
fn main() {
    let path = std::env::args().nth(1).expect("TSV path");
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (id, rest) = line.split_once('\t').unwrap_or((line, ""));
        let p = match puzzlink::parse(rest.rsplit('\t').next().unwrap_or("")) {
            Ok(p) => p,
            Err(e) => {
                println!("{id}\terror\t{e}");
                continue;
            }
        };
        let c = count_solutions(&p, 2, 5_000_000);
        let s = solve(&p, &Limits::default());
        let label = if c.solutions >= 2 {
            "2+"
        } else if c.exhausted {
            "?"
        } else if c.solutions == 1 {
            "1"
        } else {
            "0"
        };
        let sound = if label == "1" {
            let a = c.first.as_ref().unwrap();
            s.cells.iter().zip(a).all(|(&m, &v)| m & (1 << v) != 0)
                && s.steps.iter().all(|step| {
                    step.white.iter().all(|&i| a[i] == 0)
                        && step.triangles.iter().all(|&(i, v)| a[i] == v)
                        && step.shaded.iter().all(|&i| a[i] != 0)
                        && step.narrowed.iter().all(|&(i, m)| m & (1 << a[i]) != 0)
                })
        } else {
            true
        };
        println!(
            "{id}\t{label}\t{:?}\t{}\t{}",
            s.state,
            s.tier,
            if label == "1" {
                if sound {
                    "ok"
                } else {
                    "mismatch"
                }
            } else {
                "-"
            }
        );
    }
}
