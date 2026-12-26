// 一覧(番号 TAB 申告 TAB URL)の各盤面について、hashi-solver の星と puzsq_rating を並べて出す。
use hashi_kit::{display_stars, puzsq_rating, rate};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let depth: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    for line in std::fs::read_to_string(&args[1]).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<_> = line.splitn(3, '\t').collect();
        match rate(f[2], depth) {
            Ok(r) => match (r.rating.as_ref(), puzsq_rating(&r)) {
                (Some(rating), Some(shown)) => println!("{}\t{}\t{:.1}\t{:.4}", f[0], f[1], display_stars(rating.stars), shown),
                _ => println!("{}\t{}\t-\t-", f[0], f[1]),
            },
            Err(e) => println!("{}\t{}\terror\t{}", f[0], f[1], e),
        }
    }
}
