use super::explain::Label;
use super::{
    App, Board, Cell, Context, Contradiction, Details, Emit, Explanation, Mark, Reason, Scan,
    Technique, Unit, Whole, CROSS, OPEN, STAR,
};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(super) struct Strip {
    pub dir: Unit,
    pub at: usize,
    pub size: usize,
}

impl Strip {
    pub fn all(dir: Unit, len: usize) -> impl Iterator<Item = Self> {
        (1..len).flat_map(move |size| (0..=len - size).map(move |at| Self { dir, at, size }))
    }

    fn lines(self, b: &Board) -> &[Vec<Cell>] {
        if self.dir == Unit::Row {
            &b.rows
        } else {
            &b.cols
        }
    }

    pub fn focus(self, b: &Board) -> Vec<Cell> {
        self.lines(b)[self.at..self.at + self.size].concat()
    }

    pub fn contains(self, (y, x): (usize, usize)) -> bool {
        (self.at..self.at + self.size).contains(&if self.dir == Unit::Row { y } else { x })
    }
}

// 同じ盤で調べるすべての束に対し、部屋のマスを行（列）順に一度だけ並べる。
// 内側は連続した範囲、外側はその前後の 2 範囲。印を返すときは元のマス順に戻す。
#[derive(Clone, Copy, Default)]
struct Prefix {
    len: usize,
    stars: usize,
}

pub(super) struct Room {
    cells: Vec<Cell>,
    prefix: Vec<Prefix>,
    range: std::ops::Range<usize>,
    pub inside_stars: usize,
    pub outside_stars: usize,
    bounds: Bounds,
}

impl Room {
    pub fn inside(&self) -> &[Cell] {
        &self.cells[self.range.clone()]
    }

    pub fn outside(&self) -> impl Iterator<Item = Cell> + '_ {
        self.cells[..self.range.start]
            .iter()
            .chain(&self.cells[self.range.end..])
            .copied()
    }

    pub fn whole(&self) -> bool {
        self.range.len() == self.cells.len()
    }

    // 置いてある ★ は帯と部屋の両方から別に引く。外に ★ だけ残る部屋も含む。
    pub fn all_open_inside(&self) -> bool {
        self.range.len() + self.outside_stars == self.cells.len()
    }

    fn cut(&mut self, strip: Strip) {
        let a = self.prefix[strip.at];
        let b = self.prefix[strip.at + strip.size];
        self.range = a.len..b.len;
        self.inside_stars = b.stars - a.stars;
        self.outside_stars = self.prefix.last().unwrap().stars - self.inside_stars;
    }

    fn limits(&mut self, b: &Board, s: &[i8], scratch: &mut Vec<Cell>) {
        let inside = self.range.len();
        let outside = self.cells.len() - inside;
        self.bounds.most = if self.inside_stars == 0 {
            b.open_capacity(self.inside(), b.k)
        } else {
            simple_capacity(self.inside_stars, inside, b.k).unwrap_or_else(|| {
                scratch.clear();
                scratch.extend(self.inside().iter().copied().filter(|&i| s[i] == OPEN));
                self.inside_stars + b.open_capacity(scratch, b.k - self.inside_stars)
            })
        };
        let cap = simple_capacity(self.outside_stars, outside, b.k).unwrap_or_else(|| {
            scratch.clear();
            scratch.extend(self.outside().filter(|&i| s[i] == OPEN));
            self.outside_stars + b.open_capacity(scratch, b.k - self.outside_stars)
        });
        self.bounds.lo = b.k.saturating_sub(cap);
    }
}

// 数だけで決まらないときに限り、具体的なマスを見て隣接を調べる。
fn simple_capacity(placed: usize, len: usize, k: usize) -> Option<usize> {
    if placed >= k || len == placed {
        Some(placed)
    } else if placed + 1 == k || (k == 2 && len > 4) {
        Some(k)
    } else if len == placed + 1 {
        Some(len)
    } else {
        None
    }
}

// 同じ盤の band、reserve、count、enclose、overlap で共有する。
#[derive(Default)]
pub(super) struct Bands {
    by_dir: [Option<Ranges>; 2],
}

impl Bands {
    pub fn get(&mut self, b: &Board, s: &[i8], dir: Unit, lines: &[Vec<Cell>]) -> &mut Ranges {
        self.by_dir[usize::from(dir == Unit::Col)].get_or_insert_with(|| Ranges::new(b, s, lines))
    }
}

pub(super) struct Ranges {
    pub rooms: Vec<Room>,
    scratch: Vec<Cell>,
    // 束の中と外の個数が決まった部屋だけを、strip の走査順に記録する。
    fixed: Vec<(Strip, usize, usize)>,
    next_fixed: usize,
    counted: bool,
    reserved: bool,
}

impl Ranges {
    fn new(b: &Board, s: &[i8], lines: &[Vec<Cell>]) -> Self {
        let mut rooms: Vec<_> = b
            .areas
            .iter()
            .map(|area| Room {
                cells: Vec::with_capacity(area.len()),
                prefix: vec![Prefix::default(); lines.len() + 1],
                range: 0..0,
                inside_stars: 0,
                outside_stars: 0,
                bounds: Bounds::default(),
            })
            .collect();
        for (at, line) in lines.iter().enumerate() {
            for &i in line {
                if s[i] != CROSS {
                    let room = &mut rooms[b.room[i]];
                    room.cells.push(i);
                    room.prefix[at + 1].len += 1;
                    room.prefix[at + 1].stars += usize::from(s[i] == STAR);
                }
            }
        }
        for room in &mut rooms {
            for i in 1..room.prefix.len() {
                room.prefix[i].len += room.prefix[i - 1].len;
                room.prefix[i].stars += room.prefix[i - 1].stars;
            }
        }
        Self {
            rooms,
            scratch: Vec::new(),
            fixed: Vec::new(),
            next_fixed: 0,
            counted: false,
            reserved: false,
        }
    }

    pub fn split(&mut self, strip: Strip) {
        for room in &mut self.rooms {
            room.cut(strip);
        }
    }

    // 通常は reserve と count で確定した個数を順に読むだけ。
    // 単独の再検査では、必要な束だけ調べて同じ形式で返す。
    pub fn fixed_rooms<'a>(
        &'a mut self,
        b: &Board,
        s: &[i8],
        strip: Strip,
    ) -> Result<impl Iterator<Item = (usize, &'a Room, usize)> + 'a, Contradiction> {
        if !self.counted {
            self.fixed.clear();
            self.next_fixed = 0;
            self.bounds(b, s, strip)?;
            for (r, room) in self.rooms.iter().enumerate() {
                if !room.range.is_empty() && !room.whole() && room.bounds.least == room.bounds.most
                {
                    self.fixed.push((strip, r, room.bounds.least));
                }
            }
        }
        let start = self.next_fixed;
        while self
            .fixed
            .get(self.next_fixed)
            .is_some_and(|(st, _, _)| *st == strip)
        {
            self.next_fixed += 1;
        }
        Ok(self.fixed[start..self.next_fixed]
            .iter()
            .map(|&(_, r, least)| (r, &self.rooms[r], least)))
    }

    fn bounds(&mut self, b: &Board, s: &[i8], strip: Strip) -> Scan {
        let (mut hi, mut lo) = (0, 0);
        for room in self.rooms.iter_mut().filter(|r| !r.range.is_empty()) {
            room.limits(b, s, &mut self.scratch);
            hi += room.bounds.most;
            lo += room.bounds.lo;
        }
        Bounds::tighten(
            self.rooms
                .iter_mut()
                .filter(|r| !r.range.is_empty())
                .map(|r| &mut r.bounds),
            strip.size * b.k,
            hi,
            lo,
        )
        .map_err(|reason| {
            b.contradiction(|| {
                let mut ctx = Context {
                    unit: Some(strip.dir),
                    ..Context::new(reason, strip.focus(b))
                };
                for (area, room) in b.areas.iter().zip(&self.rooms) {
                    if room.range.is_empty() {
                        continue;
                    }
                    let part = &room.bounds;
                    let n = match ctx.reason {
                        Reason::IncompatibleBounds { .. } => {
                            if part.least > part.most {
                                ctx.rooms = area.clone();
                                ctx.cells = room.inside().to_vec();
                                ctx.cells.sort_unstable();
                                break;
                            }
                            continue;
                        }
                        Reason::UpperBoundTooLow { .. } => part.most,
                        _ => part.lo,
                    };
                    ctx.rooms.extend_from_slice(area);
                    if n > 0 || matches!(ctx.reason, Reason::UpperBoundTooLow { .. }) {
                        let at = *room
                            .inside()
                            .iter()
                            .min_by_key(|&&i| (s[i] != OPEN, i))
                            .unwrap();
                        ctx.labels.push(Label { at, n });
                    }
                }
                ctx
            })
        })
    }
}

#[derive(Clone, Default)]
pub(super) struct Bounds {
    pub lo: usize,
    pub least: usize,
    pub most: usize,
}

impl Bounds {
    // 束と囲みの分割に共通。残りの部分に入る数からさらに絞る。
    pub fn tighten<'a>(
        parts: impl Iterator<Item = &'a mut Self>,
        total: usize,
        hi: usize,
        lo: usize,
    ) -> Result<(), Reason> {
        if hi < total {
            return Err(Reason::UpperBoundTooLow { total, hi });
        }
        if lo > total {
            return Err(Reason::LowerBoundTooHigh { total, lo });
        }
        for part in parts {
            part.least = part.lo.max(total.saturating_sub(hi - part.most));
            part.most = part.most.min(total - (lo - part.lo));
            if part.least > part.most {
                return Err(Reason::IncompatibleBounds {
                    least: part.least,
                    most: part.most,
                });
            }
        }
        Ok(())
    }
}

struct BandHit {
    found: Vec<Mark>,
    rooms: Vec<Cell>,
    whole: bool,
}

// 合計で幅を狭める前の、部屋ごとに独立に求めた下限と上限。置いた ★ も含む。
#[derive(Debug, Clone, Serialize)]
pub(super) struct Tally {
    at: usize,
    lo: usize,
    hi: usize,
}

impl BandHit {
    fn new(whole: bool) -> Self {
        Self {
            found: Vec::new(),
            rooms: Vec::new(),
            whole,
        }
    }

    fn cross(&mut self, s: &[i8], dir: Unit, cells: impl Iterator<Item = Cell>) {
        let before = self.found.len();
        self.found
            .extend(cells.filter(|&i| s[i] == OPEN).map(|i| (i, CROSS)));
        if dir == Unit::Col {
            self.found[before..].sort_unstable();
        }
    }
}

impl Board {
    pub fn explain_count(&self, s: &[i8], details: &mut Details) {
        let dir = details.dir.unwrap();
        let (y, x) = self.coords[details.focus[0]];
        let strip = Strip {
            dir,
            at: if dir == Unit::Row { y } else { x },
            size: details.size.unwrap(),
        };
        let tally = self.strip_tally(s, strip);
        details.explanation = Some(Box::new(Explanation::Count { tally }));
    }

    pub(super) fn strip_tally(&self, s: &[i8], strip: Strip) -> Vec<Tally> {
        let mut ranges = Ranges::new(self, s, strip.lines(self));
        ranges.split(strip);
        let mut tally = Vec::new();
        for (at, room) in ranges.rooms.iter_mut().enumerate() {
            if !room.range.is_empty() {
                room.limits(self, s, &mut ranges.scratch);
                tally.push(Tally {
                    at,
                    lo: room.bounds.lo,
                    hi: room.bounds.most,
                });
            }
        }
        tally
    }

    // 仮置きでも繰り返し調べる band は、部屋ごとの累積和で束に掛かるマスを数える。
    // × で途中が抜けた部屋も、各範囲の内外にマスが残るかを正確に判定できる。
    fn band(
        &self,
        s: &[i8],
        ranges: &mut Ranges,
        strip: Strip,
    ) -> Result<Option<BandHit>, Contradiction> {
        let size = strip.size;
        let mut active = 0;
        let mut all = 0;
        for room in &ranges.rooms {
            let n = room.prefix[strip.at + size].len - room.prefix[strip.at].len;
            if n > 0 {
                active += 1;
                all += usize::from(n == room.cells.len());
            }
        }
        if all < size && active > size {
            return Ok(None);
        }
        ranges.split(strip);
        let parts = self
            .areas
            .iter()
            .zip(&ranges.rooms)
            .filter(|(_, room)| !room.range.is_empty());
        if all > size || active < size {
            return Err(self.contradiction(|| {
                let total = size * self.k;
                let reason = if all > size {
                    Reason::BandTooManyRooms {
                        size,
                        count: all,
                        total,
                    }
                } else {
                    Reason::BandTooFewRooms {
                        size,
                        count: active,
                        total,
                    }
                };
                let mut ctx = Context {
                    unit: Some(strip.dir),
                    ..Context::new(reason, strip.focus(self))
                };
                for (area, room) in parts {
                    if all <= size || room.whole() {
                        ctx.rooms.extend_from_slice(area);
                        let at = *room.inside().iter().min().unwrap();
                        ctx.labels.push(Label { at, n: self.k });
                    }
                }
                ctx
            }));
        }
        let mut hit = BandHit::new(all == size);
        if hit.whole {
            // 部分的に掛かる部屋を × の確定順に、そのあと束の中の部屋を足す。
            for (area, room) in parts.clone().filter(|(_, p)| !p.whole()) {
                let before = hit.found.len();
                hit.cross(s, strip.dir, room.inside().iter().copied());
                if hit.found.len() > before {
                    hit.rooms.extend_from_slice(area);
                }
            }
            if hit.found.is_empty() {
                return Ok(None);
            }
            for (area, _) in parts.filter(|(_, p)| p.whole()) {
                hit.rooms.extend_from_slice(area);
            }
        } else {
            for (area, room) in parts {
                hit.cross(s, strip.dir, room.outside());
                hit.rooms.extend_from_slice(area);
            }
        }
        Ok(Some(hit))
    }

    fn count(
        &self,
        s: &[i8],
        strip: Strip,
        ranges: &mut Ranges,
    ) -> Result<Option<BandHit>, Contradiction> {
        ranges.split(strip);
        ranges.bounds(self, s, strip)?;
        let mut hit = BandHit::new(false);
        for (r, (area, room)) in self.areas.iter().zip(&ranges.rooms).enumerate() {
            if room.range.is_empty() {
                continue;
            }
            let before = hit.found.len();
            if room.bounds.most == 0 {
                hit.cross(s, strip.dir, room.inside().iter().copied());
            }
            if !room.whole() {
                if room.bounds.least == self.k {
                    hit.cross(s, strip.dir, room.outside());
                }
                if room.bounds.least == room.bounds.most {
                    ranges.fixed.push((strip, r, room.bounds.least));
                }
            }
            if hit.found.len() > before {
                hit.rooms.extend_from_slice(area);
            }
        }
        Ok(Some(hit))
    }

    pub fn bands(&self, s: &[i8], id: Technique, bands: &mut Bands, emit: &mut Emit) -> Scan {
        for (dir, lines) in self.lines() {
            let m = lines.len();
            let ranges = bands.get(self, s, dir, lines);
            for strip in Strip::all(dir, m) {
                if id == Technique::Reserve && strip.size > 1 {
                    break;
                }
                let hit = if id == Technique::Band {
                    self.band(s, ranges, strip)?
                } else {
                    if id == Technique::Count && strip.size == 1 && ranges.reserved {
                        continue;
                    }
                    self.count(s, strip, ranges)?
                };
                let Some(hit) = hit.filter(|h| !h.found.is_empty()) else {
                    continue;
                };
                if emit(App {
                    id,
                    found: hit.found,
                    details: Details {
                        focus: strip.focus(self),
                        rooms: hit.rooms,
                        dir: Some(dir),
                        size: Some(strip.size),
                        whole: Some(Whole::InBand(hit.whole)),
                        ..Details::default()
                    },
                }) {
                    return Ok(());
                }
            }
            if id == Technique::Reserve {
                ranges.reserved = true;
            } else if id == Technique::Count {
                ranges.counted = true;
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
    fn insufficient_capacity_shows_the_strip_and_room_label() {
        let p = serde_json::from_value(json!({"h":2, "w":4, "clusterSize":2})).unwrap();
        let mut b = Board::setup(&p);
        b.explain = true;
        let s = [OPEN, OPEN, CROSS, CROSS, OPEN, OPEN, OPEN, OPEN];
        let err = b
            .bands(
                &s,
                Technique::Reserve,
                &mut Bands::default(),
                &mut |_| panic!(),
            )
            .unwrap_err();
        assert_eq!(
            serde_json::to_value(err.0.unwrap()).unwrap(),
            json!({
                "kind": "upperBoundTooLow", "hi": 1, "total": 2,
                "unit": "row", "cells": [0,1,2,3], "rooms": [0,1,2,3,4,5,6,7],
                "labels": [{"at":0, "n":1}]
            })
        );
    }
}
