// NumberReasons.ts, Reason.ts
use crate::{board::Log, num::Num, Draw, DIRS};
use serde_json::{json, Value};

pub(crate) fn reason(kind: &str, values: Value, marks: Value) -> Value {
    let mut result = json!({"kind": kind, "values": values});
    if let (Some(result), Some(marks)) = (result.as_object_mut(), marks.as_object()) {
        result.extend(marks.clone());
    }
    result
}

pub(crate) fn number_log(n: &Num, draw: Draw, code: &'static str) -> Log {
    let id = n.id;
    let mut log = Log::local(code, id, draw);
    if code == "1X01" {
        return log;
    }
    let pair = |d: usize| [id, n.adj[d]];
    let total: i32 = n.limits.iter().sum();
    let active = DIRS.into_iter().filter(|&d| n.limits[d] > 0);
    let required: Vec<_> = DIRS.into_iter().filter(|&d| draw[d] > 0).collect();
    let mut reasons = vec![
        reason(
            "hint",
            json!([n.original, n.remain]),
            json!({
                "blue":[id], "candidates":DIRS.into_iter().filter(|&d| n.hands[d] > 0).map(pair).collect::<Vec<_>>()
            }),
        ),
        reason(
            "limits",
            json!([n.limits, total]),
            json!({
                "blue":[id], "candidates":active.map(pair).collect::<Vec<_>>()
            }),
        ),
    ];
    for max in [1, 2] {
        let dirs: Vec<_> = required
            .iter()
            .copied()
            .filter(|&d| n.limits[d] == max && total - max < n.remain)
            .collect();
        if !dirs.is_empty() {
            reasons.push(reason(
                "minimum",
                json!([dirs, total - max, n.remain]),
                json!({
                    "blue":[id], "candidates":dirs.iter().copied().map(pair).collect::<Vec<_>>()
                }),
            ));
        }
    }
    for &omitted in &required {
        let available = total - n.limits[omitted];
        if available < n.remain {
            continue;
        }
        let mut bounds = vec![];
        let mut blocked = vec![];
        let mut escape = false;
        for d in DIRS {
            let min = if d == omitted {
                0
            } else {
                (n.remain - (available - n.limits[d])).max(0)
            };
            let max = if d == omitted {
                0
            } else {
                n.remain.min(n.limits[d])
            };
            let mut counts = vec![];
            for add in min..=max {
                if n.exit(d, add) {
                    escape = true;
                } else if add != 0 || n.hands[d] != 0 {
                    counts.push(add);
                }
            }
            if !counts.is_empty() {
                blocked.push(pair(d));
            }
            bounds.push(counts);
        }
        if !escape {
            for (d, counts) in bounds.iter().enumerate() {
                for &add in counts {
                    log.end_reads.push((id, d, add));
                }
            }
        }
        reasons.push(reason(
            if escape { "localFlags" } else { "noExit" },
            json!([omitted, bounds]),
            json!({
                "blue":[id], "candidates":[pair(omitted)], "blocked":blocked
            }),
        ));
    }
    reasons.push(reason(
        "digitResult",
        json!([draw]),
        json!({
            "blue":[id], "forced":required.into_iter().map(pair).collect::<Vec<_>>()
        }),
    ));
    log.reasons = Some(reasons);
    log
}
