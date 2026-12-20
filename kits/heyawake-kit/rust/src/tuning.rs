//! 計測用のつまみ。環境変数で既定値を差し替えて、採否を決める実験に使う。
use std::sync::OnceLock;

fn knob(cell: &'static OnceLock<usize>, name: &str, default: usize) -> usize {
    *cell.get_or_init(|| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    })
}

pub fn quick_cells() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_QUICK_CELLS", 12)
}
pub fn quick_search() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_QUICK_SEARCH", 300)
}
pub fn quick_room() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_QUICK_ROOM", 3_000)
}
pub fn sweep_work() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_SWEEP_WORK", 400_000)
}
pub fn sweep_max() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_SWEEP_MAX", 20_000)
}
pub fn room_cases() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROOM_CASES", 4)
}
pub fn window_cases() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_WINDOW_CASES", 3)
}
pub fn quick_listing() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_QUICK_LISTING", 0)
}
pub fn sweep_deep() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_SWEEP_DEEP", 1)
}
pub fn trial_deep() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRIAL_DEEP", 1)
}
pub fn trial_search() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRIAL_SEARCH", 2_000)
}
pub fn trial_room() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRIAL_ROOM", 20_000)
}
pub fn trial_listing() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRIAL_LISTING", 64)
}
pub fn trace_trial() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRACE_TRIAL", 0)
}
pub fn quick_outside() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_QUICK_OUTSIDE", 1)
}
pub fn case_trial() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_CASE_TRIAL", 1)
}
pub fn case_trial_sweep() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_CASE_TRIAL_SWEEP", 0)
}
pub fn nested_trial() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_NESTED_TRIAL", 1)
}

pub fn rows() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS", 2)
}
pub fn rows_min() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_MIN", 10)
}
pub fn rows_slack() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_SLACK", 10)
}
pub fn rows_budget() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_BUDGET", 20_000_000)
}
pub fn trial_rows() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_TRIAL_ROWS", 1)
}
pub fn rows_connect_budget() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_CONNECT_BUDGET", 150_000_000)
}
pub fn rows_light_budget() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_LIGHT_BUDGET", 300_000)
}
pub fn inner_rows() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_INNER_ROWS", 1)
}
pub fn rows_edges() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_ROWS_EDGES", 12_000_000)
}

pub fn packing() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_PACKING", 1)
}
pub fn bands() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    // 1 は全盤だけ、2 は幅 6 の帯だけ。3 から順に調べる範囲を広げる。
    knob(&CELL, "HW_BANDS", 7)
}
pub fn band_work() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_BAND_WORK", 5_000_000)
}
pub fn band_trace() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    knob(&CELL, "HW_BAND_TRACE", 0)
}
pub fn link_work() -> usize {
    static CELL: OnceLock<usize> = OnceLock::new();
    // 節点を 1 回読むたびに、最大 64 通りを同時に調べる。
    let default = usize::try_from(4_500_000_000u64).unwrap_or(usize::MAX);
    knob(&CELL, "HW_LINK_WORK", default)
}
