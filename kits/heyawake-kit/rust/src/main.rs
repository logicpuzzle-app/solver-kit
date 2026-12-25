mod rate_cli;

use std::process::ExitCode;

use heyawake_kit::answer_methods::AnswerMethods;
use heyawake_kit::answer_model::AnswerModel;
use heyawake_kit::difficulty::{difficulty, format_breakdown, puzsq_rating_hundredths};
use heyawake_kit::format::{format_answer, format_board};
use heyawake_kit::puzzlink::{decode_url, encode_code, encode_url};
use heyawake_kit::search::count_solutions;
use heyawake_kit::solver::{
    judge, run_all, technique_list, Solutions, SolveOptions, SolveStatus, TIER_COUNT,
};
use heyawake_kit::status::Status;

/// 大盤面で解数を数え切れないときは `SOLUTIONS ?` とし、多解と区別する。
const UNIQUENESS_NODES: u64 = 2_000_000;

fn read_problem(source: &str) -> Result<heyawake_kit::board::Board, String> {
    let trimmed = source.trim();
    if heyawake_kit::puzzlink::is_heyawake_url(trimmed) {
        return decode_url(trimmed);
    }
    let text = std::fs::read_to_string(trimmed)
        .map_err(|error| format!("問題が読めません ({trimmed}): {error}"))?;
    decode_url(text.trim())
}

fn run(args: &[String]) -> Result<i32, String> {
    match args.first().map(String::as_str).unwrap_or("") {
        "rate" => rate_cli::run(&args[1..]),
        "human" => human(&args[1..]),
        "region-candidates" => {
            let board = read_problem(args.get(1).ok_or("region-candidates needs a problem")?)?;
            println!("{}", heyawake_kit::human::driver::region_candidates_json(&board));
            Ok(0)
        }
        "show" => {
            let board = read_problem(args.get(1).ok_or("show needs a problem")?)?;
            print!("{}", format_board(&board));
            println!("CODE {}", encode_code(&board));
            println!("URL {}", encode_url(&board));
            Ok(0)
        }
        "solve" => {
            let board = read_problem(args.get(1).ok_or("solve needs a problem")?)?;
            let profile = args.iter().any(|arg| arg == "--profile");
            if profile {
                heyawake_kit::profile::enable();
            }
            let options = SolveOptions {
                no_trial: args.iter().any(|arg| arg == "--no-trial"),
                tier: args
                    .iter()
                    .position(|arg| arg == "--tier")
                    .and_then(|at| args.get(at + 1))
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(TIER_COUNT),
                trial_depth: args
                    .iter()
                    .position(|arg| arg == "--depth")
                    .and_then(|at| args.get(at + 1))
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(1),
                ..SolveOptions::default()
            };
            // 既定は、手筋で止まったら先に解を数え、一意と分かったときだけ仮置きを回す。
            // `--no-count` は計測用で、数え上げを省いて指定どおり(仮置きも)回す。
            let (outcome, solutions) = if args.iter().any(|arg| arg == "--no-count") {
                let outcome = run_all(&board, options);
                let solutions = match outcome.status {
                    SolveStatus::Completed => Solutions::One,
                    SolveStatus::Broken => Solutions::None,
                    SolveStatus::Stopped => Solutions::Unknown,
                };
                (outcome, solutions)
            } else {
                judge(&board, options, UNIQUENESS_NODES)
            };
            println!(
                "STATUS {}",
                match outcome.status {
                    SolveStatus::Completed => "COMPLETED",
                    SolveStatus::Stopped => "STOPPED",
                    SolveStatus::Broken => "BROKEN",
                }
            );
            println!("SOLUTIONS {}", solutions.label());
            if solutions.may_be_unique() {
                println!("DP {}", difficulty(&board, &outcome));
                let rating = puzsq_rating_hundredths(difficulty(&board, &outcome));
                println!("RATING {}.{:02}", rating / 100, rating % 100);
            } else {
                println!("DP -");
                println!("RATING -");
            }
            println!("LEVEL {}", outcome.level);
            println!("PASSES {}", outcome.passes);
            println!(
                "TRIAL {} {} {} {}",
                outcome.stats.deductions,
                outcome.stats.nested_deductions,
                outcome.stats.pure_unknown,
                outcome.stats.shallow_unknown
            );
            println!("UNKNOWN {}", outcome.answer.unknown_count());
            // 難易度の当てはめ(`fit_weights.py`)が読む。横・縦・部屋の数・数字のある部屋の数・
            // 数字の合計と、段階ごとの「止まった時点の未確定マス数」。
            let clued = board.clue_rooms();
            println!(
                "BOARD {} {} {} {} {}",
                board.cols,
                board.rows,
                board.rooms.len(),
                clued.len(),
                clued.iter().map(|&(_, n)| n).sum::<i32>()
            );
            let stall: Vec<String> = outcome.stats.stall.iter().map(|n| n.to_string()).collect();
            println!("STALL {}", stall.join(" "));
            #[cfg(feature = "shadow")]
            {
                let (hits, mismatches) = heyawake_kit::techniques::room_patterns::shadow_counts();
                println!("SHADOW {hits} {mismatches}");
            }
            if profile {
                for row in heyawake_kit::profile::report() {
                    println!(
                        "TIME {} {} {} {}",
                        row.name,
                        row.calls,
                        row.advanced,
                        row.nanos / 1000
                    );
                }
            }
            let mut counts: Vec<_> = outcome.recorder.counts.iter().collect();
            counts.sort_by_key(|(reason, _)| *reason);
            for (reason, count) in counts {
                println!("  {reason} {count}");
            }
            if args.iter().any(|arg| arg == "--breakdown") {
                print!("{}", format_breakdown(&board, &outcome));
            }
            if args.iter().any(|arg| arg == "--moves") {
                for entry in &outcome.recorder.entries {
                    let (x, y) = board.position(entry.index);
                    let colour = if entry.state == heyawake_kit::answer_model::CellState::Black {
                        "黒"
                    } else {
                        "白"
                    };
                    println!("MOVE\tR{}C{}{colour}\t{}", y + 1, x + 1, entry.reason);
                }
            }
            if let Some(i) = args.iter().position(|arg| arg == "--survey") {
                let width = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(8);
                heyawake_kit::techniques::bands::survey(
                    &board,
                    &outcome.answer,
                    width,
                    heyawake_kit::tuning::band_work(),
                );
            }
            print!("{}", format_answer(&board, &outcome.answer));
            Ok(match outcome.status {
                SolveStatus::Broken => 1,
                SolveStatus::Stopped => 2,
                SolveStatus::Completed => 0,
            })
        }
        "trace" => {
            let board = read_problem(args.get(1).ok_or("trace needs a problem")?)?;
            let mut answer = AnswerModel::new(&board);
            let list = technique_list();
            for pass in 1..=30 {
                let mut moved = false;
                for (name, technique) in &list {
                    let before = answer.unknown_count();
                    let mut methods = AnswerMethods::new(&board, &mut answer, None);
                    let status = technique(&mut methods);
                    let decided = before - answer.unknown_count();
                    if decided > 0 || status == Status::Broken {
                        println!("pass {pass} {name}: {decided} マス確定 ({status:?})");
                        moved = true;
                    }
                    if status == Status::Broken {
                        print!("{}", format_answer(&board, &answer));
                        return Ok(0);
                    }
                }
                if !moved {
                    println!("pass {pass}: 進展なし");
                    break;
                }
            }
            print!("{}", format_answer(&board, &answer));
            Ok(0)
        }
        "patterns" => {
            // 調査用: 数字部屋ごとに、いまの盤面と両立する置き方の数を出す。
            let board = read_problem(args.get(1).ok_or("patterns needs a problem")?)?;
            let limit: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(1000);
            let answer = AnswerModel::new(&board);
            for (room_id, want) in board.clue_rooms() {
                let room = board.room(room_id);
                let shown = match heyawake_kit::techniques::room_patterns::list_patterns(
                    &board, &answer, room_id, want, limit, 50_000_000,
                ) {
                    Err(()) => "置き方なし".to_string(),
                    Ok(None) => format!("{limit} 超"),
                    Ok(Some(patterns)) => patterns.len().to_string(),
                };
                println!(
                    "room {room_id} ({},{})-({},{}) {want}: {shown}",
                    room.bounds.min_x, room.bounds.min_y, room.bounds.max_x, room.bounds.max_y
                );
            }
            Ok(0)
        }
        "answer" => {
            let board = read_problem(args.get(1).ok_or("answer needs a problem")?)?;
            let found = count_solutions(&board, 2, 20_000_000);
            println!("SOLUTIONS {}", found.solutions.len());
            println!("ABORTED {}", if found.aborted { 1 } else { 0 });
            if let Some(answer) = found.solutions.first() {
                print!("{}", format_answer(&board, answer));
            }
            Ok(0)
        }
        "bounds" => {
            // 調査用: 手筋(仮置きなし)で進めたところで、部屋ごとの詰め込みの余りを出す。
            let board = read_problem(args.get(1).ok_or("bounds needs a problem")?)?;
            let outcome = run_all(
                &board,
                SolveOptions {
                    no_trial: true,
                    ..SolveOptions::default()
                },
            );
            for (room_id, cells, need, capacity, slack) in
                heyawake_kit::techniques::room_patterns::room_bounds(&board, &outcome.answer)
            {
                let room = board.room(room_id);
                println!(
                    "ROOM\t{room_id}\tcells={cells}\tneed={need}\tcapacity={capacity}\tslack={}\tbox={}x{}",
                    slack.map_or("-".to_string(), |value| value.to_string()),
                    room.bounds.max_x - room.bounds.min_x + 1,
                    room.bounds.max_y - room.bounds.min_y + 1,
                );
            }
            Ok(0)
        }
        "unique" => {
            // 手筋つきの探索で答えを 2 つまで数える。
            let board = read_problem(args.get(1).ok_or("unique needs a problem")?)?;
            let nodes: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(200_000);
            let found = heyawake_kit::guided_search::count_guided(&board, 2, nodes);
            println!("SOLUTIONS {}", found.solutions.len());
            println!("ABORTED {}", if found.aborted { 1 } else { 0 });
            println!("NODES {}", found.nodes);
            Ok(0)
        }
        _ => Err("usage: heyawake <show|solve|answer|unique|trace|human|rate> <problem>".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code as u8),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

fn human(args: &[String]) -> Result<i32, String> {
    let mut source = None;
    let mut moves_json = false;
    let mut region = heyawake_kit::human::driver::RegionOptions::default();
    let mut profile = false;
    for arg in args {
        if region.parse(arg)? { continue; }
        match arg.as_str() {
            "--moves-json" => moves_json = true,
            "--profile" => profile = true,
            value if !value.starts_with("--") && source.is_none() => source = Some(value),
            _ => return Err("usage: heyawake human <problem> [--moves-json] [--profile]".into()),
        }
    }
    let board = read_problem(source.ok_or("human needs a problem")?)?;
    if profile {
        heyawake_kit::profile::enable();
    }
    let outcome = heyawake_kit::human::driver::run_with_region(&board, region)?;
    let summary = outcome.level_summary(&board);
    if moves_json {
        eprintln!("HUMAN {:?} {}", outcome.status, outcome.answer.unknown_count());
        eprintln!("HUMAN_LEVELS {}", summary.json());
        for (index, step) in outcome.moves.iter().enumerate() {
            println!("{}", step.json(&board, index + 1));
        }
    } else {
        println!(
            "{{\"status\":\"{:?}\",\"summary\":{},\"moves\":[",
            outcome.status,
            summary.json()
        );
        for (index, step) in outcome.moves.iter().enumerate() {
            if index != 0 {
                println!(",");
            }
            print!("{}", step.json(&board, index + 1));
        }
        println!("]}}");
    }
    if profile {
        for row in heyawake_kit::profile::report() {
            eprintln!("WORK {} {} {}", row.name, row.calls, row.nanos);
        }
    }
    Ok(match outcome.status {
        SolveStatus::Broken => 1,
        SolveStatus::Stopped => 2,
        SolveStatus::Completed => 0,
    })
}
