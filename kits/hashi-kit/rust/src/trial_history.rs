// TrialHistory.ts
use crate::{board::Branch, thinking_cost::Proof, Draw};
use serde::Serialize;
#[derive(Clone, Debug, Serialize)]
pub struct TrialRow {
    pub code: &'static str,
    pub checked: Vec<usize>,
    pub targets: Vec<usize>,
    pub draws: Vec<Draw>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasons: Option<Vec<serde_json::Value>>,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factor: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<TrialHistory>,
}
#[derive(Clone, Debug, Serialize)]
pub struct TrialHistory {
    pub rows: Vec<TrialRow>,
    pub excluded: bool,
    pub multi_stage: bool,
    pub depth: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<&'static str>,
    pub kept: usize,
    pub removed: usize,
}
fn row(code: &'static str, checked: Vec<usize>, targets: Vec<usize>, draws: Vec<Draw>) -> TrialRow {
    TrialRow {
        code,
        checked,
        targets,
        draws,
        reasons: None,
        kind: "unknown",
        base: None,
        factor: None,
        points: None,
        branch: None,
    }
}
pub(crate) fn history(branch: &Branch, proof: Option<&Proof>, excluded: bool) -> TrialHistory {
    let multi_stage = proof.is_some_and(|p| p.nested);
    let mut rows: Vec<_> = branch
        .logs
        .iter()
        .map(|l| {
            let mut row = row(
                l.code,
                l.checked.clone(),
                l.targets.clone(),
                l.draws.clone(),
            );
            row.reasons = l.reasons.clone();
            row
        })
        .collect();
    let numeric = rows.last().is_some_and(|r| r.code.starts_with('9'));
    let terminal = proof.map(|p| p.terminal).or(branch.terminal).or_else(|| {
        if numeric {
            rows.last().map(|r| r.code)
        } else {
            None
        }
    });
    if !numeric {
        if let Some(t) = terminal {
            let ids = proof
                .map(|p| p.witness.clone())
                .or_else(|| branch.closed.first().cloned())
                .unwrap_or_default();
            let targets = if t == "singleExit" {
                proof.map(|p| vec![p.origin]).unwrap_or_else(|| ids.clone())
            } else {
                ids.clone()
            };
            rows.push(row(t, ids, targets, vec![]));
        }
    }
    let mut depth = 1;
    for (i, r) in rows.iter_mut().enumerate() {
        let entry = proof.and_then(|p| p.steps.iter().enumerate().find(|(_, s)| s.index + 1 == i));
        if i == 0 {
            r.kind = "start";
        } else if r.code.starts_with('9') {
            r.kind = "contradiction";
        } else if excluded || proof.is_some_and(|p| p.removed.contains(&(i - 1))) {
            r.kind = "excluded";
        } else if let Some((order, s)) = entry {
            r.kind = "kept";
            r.base = Some(s.cost);
            let factor = if multi_stage { 1 } else { order + 1 };
            r.factor = Some(factor);
            r.points = Some(s.cost as f64 * factor as f64);
        }
        if let Some(b) = branch.logs.get(i).and_then(|l| l.branch.as_deref()) {
            let h = history(
                b,
                entry.and_then(|(_, s)| s.inner.as_deref()),
                excluded || r.kind == "excluded",
            );
            depth = depth.max(1 + h.depth);
            r.branch = Some(h);
        }
    }
    TrialHistory {
        rows,
        excluded,
        multi_stage,
        depth,
        total: proof.map(|p| p.score),
        terminal,
        kept: proof.map_or(0, |p| p.steps.len()),
        removed: proof.map_or(0, |p| p.removed.len()),
    }
}
