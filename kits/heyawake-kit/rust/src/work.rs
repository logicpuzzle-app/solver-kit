//! Deterministic work accounting for the expensive human probes.
//! Shared solver kernels are metered only while a human probe installs a scope.
//! The weights approximate the relative costs of scans, search nodes and DP
//! transitions. They are fixed integers and do not depend on a clock.

use std::cell::Cell;

#[derive(Clone, Copy, Default)]
struct Meter {
    limit: Option<u64>,
    used: u64,
    cut: bool,
}

thread_local! {
    static METER: Cell<Option<Meter>> = const { Cell::new(None) };
}

pub(crate) fn measure<T>(limit: Option<u64>, run: impl FnOnce() -> T) -> (T, u64, bool) {
    struct Restore(Option<Meter>);
    impl Drop for Restore {
        fn drop(&mut self) {
            METER.set(self.0);
        }
    }
    let _restore = Restore(METER.replace(Some(Meter {
        limit,
        ..Meter::default()
    })));
    let result = run();
    let meter = METER.get().unwrap();
    (result, meter.used, meter.cut)
}

/// Reserve work before doing it. A failed reservation invalidates the whole probe.
#[inline]
pub(crate) fn spend(units: u64) -> bool {
    METER.with(|cell| {
        let Some(mut meter) = cell.get() else {
            return true;
        };
        if meter.cut {
            return false;
        }
        meter.used = meter.used.saturating_add(units);
        if let Some(limit) = meter.limit {
            if meter.used >= limit {
                meter.used = limit;
                meter.cut = true;
            }
        }
        cell.set(Some(meter));
        !meter.cut
    })
}

#[inline]
pub(crate) fn cut() -> bool {
    METER.get().is_some_and(|meter| meter.cut)
}
