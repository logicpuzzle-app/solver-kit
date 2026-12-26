// Num.ts, hashiConstants.ts
use crate::Board;
use crate::{one, where_draw, Draw, DIRS, NEXT, NONE, OPP, PREV};
#[derive(Clone, Debug)]
pub(crate) struct Num {
    pub id: usize,
    pub original: i32,
    pub unknown: bool,
    pub x: i32,
    pub y: i32,
    pub parent: usize,
    pub adj: [usize; 4],
    pub hands: Draw,
    pub remain: i32,
    pub limits: Draw,
    pub ends: [[bool; 3]; 4],
    pub checked: bool,
}
pub(crate) type Logic = (Draw, &'static str);
fn none(code: &'static str) -> Logic {
    ([0; 4], code)
}
impl Num {
    pub fn new(board: &Board, id: usize) -> Self {
        let n = &board.islands[id];
        let original = n.number.unwrap_or(0) as i32;
        let unknown = n.number.is_none();
        let adj = board.neighbors[id];
        let limits = adj.map(|j| {
            if j == NONE {
                0
            } else {
                i32::from(n.number.unwrap_or(2))
                    .min(i32::from(board.islands[j].number.unwrap_or(2)))
                    .min(2)
            }
        });
        let ends = adj.map(|j| {
            if j == NONE {
                [true, false, false]
            } else {
                let h = board.islands[j].number.unwrap_or(0);
                [false, h == 1, h == 2]
            }
        });
        Self {
            id,
            original,
            unknown,
            x: n.x as i32,
            y: n.y as i32,
            parent: id,
            adj,
            hands: [0; 4],
            remain: if unknown {
                limits.iter().sum()
            } else {
                original
            },
            limits,
            ends,
            checked: false,
        }
    }
    pub fn relax(&mut self, d: usize) {
        self.limits[d] = if self.unknown {
            2 - self.hands[d]
        } else {
            self.remain.min(2 - self.hands[d])
        };
        if self.unknown {
            self.remain = self.limits.iter().sum();
        }
        self.ends[d] = [false; 3];
    }
    pub fn set_limit(&mut self, d: usize, r: i32) -> bool {
        if r >= self.limits[d] {
            return false;
        }
        self.limits[d] = r;
        if self.unknown {
            self.remain = self.limits.iter().sum();
        }
        self.checked = false;
        self.ends[d][2] = false;
        if r == 0 {
            self.ends[d][1] = false;
            self.ends[d][0] |= self.hands[d] == 0;
        }
        true
    }
    pub fn set_end_dir(&mut self, d: usize, r: i32) -> bool {
        if !(0..=2).contains(&r)
            || self.ends[d][r as usize]
            || self.remain <= 0
            || self.limits[d] <= 0
        {
            return false;
        }
        self.ends[d][r as usize] = true;
        self.checked = false;
        true
    }
    /// Withdraws the notice that adding bridges in this direction leads into a dead end.
    pub fn clear_dead_end(&mut self, d: usize) -> bool {
        if !self.ends[d][1] && !self.ends[d][2] {
            return false;
        }
        self.ends[d][1] = false;
        self.ends[d][2] = false;
        self.checked = false;
        true
    }
    /// Withdraws the notice that the bridges already drawn in this direction lead into a dead end.
    pub fn clear_entered_dead_end(&mut self, d: usize) -> bool {
        if self.hands[d] == 0 || !self.ends[d][0] {
            return false;
        }
        self.ends[d][0] = false;
        self.checked = false;
        true
    }
    pub fn set_end(&mut self) -> bool {
        let mut change = false;
        for d in DIRS {
            if self.limits[d] == 0 && !self.ends[d][0] {
                self.ends[d][0] = true;
                self.checked = false;
                change = true;
            }
        }
        change
    }
    fn change_end(&mut self, d: usize, h: i32) {
        let f = &mut self.ends[d];
        if h == 2 {
            f[0] = f[2];
            f[2] = false;
        } else if f[2] {
            f[2] = false;
            f[1] = true;
        } else if f[1] {
            f[1] = false;
            f[0] = true;
        }
        self.checked = false;
    }
    pub fn draw_single(&mut self, d: usize, h: i32) {
        self.hands[d] += h;
        self.limits[d] -= h;
        self.remain -= h;
        self.change_end(d, h);
    }
    pub fn draw_to(&mut self, d: usize, h: i32, r: i32) {
        self.draw_single(d, h);
        if r == 0 && self.limits[d] > 0 {
            self.set_limit(d, 0);
        }
    }
    pub fn draw_self(&mut self, draw: Draw) {
        self.remain -= draw.iter().sum::<i32>();
        for d in DIRS {
            if draw[d] > 0 {
                self.hands[d] += draw[d];
                self.limits[d] = self.remain.min(self.limits[d] - draw[d]);
                self.change_end(d, draw[d]);
            }
        }
    }
    fn bridge(&self, d: usize) -> bool {
        self.hands[d] > 0
    }
    fn any_bridge(&self) -> bool {
        DIRS.iter().any(|&d| self.bridge(d))
    }
    fn exit(&self, d: usize, add: i32) -> bool {
        (self.bridge(d) || add > 0) && !self.ends[d][add as usize]
    }
    fn existing_exit(&self) -> bool {
        DIRS.iter().any(|&d| self.exit(d, 0))
    }
    fn new_exit(&self) -> Option<usize> {
        self.find(|d| !self.bridge(d) && !self.ends[d][0] && !self.ends[d][1])
    }
    fn find(&self, mut f: impl FnMut(usize) -> bool) -> Option<usize> {
        DIRS.into_iter().find(|&d| f(d))
    }
    fn at(&self, n: i32) -> Option<usize> {
        self.find(|d| self.limits[d] == n)
    }
    fn single(d: Option<usize>, c: &'static str) -> Logic {
        d.map_or(none("ERR"), |d| (one(d, 1), c))
    }
    fn except(d: Option<usize>, c: &'static str) -> Logic {
        d.map_or(none("ERR"), |d| (where_draw(|i| i != d), c))
    }
    fn doubles(&self) -> Draw {
        where_draw(|d| self.limits[d] >= 2)
    }
    fn one_spare(&self) -> Draw {
        where_draw(|omit| {
            self.limits[omit] >= 2
                || !DIRS
                    .iter()
                    .any(|&d| self.exit(d, if d == omit { 0 } else { self.limits[d] }))
        })
    }
    pub fn preview(&self) -> Logic {
        if self.unknown {
            if self.any_bridge() {
                return none("000");
            }
            if self.remain == 0 {
                return none("901");
            }
            if self.limits.iter().filter(|&&n| n > 0).count() == 1 {
                return Self::single(self.find(|d| self.limits[d] > 0), "1U01");
            }
            return none("000");
        }
        let sum: i32 = self.limits.iter().sum();
        if sum < self.remain {
            return none("901");
        }
        if sum == self.remain {
            return if self.remain == 0 {
                none("002")
            } else if self.limits.iter().all(|&n| (0..=2).contains(&n)) {
                (self.limits, "1X01")
            } else {
                none("ERR")
            };
        }
        if self.limits.iter().any(|&n| !(0..=2).contains(&n)) {
            return none("ERR");
        }
        let z = self.limits.iter().filter(|&&n| n == 0).count();
        let o = self.limits.iter().filter(|&&n| n == 1).count();
        let e: [usize; 3] = std::array::from_fn(|i| self.ends.iter().filter(|f| f[i]).count());
        let end = |d: usize, i: usize| self.ends[d][i];
        let s = Self::single;
        let x = Self::except;
        match self.remain {
            7 => ([1; 4], "1701"),
            6 => {
                if o == 1 {
                    if e[2] == 3 && self.at(1).is_some_and(|d| !self.bridge(d)) {
                        ([1; 4], "1631")
                    } else {
                        x(self.at(1), "1611")
                    }
                } else {
                    match e[2] {
                        4 => ([1; 4], "1622"),
                        3 => s(self.find(|d| !end(d, 2)), "1621"),
                        _ => none("00061"),
                    }
                }
            }
            5 => {
                if z == 1 {
                    x(self.at(0), "1501")
                } else {
                    match o {
                        2 => (
                            self.one_spare(),
                            if e[2] != 2 {
                                "15111"
                            } else {
                                match e[1] {
                                    1 => "1531",
                                    2 => "1532",
                                    _ => "15112",
                                }
                            },
                        ),
                        1 if e[1] == 1 => match e[2] {
                            2 => s(self.find(|d| !end(d, 1) && !end(d, 2)), "1521"),
                            3 => x(self.find(|d| end(d, 1)), "1522"),
                            _ => none("00051"),
                        },
                        _ => none("000"),
                    }
                }
            }
            4 => {
                if z == 1 {
                    if o == 1 {
                        if e[2] == 2 && e[0] == 1 && !self.existing_exit() {
                            x(self.at(0), "1431")
                        } else {
                            (self.doubles(), "1411")
                        }
                    } else if e[0] == 1 {
                        match e[2] {
                            2 => {
                                let d = where_draw(|i| !end(i, 2) && !end(i, 0) && !self.bridge(i));
                                if d.contains(&1) {
                                    (d, "1421")
                                } else {
                                    none("00041")
                                }
                            }
                            3 => x(self.find(|d| end(d, 0)), "1422"),
                            _ => none("00042"),
                        }
                    } else {
                        none("00043")
                    }
                } else {
                    match o {
                        3 => (
                            self.one_spare(),
                            if e[1] == 3 && e[2] == 1 && self.any_bridge() {
                                "1432"
                            } else {
                                "1412"
                            },
                        ),
                        2 if e[1] == 2 => match e[2] {
                            2 => (self.doubles(), "1424"),
                            1 => s(self.find(|d| !end(d, 1) && !end(d, 2)), "1423"),
                            _ => none("00044"),
                        },
                        _ => none("000"),
                    }
                }
            }
            3 => match z {
                2 => (where_draw(|d| self.limits[d] >= 1), "1301"),
                1 => match o {
                    2 if e[2] == 1 && e[0] == 1 => {
                        let a = self.at(1).unwrap_or(0);
                        let b = self.find(|d| d != a && self.limits[d] == 1).unwrap_or(a);
                        let ma = end(b, 1) && !self.bridge(a);
                        let mb = end(a, 1) && !self.bridge(b);
                        match (ma, mb) {
                            (true, true) => x(self.at(0), "1332"),
                            (false, false) => s(self.at(2), "13112"),
                            _ => (
                                where_draw(|d| {
                                    self.limits[d] >= 2 || (d == a && ma) || (d == b && mb)
                                }),
                                "1331",
                            ),
                        }
                    }
                    2 => s(self.at(2), "13111"),
                    1 if e[0] == 1 && e[1] == 1 => match e[2] {
                        2 => (self.doubles(), "1322"),
                        1 => s(
                            self.find(|d| self.limits[d] >= 2 && self.exit(d, 2)),
                            "1321",
                        ),
                        _ => none("00031"),
                    },
                    _ => none("000"),
                },
                _ => match e[1] {
                    4 => {
                        let d = where_draw(|i| !self.bridge(i));
                        match d.iter().sum::<i32>() {
                            4 => none("9321"),
                            2 | 3 => (d, "1325"),
                            1 => (d, "1324"),
                            _ => none("00034"),
                        }
                    }
                    3 => self
                        .find(|d| !self.bridge(d) && self.exit(d, 1))
                        .map_or(none("00035"), |d| (one(d, 1), "1323")),
                    _ => none("00036"),
                },
            },
            2 => match z {
                2 => {
                    if e[0] == 2 {
                        if o == 1 {
                            if e[2] == 1
                                && DIRS.iter().any(|&d| self.limits[d] == 1 && !self.bridge(d))
                            {
                                (where_draw(|d| !end(d, 0)), "1231")
                            } else {
                                s(self.at(2), "12112")
                            }
                        } else {
                            match e[2] {
                                1 => s(self.find(|d| !end(d, 0) && !end(d, 2)), "1222"),
                                2 => (where_draw(|d| end(d, 2)), "1223"),
                                _ => none("00021"),
                            }
                        }
                    } else if o == 1 {
                        s(self.at(2), "12111")
                    } else {
                        none("00022")
                    }
                }
                1 if e[0] == 1 => match e[1] {
                    3 => {
                        let d = where_draw(|d| !self.bridge(d) && !end(d, 0));
                        match d.iter().sum::<i32>() {
                            3 => none("9221"),
                            2 => (d, "1225"),
                            1 => (d, "1224"),
                            _ => none("00023"),
                        }
                    }
                    2 => self
                        .new_exit()
                        .map_or(none("00024"), |d| (one(d, 1), "1221")),
                    _ => none("00025"),
                },
                1 => none("00026"),
                _ => match e[1] {
                    4 if !self.any_bridge() => none("9222"),
                    3 if !self.any_bridge() => s(self.find(|d| !end(d, 1)), "1226"),
                    _ => none("000"),
                },
            },
            1 => match z {
                3 => s(self.find(|d| self.limits[d] >= 1), "1101"),
                2 if e[0] == 2 => match e[1] {
                    1 => self
                        .new_exit()
                        .map_or(none("00011"), |d| (one(d, 1), "1123")),
                    2 => {
                        let d = where_draw(|d| !self.bridge(d) && end(d, 1));
                        match d.iter().sum::<i32>() {
                            2 => none("9121"),
                            1 => (d, "1124"),
                            _ => none("00012"),
                        }
                    }
                    _ => none("00013"),
                },
                2 => none("00014"),
                1 if e[0] == 1 => match e[1] {
                    3 if !self.existing_exit() => none("9123"),
                    2 if !self.existing_exit() => {
                        s(self.find(|d| !end(d, 0) && !end(d, 1)), "1121")
                    }
                    _ => none("000"),
                },
                1 => none("00018"),
                _ => match e[1] {
                    3 if !self.any_bridge() => (where_draw(|d| !end(d, 1)), "1122"),
                    4 if !self.any_bridge() => none("9124"),
                    _ => none("000"),
                },
            },
            0 => none("0000"),
            _ => none("ERR"),
        }
    }
    pub fn min1(&self, area: usize) -> i32 {
        let next = NEXT[area];
        if self.bridge(area) || self.bridge(next) {
            return 3;
        }
        if self.remain <= 2 || self.limits[area] < 1 || self.limits[next] < 1 {
            return 0;
        }
        let (o, p) = (OPP[area], PREV[area]);
        let minimum = self.remain - self.limits[o] - self.limits[p];
        if minimum > 0 {
            return 2;
        }
        let end = |d: usize| {
            self.ends[d]
                .iter()
                .position(|&v| v)
                .map_or(-1, |i| i as i32)
        };
        if end(o) + end(p) == self.remain {
            return 2;
        }
        i32::from(minimum + self.limits[area].min(self.limits[next]) > 0)
    }
    pub fn min_draw(&self, area: usize) -> Draw {
        let r = self.remain - self.limits[area].max(self.limits[NEXT[area]]);
        let mut draw = [0; 4];
        draw[OPP[area]] = (r - self.limits[PREV[area]]).max(0);
        draw[PREV[area]] = (r - self.limits[OPP[area]]).max(0);
        draw
    }
}
