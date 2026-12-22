// 配信と学習で使う固定の探索設定。
pub fn quick_cells() -> usize {
    12
}
pub fn quick_search() -> usize {
    300
}
pub fn quick_room() -> usize {
    3_000
}
pub fn sweep_work() -> usize {
    400_000
}
pub fn sweep_max() -> usize {
    20_000
}
pub fn room_cases() -> usize {
    4
}
pub fn window_cases() -> usize {
    3
}
pub fn quick_listing() -> usize {
    0
}
pub fn sweep_deep() -> usize {
    1
}
pub fn trial_deep() -> usize {
    1
}
pub fn trial_search() -> usize {
    2_000
}
pub fn trial_room() -> usize {
    20_000
}
pub fn trial_listing() -> usize {
    64
}
pub fn trace_trial() -> usize {
    0
}
pub fn quick_outside() -> usize {
    1
}
pub fn case_trial() -> usize {
    1
}
pub fn case_trial_sweep() -> usize {
    0
}
pub fn nested_trial() -> usize {
    1
}

pub fn rows() -> usize {
    2
}
pub fn rows_min() -> usize {
    10
}
pub fn rows_slack() -> usize {
    10
}
pub fn rows_budget() -> usize {
    20_000_000
}
pub fn trial_rows() -> usize {
    1
}
pub fn rows_connect_budget() -> usize {
    150_000_000
}
pub fn rows_light_budget() -> usize {
    300_000
}
pub fn inner_rows() -> usize {
    1
}
pub fn rows_edges() -> usize {
    12_000_000
}

pub fn packing() -> usize {
    1
}
pub fn bands() -> usize {
    // 1 は全盤だけ、2 は幅 6 の帯だけ。3 から順に調べる範囲を広げる。
    7
}
pub fn band_work() -> usize {
    5_000_000
}
pub fn band_trace() -> usize {
    0
}
pub fn link_work() -> usize {
    // 節点を 1 回読むたびに、最大 64 通りを同時に調べる。
    let default = usize::try_from(4_500_000_000u64).unwrap_or(usize::MAX);
    default
}
