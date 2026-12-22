//! 計測用。手筋ごとの呼び出し回数・確定を出した回数・所要時間を数える。
//!
//! `solve --profile` のときだけ記録する。切ってあるときは関数を呼ぶだけ。

use std::cell::RefCell;

use crate::status::Status;

#[derive(Clone, Copy, Debug, Default)]
pub struct Row {
    pub name: &'static str,
    pub calls: u64,
    pub advanced: u64,
    pub nanos: u128,
}

thread_local! {
    static TABLE: RefCell<Option<Vec<Row>>> = const { RefCell::new(None) };
}

pub fn enable() {
    TABLE.with(|table| *table.borrow_mut() = Some(Vec::new()));
}

pub(crate) fn enabled() -> bool {
    TABLE.with(|table| table.borrow().is_some())
}

fn record(name: &'static str, advanced: bool, nanos: u128) {
    TABLE.with(|table| {
        let mut table = table.borrow_mut();
        let Some(rows) = table.as_mut() else { return };
        let at = match rows.iter().position(|row| row.name == name) {
            Some(at) => at,
            None => {
                rows.push(Row {
                    name,
                    ..Row::default()
                });
                rows.len() - 1
            }
        };
        rows[at].calls += 1;
        rows[at].advanced += u64::from(advanced);
        rows[at].nanos += nanos;
    });
}

/// 入れ子にしてよい。外側の時間は内側の時間を含む。
pub fn time(name: &'static str, run: impl FnOnce() -> Status) -> Status {
    if !enabled() {
        return run();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let start = std::time::Instant::now();
        let status = run();
        record(name, status == Status::Advanced, start.elapsed().as_nanos());
        status
    }
    #[cfg(target_arch = "wasm32")]
    {
        let status = run();
        record(name, status == Status::Advanced, 0);
        status
    }
}

/// human の段を測る。元の手筋のプロファイルと同じ出力形式で返す。
pub(crate) fn probe<T>(
    name: &'static str,
    run: impl FnOnce() -> Result<Option<T>, ()>,
) -> Result<Option<T>, ()> {
    if !enabled() {
        return run();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let start = std::time::Instant::now();
    let result = run();
    #[cfg(not(target_arch = "wasm32"))]
    let nanos = start.elapsed().as_nanos();
    #[cfg(target_arch = "wasm32")]
    let nanos = 0;
    record(name, matches!(result, Ok(Some(_))), nanos);
    result
}

/// human の 1 巡の内訳。内側の計測時間は外側にも含まれる。
pub(crate) fn measure<T>(name: &'static str, run: impl FnOnce() -> T) -> T {
    if !enabled() {
        return run();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let start = std::time::Instant::now();
    let result = run();
    #[cfg(not(target_arch = "wasm32"))]
    let nanos = start.elapsed().as_nanos();
    #[cfg(target_arch = "wasm32")]
    let nanos = 0;
    record(name, false, nanos);
    result
}

pub fn report() -> Vec<Row> {
    TABLE.with(|table| table.borrow().clone().unwrap_or_default())
}
