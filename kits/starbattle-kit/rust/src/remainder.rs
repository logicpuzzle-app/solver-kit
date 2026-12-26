use super::board::stars;
use super::search::Pass;
use super::{
    App, Board, Cell, Context, Details, Emit, Mark, Reason, Scan, Technique, Whole, CROSS, OPEN,
    STAR, WAY_LIMIT,
};

#[derive(Default)]
pub(super) struct Remainders {
    left: Vec<usize>,
    // 行・列の各範囲について、必要数と候補マスを列挙順に記録する。
    areas: Vec<(usize, Vec<Cell>)>,
}

impl Board {
    fn remainder_marks(
        &self,
        s: &[i8],
        area: &[Cell],
        need: usize,
        left: &[usize],
        ways: &mut Vec<Cell>,
        used: &mut [usize],
    ) -> Option<Vec<Mark>> {
        let fits = |chosen: &[Cell], i: Cell| {
            let r = self.room[i];
            chosen.iter().filter(|&&j| self.room[j] == r).count() < left[r]
        };
        if self.no_forced(area, need, fits) || self.list_ways(area, need, WAY_LIMIT, fits, ways) {
            return Some(Vec::new());
        }
        self.forced(s, area, need, ways, used)
    }

    // 数え合わせの余り。束に収まる部屋の星と、はみ出す部屋で束の中に
    // すでに置いた星を引き、残りの星の置き方を調べる。
    pub fn remainder(&self, s: &[i8], pass: &mut Pass, emit: &mut Emit) -> Scan {
        let placed: Vec<_> = self.areas.iter().map(|room| stars(s, room)).collect();
        let left: Vec<_> = placed.iter().map(|&n| self.k.saturating_sub(n)).collect();
        // 候補は部屋順、次に部屋内のマス順。
        let available: Vec<_> = self
            .areas
            .iter()
            .flatten()
            .copied()
            .filter(|&i| s[i] == OPEN && !self.near[i].iter().any(|&j| s[j] == STAR))
            .collect();
        let mut ways = Vec::new();
        let mut used = vec![0; s.len()];
        let mut line = vec![0; s.len()];
        let mut whole = Vec::new();
        let mut area = Vec::new();
        let mut strip = 0;
        if let Pass::Search(save) = pass {
            save.remainders.left.clone_from(&left);
        }
        for (dir, lines) in self.lines() {
            // × 以外のマスの両端と星の累積和から、候補マスを集める前に余りを求める。
            let mut span = vec![None; self.areas.len()];
            let mut prefix = vec![0; lines.len() + 1];
            for (at, cells) in lines.iter().enumerate() {
                prefix[at + 1] = prefix[at];
                for &i in cells {
                    line[i] = at;
                    if s[i] != CROSS {
                        span[self.room[i]].get_or_insert((at, at)).1 = at;
                        prefix[at + 1] += usize::from(s[i] == STAR);
                    }
                }
            }
            for size in 1..lines.len() {
                for from in 0..=lines.len() - size {
                    strip += 1;
                    let range = from..from + size;
                    let fits =
                        |r: usize| span[r].is_some_and(|(lo, hi)| from <= lo && hi < range.end);
                    whole.clear();
                    let mut partial_stars = prefix[range.end] - prefix[from];
                    for (r, &n) in placed.iter().enumerate() {
                        if fits(r) {
                            whole.push(r);
                            partial_stars -= n;
                        }
                    }
                    let need =
                        (size.saturating_sub(whole.len()) * self.k).saturating_sub(partial_stars);
                    if !(1..=3).contains(&need) {
                        continue;
                    }
                    area.clear();
                    area.extend(
                        available
                            .iter()
                            .copied()
                            .filter(|&i| range.contains(&line[i]) && !fits(self.room[i])),
                    );
                    if area.is_empty() {
                        continue;
                    }
                    match pass {
                        Pass::Search(save) => {
                            let areas = &mut save.remainders.areas;
                            areas.resize_with(strip, Default::default);
                            areas[strip - 1] = (need, area.clone());
                        }
                        Pass::Assume(_, base) => {
                            let old = &base.remainders;
                            // 置き方が同じなら、周囲に新たな未定マスも増えない。
                            if old
                                .areas
                                .get(strip - 1)
                                .is_some_and(|(n, a)| *n == need && *a == area)
                                && area
                                    .iter()
                                    .all(|&i| old.left[self.room[i]] == left[self.room[i]])
                            {
                                continue;
                            }
                        }
                        Pass::Replay(_) => {}
                    }
                    let found = self
                        .remainder_marks(s, &area, need, &left, &mut ways, &mut used)
                        .ok_or_else(|| {
                            self.contradiction(|| Context {
                                unit: Some(dir),
                                rooms: area.clone(),
                                ..Context::new(
                                    Reason::RemainderNoWay { size, count: need },
                                    lines[range.clone()].concat(),
                                )
                            })
                        })?;
                    if found.is_empty() {
                        continue;
                    }
                    if emit(App {
                        id: Technique::Remainder,
                        found,
                        details: Details {
                            focus: lines[range].concat(),
                            // 説明には部屋全体を示すので、× のマスも含める。
                            rooms: whole
                                .iter()
                                .flat_map(|&r| self.areas[r].iter().copied())
                                .collect(),
                            need: Some(need),
                            dir: Some(dir),
                            size: Some(size),
                            whole: Some(Whole::Count(whole.len())),
                            blocks: Some(vec![area.clone()]),
                            ..Details::default()
                        },
                    }) {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_order_then_external_neighbors_in_first_way_order() {
        // 上段と右端が同じ部屋。中段に残した 2 マスは右端の 9 が先。
        let p = serde_json::from_str(
            r#"{"h":3,"w":5,"clusterSize":2,"borders":[0,0,0,0,0,0,0,1,0,0,0,1,1,1,1,1]}"#,
        )
        .unwrap();
        let b = Board::setup(&p);
        let mut s = [OPEN; 15];
        s[6..9].fill(CROSS);
        let mut first = None;
        b.remainder(&s, &mut Pass::Search(&mut Default::default()), &mut |app| {
            first = Some(app);
            true
        })
        .unwrap();
        let app = first.unwrap();
        assert_eq!(app.details.focus, [5, 6, 7, 8, 9]);
        assert_eq!(app.details.blocks.unwrap(), [vec![9, 5]]);
        assert!(matches!(app.details.whole, Some(Whole::Count(0))));
        assert_eq!(
            app.found,
            [
                (9, STAR),
                (5, STAR),
                (3, CROSS),
                (4, CROSS),
                (13, CROSS),
                (14, CROSS),
                (0, CROSS),
                (1, CROSS),
                (10, CROSS),
                (11, CROSS),
            ]
        );
    }

    #[test]
    fn skip_large_need_and_empty_area_but_reject_impossible_placement() {
        let p = serde_json::from_str(r#"{"h":2,"w":2,"clusterSize":4}"#).unwrap();
        let mut b = Board::setup(&p);
        b.remainder(
            &[OPEN; 4],
            &mut Pass::Search(&mut Default::default()),
            &mut |_| panic!(),
        )
        .unwrap();
        b.k = 3;
        b.remainder(
            &[CROSS; 4],
            &mut Pass::Search(&mut Default::default()),
            &mut |_| panic!(),
        )
        .unwrap();
        assert!(b
            .remainder(
                &[OPEN; 4],
                &mut Pass::Search(&mut Default::default()),
                &mut |_| panic!()
            )
            .is_err());
    }

    #[test]
    fn triple_shortcut_keeps_a_forced_neighbor() {
        let p = serde_json::from_str(r#"{"h":2,"w":16,"clusterSize":3}"#).unwrap();
        let b = Board::setup(&p);
        let open: Vec<_> = (0..16).collect();
        assert!(b.no_forced(&open, 3, |_, _| true));

        // 2 以降に 2 個までなら、0 と 1 のどちらかに必ず 1 個入る。
        // どの候補マスにも星を置けるが、下段の 16 と 17 は必ずその隣になる。
        let fits = |chosen: &[Cell], i| i < 2 || chosen.iter().filter(|&&j| j >= 2).count() < 2;
        assert!(!b.no_forced(&open, 3, fits));
        let mut ways = Vec::new();
        b.list_ways(&open, 3, WAY_LIMIT, fits, &mut ways);
        let found = b
            .forced(&[OPEN; 32], &open, 3, &ways, &mut [0; 32])
            .unwrap();
        assert_eq!(found, [(16, CROSS), (17, CROSS)]);
    }

    #[test]
    fn limit_counts_only_valid_placements_and_includes_twenty_thousand() {
        // 互いに離れた 3 部屋から 1 マスずつ選ぶ。100 × 200 × 1 通りなら
        // 最後の 1 マスが星と分かり、候補を 1 マス増やすと上限を超える。
        let mut borders = vec![0; 303];
        borders[99] = 1;
        borders[302] = 1;
        let p =
            serde_json::from_value(serde_json::json!({"h":1,"w":304,"borders":borders})).unwrap();
        let b = Board::setup(&p);
        let mut s = [OPEN; 304];
        s[100] = CROSS;
        s[302] = CROSS;
        let mut ways = Vec::new();
        let mut used = vec![0; s.len()];
        for n in [200, 201] {
            let area: Vec<_> = (0..100).chain(101..101 + n).chain([303]).collect();
            let found = b
                .remainder_marks(&s, &area, 3, &[1, 1, 1], &mut ways, &mut used)
                .unwrap();
            if n == 200 {
                assert_eq!(found, [(303, STAR)]);
            } else {
                assert!(found.is_empty());
            }
        }
    }
}
