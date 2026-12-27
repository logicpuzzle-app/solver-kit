// Stars.ts, TechniqueScoring.ts
pub(crate) fn step(level: f64, score: f64) -> f64 {
    if level == 4.79 {
        return (4. + 0.2 * (score / 3.).max(1.).log2()).min(5.);
    }
    if level == 4.8 {
        return (4. + 0.2 * (score / 6.).max(1.).log2()).min(5.);
    }
    if level == 4.76 {
        return 3.2;
    }
    if matches!(level, 4.77 | 4.795 | 4.975 | 4.99) {
        return 4.;
    }
    if matches!(level, 4.96 | 4.995) {
        return 4.5;
    }
    if level == 6. {
        return 4.8 + (0.1 * (score / 50.).max(1.).log10()).min(0.2);
    }
    if level == 5. {
        return 3.0 + (0.5 * score.max(1.).log10()).min(1.5);
    }
    let normal = (1. + 0.36 * (score - 3.).max(0.)).min(3.1);
    if level == 4.75 {
        normal.max(2.5)
    } else {
        normal
    }
}
pub(crate) fn chain(hints: usize, adjusted: usize) -> f64 {
    let tenths = [25, 35, 38, 40, 41, 42, 43];
    (tenths[hints.saturating_sub(2).min(6)] + adjusted).min(44) as f64 / 10.
}
pub(crate) fn wall(score: f64, non_standard: usize) -> f64 {
    (30. + score - 3. + non_standard as f64) / 10.
}
pub(crate) fn ab(kind: usize, score: f64, crossing: bool) -> f64 {
    let bonus = [0., 0.1, 0.3, 0.3, 0.7][kind - 2];
    let extra = if crossing && kind != 6 { 0.3 } else { 0. };
    (4. + bonus + extra + 0.1 * (score / 6.).max(1.).log2()).min(5.)
}

/// Converts internal evaluation stars to the displayed difficulty grade.
pub fn display_stars(stars: f64) -> f64 {
    let value = stars.clamp(1.0, 5.0);
    let grade = (value + 0.5).floor();
    let fraction = if grade == 1.0 {
        (value - 1.0) * 2.0
    } else if grade == 5.0 {
        (value - 4.5) * 2.0
    } else {
        value - grade + 0.5
    };
    let tenths = ((fraction * 10.0 + 1e-10 + 0.5).floor()).min(9.0);
    grade + tenths / 10.0
}

// TechniqueScoring.ts
pub(crate) fn ab_with_reasons(
    kind: &str,
    score: f64,
    crossing: bool,
    large: bool,
    reasons: &[serde_json::Value],
) -> f64 {
    let bonus = match kind {
        "basicAB" => 0.,
        "extendedAB" => 0.1,
        "localAB" => 0.3,
        "wideAB" => {
            if large {
                0.6
            } else {
                0.3
            }
        }
        "crossingChain" => 0.7,
        _ => 0.,
    };
    let extra = if crossing && kind != "crossingChain" {
        0.3
    } else {
        0.
    };
    let load = 0.1 * (score / 6.).max(1.).log2();
    let region = if kind == "localAB"
        && reasons
            .iter()
            .any(|r| matches!(r["kind"].as_str(), Some("diagonalAB" | "diagonalPair")))
    {
        0.2
    } else {
        0.
    };
    let mut depth = 0;
    let mut merges = 0;
    if kind == "localAB" {
        for r in reasons {
            if let Some(d) = r["derivation"]["depth"].as_u64() {
                depth = depth.max(d.saturating_sub(1));
            }
            if r["derivation"]["merged"].as_bool() == Some(true) {
                merges += 1;
            }
        }
    } else if kind == "crossingChain" {
        let mut branches: Vec<Vec<serde_json::Value>> = vec![];
        for r in reasons {
            match r["kind"].as_str() {
                Some("omit") => branches.push(vec![]),
                Some("propagation") => {
                    if let Some(branch) = branches.last_mut() {
                        crate::insert(branch, r["forced"][0].clone());
                    }
                }
                _ => {}
            }
        }
        depth = branches
            .iter()
            .map(|b| b.len().saturating_sub(1))
            .max()
            .unwrap_or(0) as u64;
        if branches.iter().filter(|b| !b.is_empty()).count() >= 2 {
            merges = 1;
        }
    }
    let combination = (0.1 * depth as f64 + 0.15 * merges as f64).min(0.5);
    (4. + bonus + extra + load + region + combination).min(5.)
}
