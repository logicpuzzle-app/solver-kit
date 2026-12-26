// Stars.ts
pub(crate) fn step(level: f64, score: f64) -> f64 {
    if level == 4.79 {
        return (4. + 0.2 * (score / 3.).max(1.).log2()).min(5.);
    }
    if level == 4.8 {
        return (4. + 0.2 * (score / 6.).max(1.).log2()).min(5.);
    }
    if level == 4.975 {
        return 4.;
    }
    if level == 6. {
        return 4.8 + (0.1 * (score / 50.).max(1.).log10()).min(0.2);
    }
    if level == 5. {
        return 3.2 + (0.5 * score.max(1.).log10()).min(1.5);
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
    let bonus = [0., 0.1, 0.2, 0.3, 0.5][kind - 2];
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
