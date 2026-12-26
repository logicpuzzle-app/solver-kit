// 囲んで考える。手順をさかのぼるときも、囲みと置き方はその時点の盤から作り直す。
mod joint;
mod minimal;
mod narrow;
mod split;
mod why;

pub(super) use why::{UnitAt, Why};

use super::bands::{Bands, Room, Strip, Tally};
use super::board::stars;
use super::search::Pass;
use super::{
    App, Board, Cell, Context, Contradiction, Details, Emit, Mark, Reason, Scan, Technique, Unit,
    CROSS, OPEN, STAR, WAY_LIMIT,
};
use serde::Serialize;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use Technique::*;

const MAX_PAIRS: usize = 256;

fn small_enough(len: usize, count: usize) -> bool {
    count <= 3 || (count == 4 && len <= 16)
}

#[derive(Clone, Serialize)]
struct Enclosure {
    cells: Vec<Cell>,
    count: usize,
    from: Technique,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(super) struct Source {
    #[serde(flatten)]
    strip: Option<Strip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    whole: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    span: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outside: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<Unit>,
    // 図の rooms は別の囲みや単位のマスを指すこともある。説明には囲みごとの部屋番号を使う。
    #[serde(rename = "roomIds", skip_serializing_if = "Vec::is_empty")]
    room_ids: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tally: Vec<Tally>,
}

// enclose の使い方。split は独立した手筋ではない。
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Usage {
    Full,
    Last,
    Placements,
    Split,
}

#[derive(Clone, Serialize)]
pub(super) struct Enclosed {
    enclosures: Vec<Enclosure>,
    #[serde(rename = "use")]
    usage: Usage,
    sources: Vec<Source>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    joint: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    split: Vec<split::Share>,
    // マスが同じ行と部屋も区別する。
    #[serde(skip)]
    focus_unit: Option<usize>,
}

// 行・列・部屋をこの順の通し番号で扱う。説明用の focus と rooms は採用時にだけ広げる。
enum Origin {
    Unit(usize),
    OneOf(usize),
    Tiling(Strip),
    Remainder {
        strip: Strip,
        rooms: Vec<usize>,
        reverse: bool,
    },
    Bound {
        strip: Strip,
        room: usize,
        outside: bool,
        filled: Option<(Vec<Cell>, usize)>,
    },
}

// 一覧では候補にした空きマスと残数をそのまま返す。差の出所は A と B の順（B − A）。
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(super) enum TraceGroup {
    Single {
        cells: Vec<Cell>,
        count: isize,
        from: Technique,
        source: Source,
    },
    Difference {
        cells: Vec<Cell>,
        count: isize,
        from: &'static str,
        source: Box<[TraceGroup; 2]>,
    },
}

impl Origin {
    fn source(&self, b: &Board) -> (Technique, Source) {
        let mut source = Source::default();
        let from = match self {
            Origin::Unit(i) | Origin::OneOf(i) => {
                source.unit = Some(b.units().nth(*i).unwrap().0);
                Placements
            }
            Origin::Tiling(strip) => {
                source.strip = Some(*strip);
                Tiling
            }
            Origin::Remainder {
                strip,
                rooms,
                reverse,
            } => {
                source.strip = Some(*strip);
                if *reverse {
                    source.span = Some(rooms.len());
                } else {
                    source.whole = Some(rooms.len());
                }
                Remainder
            }
            Origin::Bound { strip, outside, .. } => {
                source.strip = Some(*strip);
                source.outside = Some(*outside);
                if strip.size == 1 {
                    Reserve
                } else {
                    Count
                }
            }
        };
        (from, source)
    }

    fn trace(&self, b: &Board, cells: &[Cell], count: isize) -> TraceGroup {
        let (from, source) = self.source(b);
        TraceGroup::Single {
            cells: cells.to_vec(),
            count,
            from,
            source,
        }
    }
}

struct Group {
    cells: Vec<Cell>,
    count: usize,
    origin: Origin,
    // 同じ囲みが複数の組で使われる。ways は count 個ずつの並び。
    ways: OnceCell<Rc<Vec<Cell>>>,
    // 単独で印が決まらないと証明できたときだけ、分割まで列挙を遅らせる。
    deferred: bool,
    // 仮置きの前と同じ囲みか。分割中に下限が変わった場合も false に戻す。
    unchanged: bool,
    // 分割で課した下限を (行・列・部屋の別, 単位の通し番号, 個数) で保存。
    lower: Vec<(usize, usize, usize)>,
    masks: OnceCell<Rc<Vec<joint::Masks>>>,
}

impl Group {
    fn new(cells: Vec<Cell>, count: usize, origin: Origin) -> Self {
        Self {
            cells,
            count,
            origin,
            ways: OnceCell::new(),
            deferred: false,
            unchanged: false,
            lower: Vec::new(),
            masks: OnceCell::new(),
        }
    }

    fn unit(&self) -> Option<usize> {
        match self.origin {
            Origin::Unit(i) => Some(i),
            _ => None,
        }
    }

    fn focus(&self, b: &Board) -> (Vec<Cell>, Option<usize>) {
        match self.origin {
            Origin::Unit(i) | Origin::OneOf(i) => (b.units().nth(i).unwrap().1.to_vec(), Some(i)),
            Origin::Tiling(strip)
            | Origin::Remainder { strip, .. }
            | Origin::Bound { strip, .. } => (strip.focus(b), None),
        }
    }

    fn rooms(&self, b: &Board) -> Vec<Cell> {
        match &self.origin {
            Origin::Remainder { rooms, .. } => rooms
                .iter()
                .flat_map(|&r| b.areas[r].iter().copied())
                .collect(),
            Origin::Bound { room, .. } => b.areas[*room].clone(),
            _ => Vec::new(),
        }
    }

    fn shown(&self, b: &Board) -> (Enclosure, Source) {
        let (from, source) = self.origin.source(b);
        // 数がそろった囲みだけは、既に置いた ★ も含めて見せる。
        let (cells, count) = match &self.origin {
            Origin::Bound {
                filled: Some((part, n)),
                ..
            } => (part.clone(), *n),
            _ => (self.cells.clone(), self.count),
        };
        (Enclosure { cells, count, from }, source)
    }

    fn trace(&self, b: &Board) -> TraceGroup {
        self.origin.trace(b, &self.cells, self.count as isize)
    }

    fn context(&self, b: &Board, reason: Reason, cells: &[Cell], other: Option<&Group>) -> Context {
        let mut ctx = Context::new(reason, cells.to_vec());
        ctx.enclosures.push(self.trace(b));
        if let Some(u) = other {
            ctx.unit = Some(
                u.unit()
                    .map_or(Unit::Enclosure, |i| b.units().nth(i).unwrap().0),
            );
            ctx.enclosures.push(u.trace(b));
        }
        ctx
    }

    fn describe(&self, b: &Board, other: Option<&Group>, usage: Usage) -> Enclosed {
        let (enclosures, sources) = std::iter::once(self)
            .chain(other.filter(|u| u.unit().is_none()))
            .map(|group| group.shown(b))
            .unzip();
        Enclosed {
            enclosures,
            usage,
            sources,
            joint: false,
            split: Vec::new(),
            focus_unit: None,
        }
    }
}

// 仮置き直前には、単独・組み合わせとも印を決められなかった。
// マスが同じでも、交わる行・列・部屋の残数が変われば置き方から調べ直す。
#[derive(Default)]
pub(super) struct Base {
    units: Vec<Group>,
    groups: BTreeMap<Vec<Cell>, Group>,
}

impl Base {
    fn previous(&self, g: &Group) -> Option<&Group> {
        match g.unit() {
            Some(i) => self.units.get(i).filter(|u| u.cells == g.cells),
            None => self.groups.get(&g.cells),
        }
    }

    fn unchanged(&self, limits: &Limits, g: &Group) -> bool {
        self.previous(g).is_some_and(|old| old.count == g.count)
            && g.cells.iter().all(|&i| {
                limits.through[i]
                    .iter()
                    .all(|&u| self.units[u].count == limits.units[u].count)
            })
    }
}

struct Replay<'a> {
    step: &'a Enclosed,
    unit: Option<Unit>,
    wanted: Vec<Vec<Cell>>,
}

impl<'a> Replay<'a> {
    fn new(s: &[i8], details: &'a Details) -> Self {
        let step = details.enclosed.as_deref().unwrap();
        let wanted = step
            .enclosures
            .iter()
            .map(|e| e.cells.iter().copied().filter(|&i| s[i] != STAR).collect())
            .collect();
        Self {
            step,
            unit: details.unit,
            wanted,
        }
    }

    fn matches(&self, u: &Group) -> bool {
        match u.unit() {
            Some(i) => self.step.focus_unit == Some(i),
            None => self.wanted.get(1) == Some(&u.cells),
        }
    }
}

// 同じ範囲なら先に見つけた作り方を使う。差もこの表で重複を除く。
#[derive(Default)]
struct Seen {
    counts: BTreeMap<Vec<Cell>, usize>,
    // 同じ範囲で数が異なるとき、先に見つけた作り方も示す。
    sources: BTreeMap<Vec<Cell>, TraceGroup>,
}

impl Seen {
    fn insert(
        &mut self,
        b: &Board,
        cells: &[Cell],
        count: usize,
        trace: impl FnOnce() -> TraceGroup,
    ) -> Result<bool, Contradiction> {
        if let Some(&previous) = self.counts.get(cells) {
            if previous != count {
                return Err(b.contradiction(|| Context {
                    enclosures: vec![self.sources.remove(cells).unwrap(), trace()],
                    ..Context::new(
                        Reason::EnclosureMismatch { previous, count },
                        cells.to_vec(),
                    )
                }));
            }
            return Ok(false);
        }
        self.counts.insert(cells.to_vec(), count);
        if b.explain {
            self.sources.insert(cells.to_vec(), trace());
        }
        Ok(!cells.is_empty())
    }
}

impl Board {
    // 束から丸ごと入った部屋を引く余りと、逆に掛かる部屋の合計から束を引く余り。
    // 大きな束では、先に残りの星の数だけを調べてマスの列挙を省く。
    fn remainder_enclosures(
        &self,
        s: &[i8],
        available: &[bool],
        strip: Strip,
        parts: &[Room],
        add: &mut impl FnMut(Vec<Cell>, isize, Origin) -> Scan,
    ) -> Scan {
        let active = parts
            .iter()
            .enumerate()
            .filter(|(_, part)| !part.inside().is_empty());
        let mut need = (strip.size * self.k) as isize;
        let mut left = -need;
        let mut whole = 0;
        for (_, part) in active.clone() {
            left += self.k as isize;
            if part.whole() {
                whole += 1;
                need -= self.k as isize;
            } else {
                need -= part.inside_stars as isize;
                left -= part.outside_stars as isize;
            }
        }
        if need <= 4 && (whole > 0 || strip.size > 1) {
            let mut cells = Vec::new();
            let mut rooms = Vec::with_capacity(whole);
            for (r, part) in active.clone() {
                if part.whole() {
                    rooms.push(r);
                } else {
                    cells.extend(part.inside().iter().copied().filter(|&i| available[i]));
                }
            }
            if small_enough(cells.len(), need.max(0) as usize) {
                add(
                    cells,
                    need,
                    Origin::Remainder {
                        strip,
                        rooms,
                        reverse: false,
                    },
                )?;
            }
        }
        if left <= 4 {
            let mut cells = Vec::new();
            let mut rooms = Vec::new();
            for (r, part) in active {
                rooms.push(r);
                cells.extend(part.outside().filter(|&i| s[i] == OPEN));
            }
            if !cells.is_empty() && small_enough(cells.len(), left.max(0) as usize) {
                add(
                    cells,
                    left,
                    Origin::Remainder {
                        strip,
                        rooms,
                        reverse: true,
                    },
                )?;
            }
        }
        Ok(())
    }

    fn enclosures(
        &self,
        s: &[i8],
        units: &[Group],
        replay: Option<&Replay>,
        seen: &mut Seen,
        bands: &mut Bands,
    ) -> Result<Vec<Group>, Contradiction> {
        let uses = |id| replay.is_none_or(|r| r.step.enclosures.iter().any(|e| e.from == id));
        let mut groups = Vec::new();
        // 再検査の対象を絞ってから、星の数が負になるなどの矛盾を調べる。
        let mut add = |mut cells: Vec<Cell>, count: isize, origin: Origin| -> Scan {
            cells.sort_unstable();
            if replay.is_some_and(|r| !r.wanted.contains(&cells)) {
                return Ok(());
            }
            if count < 0 || count > cells.len() as isize {
                return Err(self.contradiction(|| Context {
                    enclosures: vec![origin.trace(self, &cells, count)],
                    ..Context::new(Reason::EnclosureCount { count }, cells)
                }));
            }
            if seen.insert(self, &cells, count as usize, || {
                origin.trace(self, &cells, count)
            })? {
                groups.push(Group::new(cells, count as usize, origin));
            }
            Ok(())
        };

        if uses(Tiling) {
            for (dir, lines) in self.lines() {
                for (at, pair) in lines.windows(2).enumerate() {
                    let strip = Strip { dir, at, size: 2 };
                    self.covers(s, pair, dir, |cover| {
                        for range in cover {
                            add(
                                Self::open_block(s, pair, range.clone()),
                                1,
                                Origin::Tiling(strip),
                            )?;
                        }
                        Ok(())
                    })?;
                }
            }
        }

        let available = uses(Remainder).then(|| {
            self.near
                .iter()
                .enumerate()
                .map(|(i, near)| s[i] == OPEN && !near.iter().any(|&j| s[j] == STAR))
                .collect::<Vec<_>>()
        });
        let rooms = &units[self.rows.len() + self.cols.len()..];
        for (dir, lines) in self.lines() {
            if replay.is_some_and(|r| {
                !r.step
                    .sources
                    .iter()
                    .any(|src| src.strip.is_some_and(|strip| strip.dir == dir))
            }) {
                continue;
            }
            let ranges = bands.get(self, s, dir, lines);
            for strip in Strip::all(dir, lines.len()) {
                if replay
                    .is_some_and(|r| !r.step.sources.iter().any(|src| src.strip == Some(strip)))
                {
                    continue;
                }
                ranges.split(strip);
                if let Some(available) = &available {
                    self.remainder_enclosures(s, available, strip, &ranges.rooms, &mut add)?;
                }
                if !uses(if strip.size == 1 { Reserve } else { Count }) {
                    continue;
                }
                for (room, part, least) in ranges.fixed_rooms(self, s, strip)? {
                    for (outside, n, placed) in [
                        (false, least, part.inside_stars),
                        (true, self.k - least, part.outside_stars),
                    ] {
                        let cells: Vec<_> = if outside {
                            part.outside().filter(|&i| s[i] == OPEN).collect()
                        } else {
                            part.inside()
                                .iter()
                                .copied()
                                .filter(|&i| s[i] == OPEN)
                                .collect()
                        };
                        if cells.len() == rooms[room].cells.len() {
                            continue;
                        }
                        let count = n as isize - placed as isize;
                        let filled = (count == 0 && n > 0).then(|| {
                            let mut side = if outside {
                                part.outside().collect()
                            } else {
                                part.inside().to_vec()
                            };
                            side.sort_unstable();
                            (side, n)
                        });
                        add(
                            cells,
                            count,
                            Origin::Bound {
                                strip,
                                room,
                                outside,
                                filled,
                            },
                        )?;
                    }
                }
            }
        }

        if uses(Placements) {
            let mut ways = Vec::new();
            for (i, u) in units.iter().enumerate() {
                if u.count <= 1 {
                    continue;
                }
                // 2 星で常に 1 星ずつ入るなら、成分の中にも外にも隣り合わない
                // 2 マスはない。したがって内外とも最大 4 マス。
                if u.count == 2 && u.cells.len() > 8 {
                    continue;
                }
                if self.list_ways(&u.cells, u.count, WAY_LIMIT, |_, _| true, &mut ways) {
                    continue;
                }
                if ways.is_empty() {
                    return Err(self.contradiction(|| {
                        let (kind, unit) = self.units().nth(i).unwrap();
                        Context::unit(Reason::UnitNoWay { count: u.count }, unit, kind)
                    }));
                }
                for cells in self.one_of(u.cells.clone(), u.count, &ways) {
                    add(cells, 1, Origin::OneOf(i))?;
                }
            }
        }
        Ok(groups)
    }
}

// through[i] はマス i が属する行・列・部屋。置いた星を引いた残りの数を超えないようにする。
struct Limits<'a> {
    b: &'a Board,
    units: &'a [Group],
    through: &'a [[usize; 3]],
    one: bool,
}

impl<'a> Limits<'a> {
    fn new(b: &'a Board, units: &'a [Group]) -> Self {
        Self {
            b,
            units,
            through: &b.through,
            one: b.k == 1 && units.iter().all(|u| u.count == 1 || u.cells.is_empty()),
        }
    }

    fn fits(&self, chosen: &[Cell], i: Cell) -> bool {
        if self.one {
            // 1 星で未定マスの属する単位に空きがあるなら、所属の重複だけを調べる。
            let [y, x, r] = self.through[i];
            return chosen.iter().all(|&j| {
                let [a, b, c] = self.through[j];
                y != a && x != b && r != c
            });
        }
        self.through[i].iter().enumerate().all(|(k, &u)| {
            let left = self.units[u].count;
            left > chosen.len()
                || chosen.iter().filter(|&&j| self.through[j][k] == u).count() < left
        })
    }

    fn choices(&self, cells: &[Cell], count: usize, limit: usize) -> Vec<Cell> {
        if self.one && count == 1 {
            return cells[..cells.len().min(limit + 1)].to_vec();
        }
        let mut ways = Vec::new();
        self.b.list_ways(
            cells,
            count,
            limit,
            |chosen, i| self.fits(chosen, i),
            &mut ways,
        );
        ways
    }

    // WAY_LIMIT を超えたときは、組み合わせで改めて MAX_PAIRS まで列挙する。
    fn single(
        &self,
        cells: &[Cell],
        count: usize,
        e: &Group,
        u: Option<&Group>,
    ) -> Result<Option<Vec<Cell>>, Contradiction> {
        if count == 0 || count == cells.len() {
            return Ok(Some(Vec::new()));
        }
        if !small_enough(cells.len(), count) {
            return Ok(None);
        }
        let ways = self.choices(cells, count, WAY_LIMIT);
        if ways.is_empty() {
            return Err(self
                .b
                .contradiction(|| e.context(self.b, Reason::EnclosureNoWay { count }, cells, u)));
        }
        Ok((ways.len() / count <= WAY_LIMIT).then_some(ways))
    }

    // 囲み単独と差、2 か所の組み合わせを別々に安定ソートする。同点なら発見順。
    fn try_candidates(
        &self,
        s: &[i8],
        mut candidates: Vec<Candidate>,
        emit: &mut Emit,
    ) -> Result<bool, Contradiction> {
        candidates.sort_by_key(|c| c.cost);
        let mut used = vec![0; s.len()];
        let mut joint = joint::Joint::new(s.len());
        for candidate in candidates {
            if let Some(app) = candidate.apply(self, s, &mut used, &mut joint)? {
                if emit(app) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

enum Mode {
    Direct,
    Difference { cells: Vec<Cell>, ways: Vec<Cell> },
    Joint,
}

struct Candidate<'a> {
    e: &'a Group,
    u: Option<&'a Group>,
    count: usize,
    cost: usize,
    mode: Mode,
}

impl Candidate<'_> {
    fn app(&self, b: &Board, usage: Usage, found: Vec<Mark>) -> App {
        let joint = matches!(self.mode, Mode::Joint);
        let (focus, focus_unit) = match self.u {
            None => self.e.focus(b),
            Some(u) if u.unit().is_some() || joint => u.focus(b),
            Some(u) => (u.cells.clone(), None),
        };
        let rooms = if self.u.is_some() {
            self.e.focus(b).0
        } else {
            self.e.rooms(b)
        };
        let unit = self.u.map(|u| {
            u.unit()
                .map_or(Unit::Enclosure, |i| b.units().nth(i).unwrap().0)
        });
        App {
            id: Enclose,
            found,
            details: Details {
                focus,
                rooms,
                unit,
                need: Some(self.count),
                enclosed: Some(Box::new(Enclosed {
                    joint,
                    focus_unit,
                    ..self.e.describe(b, self.u, usage)
                })),
                ..Details::default()
            },
        }
    }

    fn apply(
        &self,
        limits: &Limits,
        s: &[i8],
        used: &mut [usize],
        joint: &mut joint::Joint,
    ) -> Result<Option<App>, Contradiction> {
        let found = if matches!(self.mode, Mode::Joint) {
            joint.marks(limits, s, self.e, self.u.unwrap())?
        } else {
            let (cells, ways) = match &self.mode {
                Mode::Direct => (&self.e.cells, self.e.ways.get().map(Rc::as_ref)),
                Mode::Difference { cells, ways } => (cells, Some(ways)),
                Mode::Joint => unreachable!(),
            };
            if self.cost == 0 {
                let (usage, value) = if self.count == 0 {
                    (Usage::Full, CROSS)
                } else {
                    (Usage::Last, STAR)
                };
                let found = cells.iter().map(|&i| (i, value)).collect();
                return Ok(Some(self.app(limits.b, usage, found)));
            }
            limits
                .b
                .forced(s, cells, self.count, ways.unwrap(), used)
                .expect("single rejects empty placements")
        };
        Ok((!found.is_empty()).then(|| self.app(limits.b, Usage::Placements, found)))
    }
}

impl Board {
    fn open_units(&self, s: &[i8]) -> Vec<Group> {
        self.units()
            .enumerate()
            .map(|(i, (_, focus))| {
                let cells = focus.iter().copied().filter(|&j| s[j] == OPEN).collect();
                Group::new(
                    cells,
                    self.k.saturating_sub(stars(s, focus)),
                    Origin::Unit(i),
                )
            })
            .collect()
    }

    pub fn enclose(&self, s: &[i8], pass: &mut Pass, bands: &mut Bands, emit: &mut Emit) -> Scan {
        let units = self.open_units(s);
        let base = match pass {
            Pass::Assume(_, base) => Some(&base.enclosures),
            _ => None,
        };
        let replay = match pass {
            Pass::Replay(d) => Some(Replay::new(s, d)),
            _ => None,
        };
        let replay = replay.as_ref();
        let matches = |u: &Group| replay.is_none_or(|r| r.matches(u));
        let limits = Limits::new(self, &units);
        let mut seen = Seen::default();
        let mut enclosures = self.enclosures(s, &units, replay, &mut seen, bands)?;
        let mut candidates = Vec::new();

        // 囲み単独の置き方は、あとで 2 か所を合わせるときにも使う。
        if replay.is_none_or(|r| r.unit.is_none() || r.step.joint) {
            for e in &mut enclosures {
                e.unchanged = small_enough(e.cells.len(), e.count)
                    && base.is_some_and(|b| b.unchanged(&limits, e));
                e.deferred = e.unchanged
                    || self.no_forced(&e.cells, e.count, |chosen, i| limits.fits(chosen, i));
            }
            for e in enclosures.iter().filter(|e| !e.deferred) {
                let count = e.count;
                let Some(ways) = limits.single(&e.cells, count, e, None)? else {
                    continue;
                };
                let cost = ways.len() / count.max(1);
                if cost != 0 {
                    e.ways.set(Rc::new(ways)).unwrap();
                }
                candidates.push(Candidate {
                    e,
                    u: None,
                    count,
                    cost,
                    mode: Mode::Direct,
                });
            }
        }

        // 差は行・列・部屋、次に囲みの順。引いた結果をさらに別の囲みからは引かない。
        if replay.is_none_or(|r| r.unit.is_some() && !r.step.joint && r.step.usage != Usage::Split)
        {
            let groups = enclosures.iter().filter(|e| e.count > 0);
            let mut inside = vec![false; s.len()];
            for u in units.iter().chain(groups.clone()) {
                if !matches(u) || u.cells.is_empty() {
                    continue;
                }
                inside.fill(false);
                for &i in &u.cells {
                    inside[i] = true;
                }
                for e in groups.clone() {
                    if e.cells.len() >= u.cells.len()
                        || e.cells[0] < u.cells[0]
                        || e.cells.last() > u.cells.last()
                        || !e.cells.iter().all(|&i| inside[i])
                    {
                        continue;
                    }
                    // 両方とも昇順で e ⊂ u なので、差も一度の走査で順序を保てる。
                    let mut remove = e.cells.iter().copied().peekable();
                    let cells: Vec<_> = u
                        .cells
                        .iter()
                        .copied()
                        .filter(|i| remove.next_if_eq(i).is_none())
                        .collect();
                    let count = u.count as isize - e.count as isize;
                    if count < 0 || count > cells.len() as isize {
                        return Err(self.contradiction(|| {
                            e.context(self, Reason::EnclosureCount { count }, &cells, Some(u))
                        }));
                    }
                    let count = count as usize;
                    // 差は split に使わないので、印が決まらなければ列挙は不要。
                    if !seen.insert(self, &cells, count, || TraceGroup::Difference {
                        cells: cells.clone(),
                        count: count as isize,
                        from: "difference",
                        source: Box::new([e.trace(self), u.trace(self)]),
                    })? || (e.unchanged && u.unchanged)
                        || self.no_forced(&cells, count, |chosen, i| limits.fits(chosen, i))
                    {
                        continue;
                    }
                    let Some(ways) = limits.single(&cells, count, e, Some(u))? else {
                        continue;
                    };
                    candidates.push(Candidate {
                        e,
                        u: Some(u),
                        count,
                        cost: ways.len() / count.max(1),
                        mode: Mode::Difference { cells, ways },
                    });
                }
            }
        }

        if replay.is_none_or(|r| !r.step.joint) && limits.try_candidates(s, candidates, emit)? {
            return Ok(());
        }
        if replay.is_some_and(|r| r.step.usage != Usage::Split && !r.step.joint) {
            return Ok(());
        }

        // 組み合わせの再検査でも、分割の下限で置き方を絞ってから組の数を比べる。
        enclosures.retain(|e| e.count > 0);
        if limits.splits(&mut enclosures, replay, base, emit)?
            || replay.is_some_and(|r| !r.step.joint)
        {
            return Ok(());
        }

        if !limits.joints(s, &enclosures, replay, base, emit)? {
            if let Pass::Search(save) = pass {
                save.enclosures.units = units;
                save.enclosures.groups = enclosures
                    .into_iter()
                    .map(|e| (e.cells.clone(), e))
                    .collect();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn impossible_enclosure_keeps_its_source_only_when_explaining() {
        let p = serde_json::from_value(json!({"h": 3, "w": 3, "clusterSize": 2})).unwrap();
        let mut b = Board::setup(&p);
        let strip = Strip {
            dir: Unit::Row,
            at: 0,
            size: 2,
        };
        let e = Group::new(
            vec![0, 1, 3],
            2,
            Origin::Remainder {
                strip,
                rooms: vec![0],
                reverse: false,
            },
        );
        let units = b.open_units(&[OPEN; 9]);
        let failure = |b: &Board| {
            Limits::new(b, &units)
                .single(&e.cells, e.count, &e, None)
                .unwrap_err()
                .0
        };
        assert!(failure(&b).is_none());
        b.explain = true;
        assert_eq!(
            serde_json::to_value(failure(&b).unwrap()).unwrap(),
            json!({
                "kind": "enclosureNoWay", "count": 2, "cells": [0, 1, 3],
                "enclosures": [{"cells":[0,1,3], "count":2, "from":"remainder",
                    "source":{"dir":"row", "at":0, "size":2, "whole":1}}]
            })
        );
    }

    #[test]
    fn conflicting_counts_show_both_origins() {
        let p = serde_json::from_value(json!({"h": 3, "w": 3})).unwrap();
        let mut b = Board::setup(&p);
        b.explain = true;
        let mut seen = Seen::default();
        let cells = [0, 1];
        let origin = Origin::Tiling(Strip {
            dir: Unit::Col,
            at: 0,
            size: 2,
        });
        assert!(seen
            .insert(&b, &cells, 1, || origin.trace(&b, &cells, 1))
            .unwrap());
        assert!(!seen.insert(&b, &cells, 1, || unreachable!()).unwrap());
        let other = Origin::Bound {
            strip: Strip {
                dir: Unit::Row,
                at: 0,
                size: 1,
            },
            room: 0,
            outside: false,
            filled: None,
        };
        let err = seen
            .insert(&b, &cells, 0, || other.trace(&b, &cells, 0))
            .unwrap_err();
        let ctx = serde_json::to_value(err.0.unwrap()).unwrap();
        assert_eq!(ctx["kind"], "enclosureMismatch");
        assert_eq!(ctx["previous"], 1);
        assert_eq!(ctx["count"], 0);
        assert_eq!(ctx["enclosures"][0]["from"], "tiling");
        assert_eq!(ctx["enclosures"][1]["from"], "reserve");
        assert_eq!(ctx["enclosures"][1]["source"]["outside"], false);
    }
}
