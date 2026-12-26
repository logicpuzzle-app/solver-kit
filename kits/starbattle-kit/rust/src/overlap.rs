//! 行と列の帯を重ねる。空きマスだけを数え、すでに置いた ★ は先に引く。
use super::bands::{Bands, Ranges, Strip};
use super::board::stars;
use super::search::Pass;
use super::{App, Board, Cell, Details, Emit, Explanation, Scan, Technique, Unit, CROSS, OPEN};
use serde::Serialize;

// 組を試す間は部屋番号の集合だけを持つ。盤の一辺は最大 50 マス。
#[derive(Clone, Copy)]
struct Band {
    strip: Strip,
    count: usize,
    whole: u64,
    crossing: u64,
}

#[derive(Clone)]
pub(super) struct Overlap {
    bands: [Band; 2],
    hi: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BandInfo {
    #[serde(flatten)]
    strip: Strip,
    count: usize,
    room_ids: Vec<usize>,
    cells: Vec<Cell>,
}

fn room_ids(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let r = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(r)
    })
}

impl Band {
    fn new(strip: Strip, k: usize, ranges: &mut Ranges, left: &[usize]) -> Option<Self> {
        ranges.split(strip);
        let mut used = 0;
        let mut whole = 0;
        let mut crossing = 0u64;
        for (r, room) in ranges.rooms.iter().enumerate() {
            used += room.inside_stars;
            if room.inside().len() == room.inside_stars || left[r] == 0 {
                continue;
            }
            if room.all_open_inside() {
                whole |= 1 << r;
                used += left[r];
            } else {
                crossing |= 1 << r;
            }
        }
        // 余り 0 は先の数え合わせで決まる。H と交差マスには別々の部屋が要る。
        let total = k * strip.size;
        (used < total && crossing.count_ones() >= 2).then(|| Self {
            strip,
            count: total - used,
            whole,
            crossing,
        })
    }
}

impl Board {
    pub fn overlap(&self, s: &[i8], pass: &Pass, bands: &mut Bands, emit: &mut Emit) -> Scan {
        if self.areas.len() > u64::BITS as usize || pass.large_assumption() {
            return Ok(());
        }
        let left: Vec<_> = self
            .areas
            .iter()
            .map(|area| self.k.saturating_sub(stars(s, area)))
            .collect();
        let [rows, cols] = self.lines().map(|(dir, lines)| {
            let ranges = bands.get(self, s, dir, lines);
            let mut list: Vec<_> = Strip::all(dir, lines.len())
                .take_while(|strip| strip.size <= lines.len() / 2)
                .filter(|&strip| match pass {
                    Pass::Replay(d) => d.overlap.as_ref().is_some_and(|pair| {
                        pair.bands[usize::from(dir == Unit::Col)].strip == strip
                    }),
                    _ => true,
                })
                .filter_map(|strip| Band::new(strip, self.k, ranges, &left))
                .collect();
            // 余りが少ないものから。同数なら上・左の端から順に試す。
            list.sort_unstable_by_key(|b| (b.count, b.strip.at, b.strip.size));
            list
        });
        for &row in &rows {
            for &col in &cols {
                if self
                    .overlap_pair(s, &left, row, col)
                    .is_some_and(&mut *emit)
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn overlap_pair(&self, s: &[i8], left: &[usize], row: Band, col: Band) -> Option<App> {
        let common = row.crossing & col.crossing;
        let total = row.count + col.count;
        // H は両方の帯をまたぐ。交差マス用に少なくとも 1 部屋は H の外に必要。
        // 上限が各帯の残りや 1 単位の必要数を下回り得ない組は調べない。
        let limit = row.count.min(col.count).min(self.k);
        let rooms = common.count_ones() as usize;
        if rooms < 2 || total >= (rooms - 1) * self.k + 2 * limit {
            return None;
        }
        let mut covered = 0;
        let mut need = 0;
        for r in room_ids(common) {
            if self.areas[r].iter().all(|&i| {
                s[i] != OPEN
                    || row.strip.contains(self.coords[i])
                    || col.strip.contains(self.coords[i])
            }) {
                covered |= 1 << r;
                need += left[r];
            }
        }
        // H の ★ は最低 1 回、H の外の交差マスの ★ は必ず 2 回数える。
        // 従って h + 2t ≦ a + b。差が 0 または 1 なら t = 0。
        let hi = total.checked_sub(need)? / 2;
        if covered == 0 || hi >= limit {
            return None;
        }
        let mut cells = Vec::new();
        for line in &self.rows[row.strip.at..row.strip.at + row.strip.size] {
            for &i in &line[col.strip.at..col.strip.at + col.strip.size] {
                if s[i] == OPEN && common & (1 << self.room[i]) != 0 {
                    cells.push(i);
                }
            }
        }
        // 1 部屋で足りるときは、外に交差マスがある部屋を優先する。
        // 余りの差は 0 か 1 のままなので、上限はどちらも 0。
        if let Some(r) = room_ids(covered)
            .find(|&r| left[r] + 1 >= total && cells.iter().any(|&i| self.room[i] != r))
        {
            covered = 1 << r;
            need = left[r];
        }
        cells.retain(|&i| covered & (1 << self.room[i]) == 0);
        if cells.len() <= hi {
            return None;
        }
        let mut details = Details::default();
        if hi > 0 {
            let (kind, unit) = self.overlap_quota(s, &cells, hi)?;
            cells.retain(|i| !unit.contains(i));
            details.unit = Some(kind);
            details.rooms = unit.to_vec();
        }
        details.focus = room_ids(covered)
            .flat_map(|r| self.areas[r].iter().copied())
            .collect();
        details.need = Some(need);
        details.overlap = Some(Box::new(Overlap {
            bands: [row, col],
            hi,
        }));
        Some(App {
            id: Technique::Overlap,
            found: cells.into_iter().map(|i| (i, CROSS)).collect(),
            details,
        })
    }

    // 交差マスに hi 個まで置ける場合。ある行・列・部屋の外側の空きだけでは
    // ちょうど hi 個足りないなら、交差マスの ★ はすべてその単位に必要。
    fn overlap_quota(&self, s: &[i8], cells: &[Cell], hi: usize) -> Option<(Unit, &[Cell])> {
        let mut counts = vec![0; self.rows.len() + self.cols.len() + self.areas.len()];
        for &i in cells {
            for u in self.through[i] {
                counts[u] += 1;
            }
        }
        self.units().zip(counts).find_map(|((kind, unit), inside)| {
            if inside < hi || inside == cells.len() {
                return None;
            }
            let outside = unit.iter().filter(|&&i| s[i] != CROSS).count() - inside;
            (outside + hi == self.k).then_some((kind, unit))
        })
    }

    pub fn explain_overlap(&self, s: &[i8], details: &mut Details) {
        let pair = details.overlap.take().unwrap();
        let bands = pair.bands.map(|b| BandInfo {
            strip: b.strip,
            count: b.count,
            room_ids: room_ids(b.whole).collect(),
            cells: b
                .strip
                .focus(self)
                .into_iter()
                .filter(|&i| s[i] == OPEN && b.crossing & (1 << self.room[i]) != 0)
                .collect(),
        });
        details.explanation = Some(Box::new(Explanation::Overlap { bands, hi: pair.hi }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STAR;

    #[test]
    fn placed_stars_and_positive_limit() {
        // 答えから、2〜3 行目と 3〜4 列目をまたぐ A・B・D に空きを戻す。
        let Some(fixture) = crate::fixture("corpus-fixture-bounds.json") else {
            return;
        };
        let b = Board::setup(&serde_json::from_value(fixture["p"].clone()).unwrap());
        let answer: Vec<i8> = serde_json::from_value(fixture["answer"].clone()).unwrap();
        let mut s = answer.clone();
        for i in [2, 3, 20, 21, 27, 28, 32, 33, 38, 39, 51, 162] {
            s[i] = OPEN;
        }
        let check = |s: &[i8]| {
            let mut bands = Bands::default();
            let left: Vec<_> = b.areas.iter().map(|a| b.k - stars(s, a)).collect();
            let [row, col] = b.lines().map(|(dir, lines)| {
                let strip = Strip {
                    dir,
                    at: if dir == Unit::Row { 1 } else { 2 },
                    size: 2,
                };
                Band::new(strip, b.k, bands.get(&b, s, dir, lines), &left).unwrap()
            });
            b.overlap_pair(s, &left, row, col)
        };

        // D の ★ が帯の外に 1 個ある。D の空きは両方の帯に収まり、
        // 差し引くのは残りの 1 個だけ。a + b = 1 + 1 = 部屋 B の不足数。
        assert_eq!(s[124], STAR);
        let hit = check(&s).unwrap();
        let pair = hit.details.overlap.unwrap();
        assert!(pair.bands.iter().all(|b| b.count == 1 && b.whole == 1 << 3));
        assert_eq!(hit.details.focus, b.areas[1]);
        assert_eq!(hit.details.need, Some(2));
        assert_eq!(pair.hi, 0);
        assert_eq!(hit.found, [(20, CROSS), (21, CROSS)]);

        // D の ★ を戻すと a = b = 2。交差部分の上限は 1 個で、3 列目が
        // その 1 個を必要とする。列の外の 2 マスだけ消せる。
        s[124] = OPEN;
        let hit = check(&s).unwrap();
        assert_eq!(hit.details.overlap.unwrap().hi, 1);
        assert_eq!(hit.details.unit, Some(Unit::Col));
        assert_eq!(hit.details.rooms, b.cols[2]);
        assert_eq!(hit.found, [(21, CROSS), (39, CROSS)]);
        assert!(hit.found.iter().all(|&(i, v)| answer[i] == v));

        // 3 列目と D のどちらも交差部分の外に 2 マスあれば上限だけでは消せない。
        s[56] = OPEN;
        assert!(check(&s).is_none());

        // A・B の両方が候補だが、交差マスはすべて A に入っている。
        // B を根拠にすれば A の交差マスを消せる。
        let mut s = answer;
        for i in [2, 18, 20, 21, 27, 182] {
            s[i] = OPEN;
        }
        let hit = check(&s).unwrap();
        assert_eq!(hit.details.focus, b.areas[1]);
        assert_eq!(hit.details.need, Some(1));
        assert_eq!(hit.found, [(20, CROSS), (21, CROSS)]);
    }
}
