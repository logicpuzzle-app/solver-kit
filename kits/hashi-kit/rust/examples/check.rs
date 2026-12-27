// 一覧(番号 TAB 申告 TAB URL)の各盤面について、解を数え、判定の各手を解と突き合わせる。
// 複数解の盤面は、見つけた 1 つめの解と突き合わせる（どの解とも両立しない手があれば check_failed になる）。
use hashi_kit::{count_solutions, rate_checked_mode, Board, Mode, State};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let mode = match args.get(3).map(String::as_str) {
        None | Some("technique") => Mode::Technique,
        Some("lookahead") => Mode::Lookahead,
        Some(_) => panic!("invalid mode"),
    };
    for line in std::fs::read_to_string(&args[1])
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
    {
        let f: Vec<_> = line.splitn(3, '\t').collect();
        let Ok(board) = Board::parse(f[2]) else {
            println!("{}\tparse_error", f[0]);
            continue;
        };
        let count = count_solutions(&board, 2, 5_000_000);
        if count.exhausted || count.solutions == 0 {
            println!(
                "{}\tsolutions={}{}",
                f[0],
                count.solutions,
                if count.exhausted { "?" } else { "" }
            );
            continue;
        }
        let unique = count.solutions == 1;
        let solution = count.first.unwrap();
        let start = std::time::Instant::now();
        match rate_checked_mode(board, depth, &solution, mode) {
            Ok(r) => {
                let same = {
                    let mut a = r.bridges.clone();
                    let mut b = solution.clone();
                    let k = |x: &hashi_kit::Bridge| (x.from.min(x.to), x.from.max(x.to), x.count);
                    a.sort_by_key(k);
                    b.sort_by_key(k);
                    a.iter().map(k).eq(b.iter().map(k))
                };
                let state = match r.state {
                    State::Solved => "solved",
                    State::Unrated => "unrated",
                    State::Unfinished => "unfinished",
                    State::Contradiction => "contradiction",
                };
                println!(
                    "{}\t{}\t{}\t{:.3}",
                    f[0],
                    state,
                    if !unique {
                        "multiple"
                    } else if same {
                        "answer_ok"
                    } else {
                        "answer_differs"
                    },
                    start.elapsed().as_secs_f64()
                );
            }
            Err(e) => println!("{}\tcheck_failed\t{}", f[0], e),
        }
    }
}
