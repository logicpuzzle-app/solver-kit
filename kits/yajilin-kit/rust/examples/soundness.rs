//! 手筋ソルバーが間違った手を出していないかを、制約エンジンの唯一解と突き合わせて確かめる。
//!
//! 使い方: cargo run --release --example soundness -- <一覧.tsv> [--no-trial] [--max-cells N]
//! 一覧は「番号 <TAB> … <TAB> URL」（URL は最後の列）。唯一解の盤面だけを調べる。
//! 調べること:
//!   - 矛盾（Broken）と言わない
//!   - 決めた黒・白・線・線なしが、すべて唯一解と合う
//!   - 完解と言ったときは、答えが唯一解と同じ
//! 違いがあった盤面は「番号 <TAB> 種類 <TAB> 最初に間違えた手の理由」を 1 行出す。盤面は出さない。
//! 最後に集計を標準エラーに出し、違いが 1 つでもあれば終了コード 1。
use std::collections::BTreeMap;
use yajilin_kit::answer_model::{AnswerModel, LINE_BAR, LINE_LINE};
use yajilin_kit::board::to_id;
use yajilin_kit::puzzlink::decode_url;
use yajilin_kit::search::count_solutions;
use yajilin_kit::solution::Solution;
use yajilin_kit::solver::{run_all, SolveOptions, SolveOutcome, SolveStatus};

/// ソルバーの設定。手筋の層を切り替えるフィールドが増えたら、ここだけを直す。
fn options(args: &[String]) -> SolveOptions {
    SolveOptions {
        human: args.iter().any(|a| a == "--human"),
        no_trial: args.iter().any(|a| a == "--no-trial"),
        max_passes: 0,
        human_deep_budget: 0,
        human_resort_budget: args
            .iter()
            .position(|a| a == "--resort-budget")
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
    }
}

/// 途中の状態が唯一解と食い違う点を数える。
fn state_mismatches(answer: &AnswerModel, solution: &Solution) -> (usize, usize, usize, usize) {
    let wrong_black = answer
        .black_cells
        .iter()
        .filter(|id| !solution.blacks.contains(id))
        .count();
    let wrong_white = answer
        .white_cells
        .iter()
        .chain(answer.inner_line.iter())
        .chain(answer.edge.iter().map(|(id, _)| id))
        .filter(|id| solution.blacks.contains(id))
        .count();
    let mut wrong_line = 0;
    let mut wrong_bar = 0;
    for (map, lines) in [
        (&answer.horizontal, &solution.horizontal),
        (&answer.vertical, &solution.vertical),
    ] {
        for (id, state) in map.iter() {
            if *state == LINE_LINE && !lines.contains(&id) {
                wrong_line += 1;
            }
            if *state == LINE_BAR && lines.contains(&id) {
                wrong_bar += 1;
            }
        }
    }
    (wrong_black, wrong_white, wrong_line, wrong_bar)
}

/// 記録された手を順に見て、唯一解と合わない最初の手の理由を返す。
fn first_wrong_reason(outcome: &SolveOutcome, solution: &Solution) -> &'static str {
    for entry in &outcome.recorder.entries {
        let wrong = match entry.kind {
            "black" => entry
                .cells
                .iter()
                .any(|p| !solution.blacks.contains(&to_id(*p))),
            "white" => entry
                .cells
                .iter()
                .any(|p| solution.blacks.contains(&to_id(*p))),
            "line" | "bar" => entry.cells.windows(2).any(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let is_line = if a.y == b.y {
                    solution
                        .horizontal
                        .contains(&to_id(if a.x < b.x { a } else { b }))
                } else {
                    solution
                        .vertical
                        .contains(&to_id(if a.y < b.y { a } else { b }))
                };
                is_line != (entry.kind == "line")
            }),
            _ => false,
        };
        if wrong {
            return entry.reason;
        }
    }
    "(記録にない手)"
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = std::fs::read_to_string(&args[0]).expect("一覧を読めない");
    let max_cells: i32 = args
        .iter()
        .position(|a| a == "--max-cells")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(1300);
    let (mut checked, mut skipped, mut bad, mut completed) = (0, 0, 0, 0);
    let (mut step_total, mut step_max) = (0usize, 0usize);
    let mut by_reason: BTreeMap<&'static str, usize> = BTreeMap::new();
    for line in list.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        let Ok(board) = decode_url(cols[cols.len() - 1]) else {
            skipped += 1;
            continue;
        };
        if board.cols * board.rows > max_cells {
            skipped += 1;
            continue;
        }
        let counted = count_solutions(&board, 2, 2_000_000);
        if counted.aborted || counted.solutions.len() != 1 {
            skipped += 1;
            continue;
        }
        let solution = &counted.solutions[0];
        let outcome = run_all(&board, None, options(&args));
        checked += 1;
        let (wb, ww, wl, wx) = state_mismatches(&outcome.answer, solution);
        let mut kind = String::new();
        if outcome.status == SolveStatus::Broken {
            kind.push_str("broken ");
        }
        if wb + ww + wl + wx > 0 {
            kind.push_str(&format!("black={wb} white={ww} line={wl} bar={wx} "));
        }
        if outcome.status == SolveStatus::Completed {
            completed += 1;
            let same = outcome.answer.black_cells.len() == solution.blacks.len()
                && [
                    (&outcome.answer.horizontal, &solution.horizontal),
                    (&outcome.answer.vertical, &solution.vertical),
                ]
                .iter()
                .all(|(map, lines)| {
                    map.iter().filter(|(_, s)| **s == LINE_LINE).count() == lines.len()
                });
            if !same {
                kind.push_str("completed-but-different ");
            }
        }
        // 人間手筋の手順を順に当てはめると、最終の答えと同じ黒・線になるか。
        if !outcome.steps.is_empty() || outcome.stats.human_level > 0 {
            use std::collections::BTreeSet;
            let (mut blacks, mut across, mut down) =
                (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
            let mut repeated = false;
            for step in &outcome.steps {
                repeated |= step.is_empty();
                for p in &step.blacks {
                    repeated |= !blacks.insert(to_id(*p));
                }
                for p in &step.horizontal_lines {
                    repeated |= !across.insert(to_id(*p));
                }
                for p in &step.vertical_lines {
                    repeated |= !down.insert(to_id(*p));
                }
            }
            let lines = |map: &yajilin_kit::ordered::OrderedMap<i8>| {
                map.iter()
                    .filter(|(_, state)| **state == LINE_LINE)
                    .map(|(id, _)| id)
                    .collect::<BTreeSet<_>>()
            };
            if repeated
                || blacks != outcome.answer.black_cells.iter().collect()
                || across != lines(&outcome.answer.horizontal)
                || down != lines(&outcome.answer.vertical)
            {
                kind.push_str("steps-do-not-replay ");
            }
            step_total += outcome.steps.len();
            step_max = step_max.max(outcome.steps.len());
        }
        if !kind.is_empty() {
            bad += 1;
            let reason = first_wrong_reason(&outcome, solution);
            *by_reason.entry(reason).or_default() += 1;
            println!("{}\t{}\t{}", cols[0], kind.trim_end(), reason);
        }
    }
    eprintln!("調べた {checked}  完解 {completed}  飛ばした {skipped}  違い {bad}");
    eprintln!("手順の手数 合計 {step_total}  最大 {step_max}");
    for (reason, count) in &by_reason {
        eprintln!("  {reason}: {count}");
    }
    if bad > 0 {
        std::process::exit(1);
    }
}
