// cargo run --release --bin measure -- practice.json [--explain] [--trace] [--no-cache] [--budget 10000]
use serde::Deserialize;
use serde_json::{json, Value};
use starbattle_kit::{next_hint, techniques, Puzzle, Reply, Technique};
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Input {
    sets: Vec<Set>,
}

#[derive(Deserialize)]
struct Set {
    id: String,
    puzzles: Vec<Problem>,
}

#[derive(Deserialize)]
struct Problem {
    #[serde(flatten)]
    p: Puzzle,
    answer: Vec<Option<i8>>,
}

#[derive(Default)]
struct Options {
    explain: bool,
    trace: bool,
    no_cache: bool,
    budget: Option<f64>,
}

#[derive(Default)]
struct Stats {
    boards: usize,
    solved: usize,
    counts: BTreeMap<Technique, usize>,
    trial_boards: usize,
    fallback: usize,
    wrong: usize,
    times: Vec<Duration>,
    trial_hints: Vec<Value>,
}

impl Stats {
    fn follow(&mut self, key: &str, problem: &Problem, opts: &Options) -> Result<(), String> {
        let Problem { p, answer } = problem;
        if answer.is_empty()
            || p.h.checked_mul(p.w) != Some(answer.len())
            || !answer.iter().all(|v| matches!(v, Some(0 | 1)))
        {
            return Err(format!("{key}: answer は h × w 個の 0 または 1 が必要です"));
        }
        self.boards += 1;
        let mut shade = vec![None; answer.len()];
        let mut used_trial = false;
        for step in 1..=shade.len() + 1 {
            if opts.no_cache {
                starbattle_kit::clear_cache();
            }
            let start = Instant::now();
            let hint = next_hint(p, &shade, Some(answer), opts.budget, opts.explain)?;
            let elapsed = start.elapsed();
            if opts.trace {
                eprintln!(
                    "{}",
                    json!({"puzzle": key, "step": step, "ms": elapsed.as_secs_f64() * 1000.0, "hint": hint})
                );
            }
            match &hint {
                Reply::Done { .. } => {
                    if answer
                        .iter()
                        .zip(&shade)
                        .any(|(&a, &v)| a == Some(1) && v != a)
                    {
                        return Err(format!("{key} #{step}: まだ星が残っています"));
                    }
                    self.solved += 1;
                    return Ok(());
                }
                Reply::Wrong { wrong } => {
                    eprintln!("{key} #{step}: wrong={wrong:?}");
                    self.wrong += wrong.len();
                    return Ok(());
                }
                Reply::Hint {
                    technique,
                    cells,
                    values,
                    ..
                } => {
                    self.times.push(elapsed);
                    if let Some(id) = technique {
                        *self.counts.entry(*id).or_default() += 1;
                    } else {
                        self.fallback += 1;
                    }
                    if *technique == Some(Technique::Trial) {
                        if !used_trial {
                            self.trial_boards += 1;
                            used_trial = true;
                        }
                        if opts.explain {
                            self.trial_hints.push(json!({
                                "puzzle": key, "step": step, "shade": shade, "hint": hint
                            }));
                        }
                    }
                    if cells.is_empty() || !cells.iter().eq(values.keys()) {
                        return Err(format!("{key} #{step}: ヒントのマスが不正です"));
                    }
                    let mut wrong = 0;
                    for (&i, &v) in values {
                        if shade.get(i) != Some(&None) {
                            return Err(format!("{key} #{step}: マス {i} は未定ではありません"));
                        }
                        if answer[i] != Some(v) {
                            eprintln!(
                                "{key} #{step}: マス {i} に {v}（答えは {}）",
                                answer[i].unwrap()
                            );
                            wrong += 1;
                        }
                        shade[i] = Some(v);
                    }
                    // 間違った手の先に進むと、同じ誤りを重複して数えてしまう。
                    if wrong > 0 {
                        self.wrong += wrong;
                        return Ok(());
                    }
                }
            }
        }
        Err(format!("{key}: マス数を超えても完了しません"))
    }

    fn report(mut self, explain: bool) -> Value {
        self.times.sort_unstable();
        let n = self.times.len();
        let ms = |t: Duration| (t.as_secs_f64() * 1e6).round() / 1000.0;
        // 小さい順で ceil(0.99 * n) 番目。完了確認は含めない。
        let mut report = json!({
            "boards": self.boards, "solved": self.solved, "hints": n,
            "techniques": self.counts, "trialBoards": self.trial_boards,
            "fallback": self.fallback, "wrong": self.wrong,
            "totalMs": ms(self.times.iter().sum()),
            "p99Ms": (n > 0).then(|| ms(self.times[n - n / 100 - 1])),
            "maxMs": self.times.last().copied().map(ms),
        });
        if explain {
            report["trialHints"] = Value::Array(self.trial_hints);
        }
        report
    }
}

fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("measure <json> [--explain] [--trace] [--no-cache] [--budget ms]")?;
    let mut opts = Options::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--explain" => opts.explain = true,
            "--trace" => opts.trace = true,
            "--no-cache" => opts.no_cache = true,
            "--budget" => {
                let ms = args.next().ok_or("--budget ms")?.parse::<f64>()?;
                if !ms.is_finite() || ms < 0.0 {
                    return Err("--budget は 0 以上のミリ秒で指定してください".into());
                }
                opts.budget = Some(ms);
            }
            _ => return Err(format!("未対応の引数 {arg}").into()),
        }
    }

    let input: Input = serde_json::from_slice(&std::fs::read(path)?)?;
    let mut stats = Stats {
        counts: techniques().map(|id| (id, 0)).collect(),
        ..Stats::default()
    };
    for set in input.sets {
        for (i, problem) in set.puzzles.iter().enumerate() {
            stats.follow(&format!("{}/{}", set.id, i + 1), problem, &opts)?;
        }
    }
    if stats.boards == 0 {
        return Err("sets に問題がありません".into());
    }
    let ok = stats.wrong == 0 && stats.solved == stats.boards;
    println!(
        "{}",
        serde_json::to_string_pretty(&stats.report(opts.explain))?
    );
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|err| {
        eprintln!("measure: {err}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_answer_reveals_and_reject_unfinished_input() {
        let problem = serde_json::from_value(json!({
            "h":4, "w":4, "borders":[0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,1,1,1,1,1,1,1,1],
            "answer":[0,1,0,0, 0,0,0,1, 1,0,0,0, 0,0,1,0]
        }))
        .unwrap();
        let opts = Options {
            budget: Some(0.0),
            ..Options::default()
        };
        let mut stats = Stats::default();
        stats.follow("test/1", &problem, &opts).unwrap();
        assert_eq!(stats.solved, 1);
        assert!(stats.fallback > 0);
        assert_eq!(stats.wrong, 0);
        assert_eq!(
            stats.times.len(),
            stats.counts.values().sum::<usize>() + stats.fallback
        );
        let mut unfinished = problem;
        unfinished.answer[0] = Some(-1);
        assert!(stats.follow("test/2", &unfinished, &opts).is_err());
    }

    #[test]
    fn report_counts_wrong_marks_and_stops_the_affected_board() {
        let problem = serde_json::from_value(json!({
            "h":1, "w":2, "borders":[1], "answer":[0,1]
        }))
        .unwrap();
        let mut stats = Stats::default();
        stats
            .follow("test/1", &problem, &Options::default())
            .unwrap();
        assert_eq!(stats.wrong, 1);
        assert_eq!(stats.solved, 0);
        assert_eq!(stats.times.len(), 1);
    }

    #[test]
    fn percentile_is_nearest_rank_and_empty_samples_are_null() {
        let stats = Stats {
            times: (1..=100).rev().map(Duration::from_millis).collect(),
            ..Stats::default()
        };
        let report = stats.report(false);
        assert_eq!(report["p99Ms"], 99.0);
        assert_eq!(report["maxMs"], 100.0);
        assert!(report.get("trialHints").is_none());
        let empty = Stats::default().report(true);
        assert_eq!(empty["trialHints"], json!([]));
        assert!(empty["p99Ms"].is_null() && empty["maxMs"].is_null());
    }
}
