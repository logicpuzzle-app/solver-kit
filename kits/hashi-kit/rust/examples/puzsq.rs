// 一覧(番号 TAB 申告 TAB URL)の各盤面について、hashi-solver の星(手筋優先・先読み優先)と puzsq_rating を並べて出す。
use hashi_kit::{display_stars, puzsq_rating, rate_mode, Mode};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    for line in std::fs::read_to_string(&args[1])
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
    {
        let f: Vec<_> = line.splitn(3, '\t').collect();
        let both = rate_mode(f[2], depth, Mode::Technique)
            .and_then(|technique| Ok((technique, rate_mode(f[2], depth, Mode::Lookahead)?)));
        match both {
            Ok((technique, lookahead)) => {
                match (
                    technique.rating.as_ref(),
                    lookahead.rating.as_ref(),
                    puzsq_rating(&technique, &lookahead),
                ) {
                    (Some(a), Some(b), Some(shown)) => println!(
                        "{}\t{}\t{:.1}\t{:.1}\t{:.4}",
                        f[0],
                        f[1],
                        display_stars(a.stars),
                        display_stars(b.stars),
                        shown
                    ),
                    _ => println!("{}\t{}\t-\t-\t-", f[0], f[1]),
                }
            }
            Err(e) => println!("{}\t{}\terror\t{}", f[0], f[1], e),
        }
    }
}
