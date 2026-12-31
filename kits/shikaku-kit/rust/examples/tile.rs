// Generate a tiled puzzle using only the published own fixtures.
#[path = "support/tile.rs"]
mod support;
use shikaku_kit::puzzlink;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let puzzle = match args.as_slice() {
        [id, across, down] => across
            .parse()
            .ok()
            .zip(down.parse().ok())
            .and_then(|(across, down)| support::tile(id, across, down)),
        _ => None,
    };
    let Some(puzzle) = puzzle else {
        eprintln!("Usage: tile <own-id> <across> <down>");
        std::process::exit(2);
    };
    println!(
        "{}x{}x{}\t{}",
        args[0],
        args[1],
        args[2],
        puzzlink::to_puzzlink(&puzzle)
    );
}
