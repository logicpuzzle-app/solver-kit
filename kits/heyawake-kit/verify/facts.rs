//! へやわけの問題を cspuz で解き、全解で共通のマスを出す。1 行目は UNIQUE / MULTI n / NOSOL / UNREADABLE、
//! 続く行は盤面(# 黒、+ 白、. どちらもありうる)。
use cspuz_rs_puzzles::puzzles::heyawake;

fn main() {
    let code = std::env::args().nth(1).expect("usage: facts <heyawake/W/H/...>");
    let url = format!("https://puzz.link/p?{code}");
    let Some((borders, clues)) = heyawake::deserialize_problem(&url) else {
        println!("UNREADABLE");
        return;
    };
    match heyawake::solve_heyawake(&borders, &clues) {
        None => println!("NOSOL"),
        Some(cells) => {
            let open = cells.iter().flatten().filter(|cell| cell.is_none()).count();
            if open == 0 {
                println!("UNIQUE");
            } else {
                println!("MULTI {open}");
            }
            for row in &cells {
                let line: String = row
                    .iter()
                    .map(|cell| match cell {
                        Some(true) => '#',
                        Some(false) => '+',
                        None => '.',
                    })
                    .collect();
                println!("{line}");
            }
        }
    }
}
