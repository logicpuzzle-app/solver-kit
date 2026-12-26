use super::bands::Bands;
use super::enclose;
use super::explain::Step;
use super::remainder::Remainders;
use super::{
    App, Board, Context, Contradiction, Details, Emit, Explanation, HintResult, Limit, Mark,
    Puzzle, Reason, Reply, Scan, Technique, CROSS, OPEN, STAR,
};
use Technique::*;

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn now() -> f64;
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> f64 {
    use std::time::SystemTime;
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

// Millis preserves the original strict comparisons at the search and trial boundaries.
struct Budget {
    limit: Limit,
    deadline: f64,
    work: u64,
}

impl Budget {
    fn new(limit: Limit) -> Self {
        let deadline = match limit {
            Limit::Millis(ms) => {
                #[cfg(any(not(target_arch = "wasm32"), feature = "wasm"))]
                {
                    now() + ms
                }
                #[cfg(all(target_arch = "wasm32", not(feature = "wasm")))]
                {
                    if ms > 0.0 {
                        f64::INFINITY
                    } else {
                        0.0
                    }
                }
            }
            Limit::Work(_) => 0.0,
        };
        Self {
            limit,
            deadline,
            work: 0,
        }
    }

    fn can_start(&self) -> bool {
        match self.limit {
            Limit::Millis(_) => {
                #[cfg(any(not(target_arch = "wasm32"), feature = "wasm"))]
                {
                    now() < self.deadline
                }
                #[cfg(all(target_arch = "wasm32", not(feature = "wasm")))]
                {
                    self.deadline > 0.0
                }
            }
            Limit::Work(n) => n == u64::MAX || self.work < n,
        }
    }

    fn exhausted(&self) -> bool {
        match self.limit {
            Limit::Millis(_) => {
                #[cfg(any(not(target_arch = "wasm32"), feature = "wasm"))]
                {
                    now() > self.deadline
                }
                #[cfg(all(target_arch = "wasm32", not(feature = "wasm")))]
                {
                    self.deadline <= 0.0
                }
            }
            Limit::Work(n) => n != u64::MAX && self.work >= n,
        }
    }
}

pub(super) const ORDER: [Technique; Trial as usize] = [
    Around, Full, Last, Placements, Band, Block, Tiling, Reserve, Count, Remainder, Enclose,
    Bounds, Overlap,
];

#[derive(Default)]
pub(super) struct Base {
    pub enclosures: enclose::Base,
    pub remainders: Remainders,
}

// 通常の手筋をすべて使い切った盤だけを、直後の仮置きの比較元にする。
pub(super) enum Pass<'a> {
    Search(&'a mut Base),
    Assume(&'a [i8], &'a Base),
    Replay(&'a Details),
}

impl Pass<'_> {
    // 空きが多い盤の仮置きでは、枝ごとに範囲の表や帯の組を作り直さない。
    pub fn large_assumption(&self) -> bool {
        matches!(self, Self::Assume(base, _) if base.iter().filter(|&&c| c == OPEN).count() > 64)
    }
}

impl App {
    // ★ が決まる手では従来どおり最初の ★ を目標にする。囲み以降は × だけでも止める。
    fn target(&self) -> Option<Mark> {
        let star = self.found.iter().find(|&&(_, v)| v == STAR);
        if self.id >= Enclose {
            star.or(self.found.first()).copied()
        } else {
            star.copied()
        }
    }
}

// 目標の印までの一本道だけを残す。途中盤そのものは start と found から復元できる。
struct Path {
    start: Vec<i8>,
    steps: Vec<App>,
    target: Mark,
}

impl Path {
    // 手筋がまだ使えるだけでは、その前に別の手が見つかるかもしれない。
    // 前回と全マスが一致する地点に限れば、以降の各手の直前の盤も順に一致する。
    fn advance(&mut self, s: &[i8]) -> bool {
        // 目標の印を含む最後の手は残し、それより前で全印が書かれた手まで進める。
        let prefix = self.steps[..self.steps.len() - 1]
            .iter()
            .take_while(|step| step.found.iter().all(|&(i, v)| s[i] == v))
            .count();
        for step in self.steps.drain(..prefix) {
            for (i, v) in step.found {
                self.start[i] = v;
            }
        }
        self.start == s
    }
}

struct Saved {
    puzzle: Puzzle,
    board: Board,
    limit: Limit,
    path: Path,
}

thread_local! {
    static PREVIOUS: std::cell::Cell<Option<Saved>> = const { std::cell::Cell::new(None) };
}

/// 次の呼び出しを、先読みのない状態から始める（計測用）。
pub fn clear_cache() {
    PREVIOUS.set(None);
}

#[test]
fn order_and_ids_match_technique_ranks() {
    let ids = [
        "around",
        "full",
        "last",
        "placements",
        "band",
        "block",
        "tiling",
        "reserve",
        "count",
        "remainder",
        "enclose",
        "bounds",
        "overlap",
        "trial",
    ];
    for (rank, id) in ORDER.into_iter().chain([Trial]).enumerate() {
        assert_eq!(id as usize, rank);
        assert_eq!(serde_json::to_value(id).unwrap(), ids[rank]);
    }
}

impl Board {
    fn write(&self, s: &mut [i8], found: &[Mark]) -> Scan {
        for &(i, v) in found {
            if s[i] != OPEN {
                if s[i] != v {
                    return Err(self.contradiction(|| {
                        Context::new(
                            Reason::ConflictingMark {
                                existing: s[i],
                                value: v,
                            },
                            vec![i],
                        )
                    }));
                }
                continue;
            }
            if v == STAR && self.near[i].iter().any(|&j| s[j] == STAR) {
                return Err(self.contradiction(|| {
                    let mut cells = vec![i];
                    cells.extend(self.near[i].iter().copied().filter(|&j| s[j] == STAR));
                    Context::new(Reason::AdjacentStars, cells)
                }));
            }
            s[i] = v;
        }
        Ok(())
    }

    fn look(
        &self,
        s: &[i8],
        id: Technique,
        pass: &mut Pass,
        bands: &mut Bands,
        emit: &mut Emit,
    ) -> Scan {
        match id {
            Around => self.around(s, emit),
            Full | Last => self.full_or_last(s, id, emit),
            Placements => self.placements(
                s,
                match pass {
                    Pass::Assume(base, _) => Some(*base),
                    _ => None,
                },
                emit,
            ),
            Block => self.block(s, emit),
            Band | Reserve | Count => self.bands(s, id, bands, emit),
            Tiling => self.tiling(s, emit),
            Remainder => self.remainder(s, pass, emit),
            Enclose => self.enclose(s, pass, bands, emit),
            Bounds => self.range_bounds(s, pass, emit),
            Overlap => self.overlap(s, pass, bands, emit),
            Trial => unreachable!(),
        }
    }

    fn easiest(&self, s: &[i8], mut pass: Pass) -> Result<Option<App>, Contradiction> {
        // 仮置き中も通常の手筋を最後まで使う。
        let mut bands = Bands::default();
        for id in ORDER {
            let mut first = None;
            self.look(s, id, &mut pass, &mut bands, &mut |app| {
                first = Some(app);
                true
            })?;
            if first.is_some() {
                return Ok(first);
            }
        }
        Ok(None)
    }

    // 1 回の適用で全部決まる必要がある。候補が見つかる前に矛盾したら不成立。
    fn gives(&self, s: &[i8], step: &App, cells: &[Mark]) -> bool {
        let mut found = false;
        let _ = self.look(
            s,
            step.id,
            &mut Pass::Replay(&step.details),
            &mut Bands::default(),
            &mut |app| {
                found = app.covers(cells);
                found
            },
        );
        found
    }

    fn trial(
        &self,
        s: &[i8],
        base: &Base,
        budget: &mut Budget,
        timed_out: &mut bool,
    ) -> Option<App> {
        let mut best = None;
        let mut limit = 400;
        let mut copy = s.to_vec();
        let mut path = Vec::new();
        for v in [STAR, CROSS] {
            for (i, &mark) in s.iter().enumerate() {
                if mark != OPEN {
                    continue;
                }
                if budget.exhausted() {
                    *timed_out = true;
                    return best;
                }
                copy.copy_from_slice(s);
                path.clear();
                let mut steps = 0;
                let mut result = self.write(&mut copy, &[(i, v)]);
                while result.is_ok() && steps < limit {
                    if budget.exhausted() {
                        *timed_out = true;
                        return best;
                    }
                    budget.work = budget.work.saturating_add(1);
                    result = match self.easiest(&copy, Pass::Assume(s, base)) {
                        Ok(Some(next)) => {
                            let written = self.write(&mut copy, &next.found);
                            if self.explain {
                                // 印を書いた時点で矛盾する場合は、その最後の手も示す。
                                path.push(Step {
                                    technique: next.id,
                                    found: next.found,
                                });
                            }
                            written
                        }
                        Ok(None) => break,
                        Err(e) => Err(e),
                    };
                    if result.is_ok() {
                        steps += 1;
                    }
                }
                if let Err(Contradiction(reason)) = result {
                    if best.is_some() && steps >= limit {
                        continue;
                    }
                    limit = steps;
                    best = Some(App {
                        id: Trial,
                        found: vec![(i, 1 - v)],
                        details: Details {
                            focus: vec![i],
                            assumed: Some(v),
                            explanation: reason.map(|contradiction| {
                                Box::new(Explanation::Trial {
                                    steps: std::mem::take(&mut path),
                                    contradiction,
                                })
                            }),
                            ..Details::default()
                        },
                    });
                    if limit == 0 {
                        return best;
                    }
                }
            }
        }
        best
    }

    fn search(
        &self,
        start: Vec<i8>,
        budget: &mut Budget,
        cache: &mut Option<Path>,
    ) -> Result<Option<Reply>, Contradiction> {
        let mut previous = cache.take();
        let mut timed_out = false;
        let mut s = start.to_vec();
        let mut steps = Vec::new();
        let target = loop {
            // 一手の一部だけ書いた場合や、first_move が途中の手を返した場合も、
            // そこから普通に探索して前回の手順に合流できたら残りを使う。
            if let Some(path) = &mut previous {
                if path.advance(&s)
                    && (path.steps.last().unwrap().id != Trial || budget.can_start())
                {
                    steps.append(&mut path.steps);
                    break path.target;
                }
            }
            let mut base = Base::default();
            let next = match self.easiest(&s, Pass::Search(&mut base))? {
                Some(app) => app,
                None if budget.can_start() => match self.trial(&s, &base, budget, &mut timed_out) {
                    Some(app) => app,
                    None => return Ok(None),
                },
                None => return Ok(None),
            };
            self.write(&mut s, &next.found)?;
            let found = next.target();
            steps.push(next);
            if let Some(mark) = found {
                break mark;
            }
        };
        let hint = self.first_move(&start, &steps, target)?;
        // 時間切れで返した暫定の仮置きは、最後まで調べたときと異なる場合がある。
        if !timed_out {
            *cache = Some(Path {
                start,
                steps,
                target,
            });
        }
        Ok(Some(hint))
    }

    fn first_move(
        &self,
        start: &[i8],
        steps: &[App],
        target: Mark,
    ) -> Result<Reply, Contradiction> {
        // 各マスに書くのは一度だけ。手順番号と印を確定順で保持する。
        let by: Vec<_> = steps
            .iter()
            .enumerate()
            .flat_map(|(k, app)| app.found.iter().map(move |&mark| (k, mark)))
            .collect();
        let mut wanted = vec![Vec::new(); steps.len()];
        let mut first = steps.len() - 1;
        wanted[first].push(target);
        let mut s = start.to_vec();
        for k in (0..steps.len()).rev() {
            if first == 0 {
                break;
            }
            if wanted[k].is_empty() {
                continue;
            }
            if steps[k].id == Trial {
                // 仮置きにはそれ以前の印をすべて使う。先頭の手が必ず要る。
                first = 0;
                break;
            }
            let prior = &by[..by.partition_point(|&(at, _)| at < k)];
            s.copy_from_slice(start);
            for &(_, (i, v)) in prior {
                s[i] = v;
            }
            // 逆順に 1 マスずつ外す。外すと手筋が成立しなくなるものだけを戻す。
            for &(_, (i, v)) in prior.iter().rev() {
                s[i] = OPEN;
                if !self.gives(&s, &steps[k], &wanted[k]) {
                    s[i] = v;
                }
            }
            for &(at, mark) in prior {
                if s[mark.0] != OPEN && !wanted[at].contains(&mark) {
                    first = first.min(at);
                    wanted[at].push(mark);
                }
            }
        }

        // 目標までに囲み以降の手が要るときは、その前に
        // やさしい手筋で決まる印（× を含む）があれば先に出す。
        if first != 0 && steps[first].id >= Enclose && steps[0].id < Enclose {
            first = 0;
        }
        let step = &steps[first];
        let mut same: Option<App> = None;
        if first != 0 {
            // 候補を最後まで列挙する。後半で矛盾した場合も伝える。
            self.look(
                start,
                step.id,
                &mut Pass::Replay(&step.details),
                &mut Bands::default(),
                &mut |app| {
                    if app.covers(&wanted[first])
                        && same.as_ref().is_none_or(|prev| {
                            prev.details.focus != step.details.focus
                                && app.details.focus == step.details.focus
                        })
                    {
                        same = Some(app);
                    }
                    false
                },
            )?;
        }
        let mut app = same.unwrap_or_else(|| step.clone());
        // 元の盤でやり直すと、より前のやさしい手で決まる印も一緒に出ることがある。
        // 各マスはそれを出せる最初の手に任せ、この手の結論からは外す。
        let earlier = &by[..by.partition_point(|&(at, _)| at < first)];
        let joint = matches!(app.id, Enclose | Bounds | Overlap);
        app.found.retain(|&(i, v)| {
            start[i] == OPEN
                && (!joint
                    || wanted[first].contains(&(i, v))
                    || !earlier.iter().any(|&(_, (j, _))| j == i))
        });
        // 先読み・仮置き・再検査の候補には付けない。保存した手順の写しだけを直す。
        match app.id {
            Enclose | Remainder | Bounds => {
                self.explain_placements(start, app.id, &app.found, &mut app.details)
            }
            Count | Reserve => self.explain_count(start, &mut app.details),
            Overlap => self.explain_overlap(start, &mut app.details),
            _ => {}
        }
        Ok(Reply::hint(Some(app.id), app.found, app.details))
    }
}

#[cfg(test)]
fn star_hint(
    p: &Puzzle,
    shade: &[Option<i8>],
    answer: Option<&[Option<i8>]>,
    budget: Option<f64>,
    explain: bool,
) -> Reply {
    hint_with(
        p,
        shade,
        answer,
        Limit::Millis(budget.unwrap_or(10000.0)),
        explain,
    )
    .reply
}

pub(super) fn hint_with(
    p: &Puzzle,
    shade: &[Option<i8>],
    answer: Option<&[Option<i8>]>,
    limit: Limit,
    explain: bool,
) -> HintResult {
    let mut budget = Budget {
        limit,
        work: 0,
        deadline: 0.0,
    };
    let reply = run_hint(p, shade, answer, &mut budget, explain);
    HintResult {
        reply,
        work: budget.work,
    }
}

fn run_hint(
    p: &Puzzle,
    shade: &[Option<i8>],
    answer: Option<&[Option<i8>]>,
    budget: &mut Budget,
    explain: bool,
) -> Reply {
    let (mut b, mut path) = match PREVIOUS.take() {
        Some(saved)
            if saved.puzzle == *p
                && saved.limit == budget.limit
                && saved.board.explain == explain =>
        {
            (saved.board, Some(saved.path))
        }
        _ => (Board::setup(p), None),
    };
    b.explain = explain;
    *budget = Budget::new(budget.limit);
    let start: Vec<_> = shade
        .iter()
        .map(|&v| match v {
            Some(STAR) => STAR,
            Some(CROSS) => CROSS,
            _ => OPEN,
        })
        .collect();
    let mut missing = None;
    if let Some(answer) = answer {
        let wrong: Vec<_> = start
            .iter()
            .enumerate()
            .filter(|&(i, &v)| v != OPEN && (v == STAR) != (answer.get(i) == Some(&Some(STAR))))
            .map(|(i, _)| i)
            .collect();
        if !wrong.is_empty() {
            return Reply::Wrong { wrong };
        }
        missing = answer
            .iter()
            .enumerate()
            .position(|(i, &v)| v == Some(STAR) && start.get(i) != Some(&STAR));
        if missing.is_none() {
            return Reply::Done { done: true };
        }
    } else if !start.contains(&OPEN) {
        return Reply::Done { done: true };
    }

    if let Ok(Some(hint)) = b.search(start, budget, &mut path) {
        if let Some(path) = path {
            PREVIOUS.set(Some(Saved {
                puzzle: p.clone(),
                board: b,
                limit: budget.limit,
                path,
            }));
        }
        return hint;
    }
    match missing {
        Some(i) => Reply::hint(None, vec![(i, STAR)], Details::default()),
        None => Reply::Done { done: true },
    }
}

#[cfg(test)]
mod tests;
