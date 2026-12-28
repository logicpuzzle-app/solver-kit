//! コーパスの各盤面を手筋ソルバーで解き、1 行ずつ記録を出す。
//!
//! 使い方: cargo run --release --example evaluate -- <一覧.tsv> [--human] [--no-trial] [--max-cells N] [--deep-budget N] [--resort-budget N]
//! 一覧は「番号 <TAB> 申告の星 <TAB> … <TAB> URL」（URL は最後の列）。
//! 出力は「番号 申告 幅 高さ 状態 段階 パス数 仮置きの手数 仮置きの最大の深さ
//! 手筋だけで残ったマス 点数 難易度(×100) ミリ秒 解の数(0・1・2・? は打ち切り) 手筋ごとの回数」。
//! --human のとき末尾に人間手筋の段階、F2直前の未定マス、F1・F2の手数、E2b・B2の適用回数、G2の保存関係数、F2初手の理由と深さ、F2作業量を加える。
//! 盤面は出さない。
use std::time::Instant;
use yajilin_kit::difficulty::{difficulty, puzsq_rating_hundredths};
use yajilin_kit::puzzlink::decode_url;
use yajilin_kit::search::count_solutions;
use yajilin_kit::solver::{run_all, SolveOptions, SolveStatus};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = std::fs::read_to_string(&args[0]).expect("一覧を読めない");
    let no_trial = args.iter().any(|a| a == "--no-trial");
    let human_deep_budget: u64 = args
        .iter()
        .position(|a| a == "--deep-budget")
        .map_or(0, |i| {
            args.get(i + 1)
                .expect("--deep-budget requires N")
                .parse()
                .expect("--deep-budget requires an unsigned integer")
        });
    // 極端に大きい盤面は 1 問で何十分もかかるので、既定では飛ばす。
    let max_cells: i32 = args
        .iter()
        .position(|a| a == "--max-cells")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(1300);
    for line in list.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 3 {
            continue;
        }
        let Ok(board) = decode_url(cols[cols.len() - 1]) else {
            println!("{}\t{}\tinvalid", cols[0], cols[1]);
            continue;
        };
        if board.cols * board.rows > max_cells {
            println!(
                "{}\t{}\t{}\t{}\ttoo-large",
                cols[0], cols[1], board.cols, board.rows
            );
            continue;
        }
        let start = Instant::now();
        let outcome = run_all(
            &board,
            None,
            SolveOptions {
                human: args.iter().any(|a| a == "--human"),
                no_trial,
                max_passes: 0,
                human_deep_budget,
                human_resort_budget: args
                    .iter()
                    .position(|a| a == "--resort-budget")
                    .and_then(|i| args.get(i + 1))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            },
        );
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let status = match outcome.status {
            SolveStatus::Completed => "completed",
            SolveStatus::Stopped => "stopped",
            SolveStatus::Broken => "broken",
        };
        let score = difficulty(&outcome, &board);
        let counted = count_solutions(&board, 2, 2_000_000);
        let solutions = if counted.aborted {
            "?".to_string()
        } else {
            counted.solutions.len().to_string()
        };
        let mut counts: Vec<(&str, i32)> = outcome
            .recorder
            .counts
            .iter()
            .map(|(k, v)| (*k, *v))
            .collect();
        counts.sort();
        let counts: Vec<String> = counts.iter().map(|(k, v)| format!("{k}={v}")).collect();
        print!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}\t{}",
            cols[0],
            cols[1],
            board.cols,
            board.rows,
            status,
            outcome.stats.level,
            outcome.stats.passes,
            outcome.stats.trial_deductions,
            outcome.stats.max_trial_count,
            outcome.stats.pure_undecided,
            score,
            puzsq_rating_hundredths(score),
            ms,
            solutions,
            counts.join(",")
        );
        if args.iter().any(|a| a == "--human") {
            print!(
                "\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                outcome.stats.human_level,
                outcome.stats.human_undecided,
                outcome.stats.short_deductions,
                outcome.stats.deep_deductions,
                outcome.stats.human_pair_cases,
                outcome.stats.human_triple_counts,
                outcome.answer.human_parity_relations.len(),
                outcome.stats.human_first_deep_reason,
                outcome.stats.human_first_deep_passes,
                outcome.stats.human_deep_work
            );
            let human_score = yajilin_kit::difficulty::human_difficulty(&outcome, &board);
            print!(
                "\t{}\t{}",
                human_score,
                yajilin_kit::difficulty::human_rating_hundredths(human_score)
            );
            let join = |values: Vec<String>| values.join(",");
            print!(
                "\t{}\t{}",
                join(
                    outcome
                        .stats
                        .human_steps
                        .iter()
                        .map(|v| v.to_string())
                        .collect()
                ),
                join(
                    outcome
                        .stats
                        .human_first_remaining
                        .iter()
                        .map(|v| v.to_string())
                        .collect()
                )
            );
        }
        println!();
    }
}
