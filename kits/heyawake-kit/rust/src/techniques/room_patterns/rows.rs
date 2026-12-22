//! 大部屋の行ごとの部分列挙(ペナルティ理論)。
//!
//! 詰め込みの上限に近い大部屋は、置き方の全体を並べると何万通りにもなるが、
//! 「格子点をほとんど無駄にできない」という条件は隣り合う 2 行だけで確かめられる。
//! そこで部屋を 1 行ずつ進み、「その行の黒の並び・ここまでの黒の数」ごとに
//! ペナルティの最小値だけを持つ。上から下まで通したあと下から上へ戻れば、各行の並びが
//! 「予算内で最後まで行けるか」が分かり、どの並びでも同じ色になるマスが確定する。
//!
//! 勘定の式: 黒と格子点を結んだ図が森なので、
//! `3 × 黒の数 − 安くなったぶん + 無駄な格子点 + 木の数 = 格子点の数`。
//! 木は 1 本以上あるから `無駄な格子点 − 安くなったぶん ≤ 格子点の数 − 3 × 黒の数 − 1`。
//!
//! 調べ方は 2 通りある。
//!
//! - 勘定だけ(`connect = false`): 黒の連なりが輪にならないことまでは見ない。
//!   条件をゆるめているので状態が少なく、速い。
//! - つながりも持つ(`connect = true`): 状態に「その行の黒と、外周・確定黒の連なりが
//!   どうつながっているか」を加え、輪になる並びを落とす。下の行ともうつながれない
//!   黒のかたまり(閉じた木)は 1 本ごとにペナルティ 1。数と隣接禁と輪の禁止について
//!   正確な列挙になる。
//!
//! どちらも真の置き方を落とさないので、確定は健全。3 連続禁の窓は見ていない
//! (窓まで見る確かめは従来の探索が受け持つ)。

use std::cell::{Cell, OnceCell, RefCell};

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use super::{RoomSearch, UNDECIDED};
use crate::answer_model::CellState;

mod frontier;

pub(super) enum Rows {
    /// 対象外か、手間がかかりすぎて打ち切った。
    Skipped,
    /// 予算内の並びがない。
    Broken,
    Forced(Vec<(usize, CellState)>),
}

thread_local! {
    /// 調べても何も決まらなかった部屋の状態(の指紋)。
    static FRUITLESS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    static AFTER: RefCell<Option<After>> = const { RefCell::new(None) };
    static HUMAN_ROWS: Cell<bool> = const { Cell::new(false) };
    static HUMAN_FRUITLESS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    static HUMAN_AFTER: RefCell<Option<After>> = const { RefCell::new(None) };
}

/// HM の先読みは通常の段階 8 の探索済みメモに影響させない。
pub(super) fn for_human<T>(run: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            HUMAN_ROWS.with(|human| human.set(self.0));
        }
    }
    let _restore = Restore(HUMAN_ROWS.with(|human| human.replace(true)));
    run()
}

fn fruitless() -> &'static std::thread::LocalKey<RefCell<HashSet<u64>>> {
    if HUMAN_ROWS.with(Cell::get) { &HUMAN_FRUITLESS } else { &FRUITLESS }
}

fn after() -> &'static std::thread::LocalKey<RefCell<Option<After>>> {
    if HUMAN_ROWS.with(Cell::get) { &HUMAN_AFTER } else { &AFTER }
}

/// つながりまで調べた後、残りの各マスには両色の証人がある。そのとき
/// 判明した色を盤面に書き戻しただけなら、同じ証人が引き続き使える。
/// 窓を見ない列挙なので、部屋の外に増えた白は関係ない。
struct After {
    cols: i32,
    rows: i32,
    need: usize,
    open: Vec<usize>,
    black: Vec<bool>,
}

impl After {
    fn matches(&self, room: &RoomSearch<'_>, open: &[usize]) -> bool {
        self.cols == room.board.cols
            && self.rows == room.board.rows
            && self.need == room.need
            && self.open.len() == open.len()
            && self
                .open
                .iter()
                .copied()
                .eq(open.iter().map(|&at| room.cells[at]))
            && self.black == *room.black
    }
}

const INF: i32 = i32::MAX / 4;
const NONE: u8 = u8::MAX;

/// 調査用: 直前の列挙の歩数と、層ごとの状態数の最大。
pub static STEPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static STATES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Grid {
    width: usize,
    height: usize,
    /// 行ごとの、黒を置けるマス(ビットは列)。
    open: Vec<u64>,
    /// 行・列 → `cells` の添字。
    cell_at: Vec<Vec<Option<usize>>>,
    /// マスの「安くなるぶん」(外周や同じ黒の連なりに 2 つ以上の角が乗っている数)。
    saving: Vec<Vec<i32>>,
    /// マスの角が乗っている「外周・確定黒の連なり」の番号。
    anchors_at: Vec<Vec<Vec<u8>>>,
    anchors: usize,
    /// その連なりに角が乗るマスのある、最後の行。それより下では、もう誰もつながれない。
    anchor_last: Vec<usize>,
    /// 格子点の行ごとの、数える格子点(ビットは列の左側の線)。行 j はマスの行 j の上側。
    points: Vec<u64>,
    /// 行 r までのマスの角にある格子点の数と、行 r より下のマスの角にある格子点の数
    /// (まとめた点は 1 点)。上だけ・下だけを取り出しても森なので、それぞれに
    /// `3 × 黒の数 − 安くなったぶん + 1 ≤ 格子点の数` が成り立つ。
    points_upto: Vec<i32>,
    points_after: Vec<i32>,
    /// 行 r 以降に置ける黒の上界、安くなるぶんの上界。
    capacity_from: Vec<i32>,
    saving_from: Vec<i32>,
    /// 行 r の列 c 以降で安くなるぶんの上界。
    saving_rest: Vec<Vec<i32>>,
    need: i32,
    limit: i32,
    /// 行ごとの、安くなるマス(ビットは列)。
    cheap: Vec<u64>,
    /// `future` のメモ(行ごと、使える安いマスの集まり → 最大)。
    memo: RefCell<Vec<HashMap<u64, i32>>>,
    /// `future` の手間。多すぎたら組の数え方(`saving_from`)に切り替える。
    work: Cell<usize>,
    // マス単位で打ち切って行単位に戻っても、残りのコストの下界は共通。
    floor: OnceCell<Option<Floor>>,
}

/// 残りの行で支払うペナルティの下界。数と長い閉路を無視し、隣接禁と
/// 既に同じ木に触れているナナメの黒だけを見て、最後のマスから逆に計算する。
struct Floor {
    rank: Vec<usize>,
    costs: Vec<Vec<i32>>,
}

impl Grid {
    fn floor(&self, budget: usize) -> Option<&Floor> {
        if self.width > 19 || budget < 10_000_000 {
            return None;
        }
        self.floor.get_or_init(|| self.build_floor()).as_ref()
    }

    fn build_floor(&self) -> Option<Floor> {
        let w = self.width;
        // 境界の左側は今の行、右側は上の行。境目で同じ列を上下に 2 回含むので、
        // この列も含めて 1 が連続しない並びだけで足りる。
        if !crate::work::spend(1 << w) {
            return None;
        }
        let mut rank = vec![0; 2 << w];
        let mut masks = Vec::new();
        for (m, r) in rank.iter_mut().enumerate() {
            if m & (m << 1) == 0 {
                *r = masks.len();
                masks.push(m);
            }
        }
        // Wasm でも積を作る前に上限を確認する。表の本体は最大 60 MB。
        if self.height > 15_000_000 / (masks.len() * w) {
            return None;
        }
        if !crate::work::spend((masks.len() * w * self.height) as u64) {
            return None;
        }
        let mut costs = vec![vec![0i32; masks.len()]; w * self.height];
        for row in (0..self.height).rev() {
            let mut end = Vec::with_capacity(masks.len());
            for &m in &masks {
                let last = ((m >> (w - 1) == 0) && self.points[row] >> w != 0) as i32;
                let below = (m & ((1 << w) - 1)) << 1;
                let rest = if row + 1 == self.height {
                    (self.points[self.height] & !((below | (below >> 1)) as u64)).count_ones()
                        as i32
                } else {
                    costs[(row + 1) * w][rank[below]]
                };
                end.push(last + rest);
            }
            for col in (0..w).rev() {
                let bit = 1usize << col;
                let (head, tail) = costs.split_at_mut(row * w + col + 1);
                let dest = head.last_mut().unwrap();
                let next = if col + 1 == w { &end } else { &tail[0] };
                let mut blocked = (bit >> 1) | (bit << 1);
                if row > 0 {
                    for (c, b) in [(col.wrapping_sub(1), bit), (col + 1, bit << 2)] {
                        if c < w
                            && self.anchors_at[row][col]
                                .iter()
                                .any(|a| self.anchors_at[row - 1][c].contains(a))
                        {
                            blocked |= b;
                        }
                    }
                }
                let open = self.open[row] & bit as u64 != 0;
                let point = self.points[row] & bit as u64 != 0;
                for (d, &m) in dest.iter_mut().zip(&masks) {
                    let white = next[rank[m & !bit]]
                        + (point && m & (bit | (bit >> 1) | (bit << 1)) == 0) as i32;
                    *d = if open && m & blocked == 0 {
                        white.min(next[rank[m | bit]] - self.saving[row][col])
                    } else {
                        white
                    };
                }
            }
        }
        Some(Floor { rank, costs })
    }
}

struct State {
    mask: u64,
    count: i32,
    penalty: i32,
    /// つながり。`connect` でなければ空。並びは
    /// 外周・確定黒の連なり(`anchors` 個)→ この行の黒(左から)→ この行の黒の印。
    ///
    /// はじめの 2 つは、属するかたまりの「まだつながれるもの」のうちいちばん若い番号。
    /// もう誰もつながれない連なり(下の行に角の乗るマスがない)は番号を持たず `NONE`。
    /// 印は、その黒のかたまりが「番号を持たなくなった連なり」を含むなら 1
    /// (閉じても、黒だけの木としては数えない)。
    groups: Box<[u8]>,
}

/// 勘定だけの列挙で分かった「(並び, 黒の数) から最後まで行くのに要るペナルティ」。
type Hint = Vec<HashMap<(u64, i32), i32>>;

struct Walk<'g> {
    grid: &'g Grid,
    floor: Option<&'g Floor>,
    connect: bool,
    limit: i32,
    /// この行より下の行で安くなるぶんの最大(上の行の並びを問わない)。
    below: i32,
    hint: Option<&'g HashMap<(u64, i32), i32>>,
    row: usize,
    above: u64,
    base_count: i32,
    base_penalty: i32,
    steps: usize,
    budget: usize,
    /// つながりの管理(素朴な union-find、取り消しつき)。
    /// 番号は 外周・確定黒 → 上の行の黒 → この行の黒 の順。
    parent: Vec<u8>,
    above_at: Vec<u8>,
    above_blacks: usize,
    /// 印つきのかたまりにぶら下げた、目印の点の先頭。
    marker_base: usize,
    placed: Vec<u8>,
    undo: Vec<u8>,
    /// (並び, 黒の数, 増えたペナルティ, つながり)。
    found: Vec<(u64, i32, i32, Box<[u8]>)>,
}

impl Walk<'_> {
    fn find(&self, mut node: u8) -> u8 {
        while self.parent[node as usize] != node {
            node = self.parent[node as usize];
        }
        node
    }

    /// つなぐ。もう同じかたまりなら輪になるので偽。つないだら取り消し用に根を積む。
    fn union(&mut self, a: u8, b: u8) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        self.parent[a as usize] = b;
        self.undo.push(a);
        true
    }

    fn go(&mut self, column: usize, mask: u64, count: i32, wasted: i32, saved: i32) -> bool {
        self.steps += 1;
        if self.steps > self.budget || !crate::work::spend(if self.connect { 8 } else { 4 }) {
            return false;
        }
        let grid = self.grid;
        let row = self.row;
        // 残りの列で安くなるぶんを全部取れたとしても予算を超えるなら打ち切る。
        let rest = if column < grid.width {
            grid.saving_rest[row][column]
        } else {
            0
        };
        if self.base_penalty + wasted - saved - rest - self.below > self.limit {
            return true;
        }
        if let Some(floor) = self.floor {
            if column < grid.width {
                let boundary = mask | ((self.above << 1) & (!0u64 << column));
                let min = floor.costs[row * grid.width + column][floor.rank[boundary as usize]];
                if self.base_penalty + wasted - saved + min > self.limit {
                    return true;
                }
            }
        }
        if column == grid.width {
            let last = column - 1;
            let touched = (self.above | mask) >> last & 1 == 1;
            let wasted = wasted + (grid.points[row] >> column & 1 == 1 && !touched) as i32;
            let total = self.base_count + count;
            if total + grid.capacity_from[row + 1] < grid.need {
                return true;
            }
            // つながりを作る前に、安く済む見積もりで落とせるものは落とす。
            let ahead = match self.hint {
                // 勘定だけの列挙で、ここから最後まで行くのに要ると分かっているぶん。
                Some(hint) => match hint.get(&(mask, total)) {
                    Some(&rest) if rest < INF => rest,
                    _ => return true,
                },
                None => -grid.future(row + 1, mask),
            };
            if self.base_penalty + wasted - saved + ahead > self.limit {
                return true;
            }
            // 下の行だけで残りの黒を置ききれるか(下だけを取り出しても森)。
            let left = grid.need - total;
            if left > 0 && 3 * left + 1 > grid.points_after[row] + grid.future(row + 1, mask) {
                return true;
            }
            let (groups, closed) = self.groups();
            let delta = wasted - saved + closed;
            if self.base_penalty + delta + ahead > self.limit {
                return true;
            }
            // ここまでの行に黒を置きすぎていないか(上だけを取り出しても森)。閉じた木を
            // 数えているときは、木の数のぶんがもうペナルティに入っている。
            let trees = (!self.connect) as i32;
            if total > 0 && 3 * total + self.base_penalty + delta + trees > grid.points_upto[row] {
                return true;
            }
            self.found.push((mask, count, delta, groups));
            return true;
        }
        let bit = 1u64 << column;
        let left = column > 0 && mask >> (column - 1) & 1 == 1;
        let above_touch =
            self.above & bit != 0 || (column > 0 && self.above >> (column - 1) & 1 == 1);
        let point = grid.points[row] & bit != 0;
        // 黒を置く。
        if grid.open[row] & bit != 0
            && !left
            && self.above & bit == 0
            && self.base_count + count < grid.need
        {
            let mark = self.undo.len();
            let mut fits = true;
            if self.connect {
                let me = (grid.anchors + self.above_blacks + self.placed.len()) as u8;
                self.parent[me as usize] = me;
                if column > 0 && self.above_at[column - 1] != NONE {
                    fits = self.union(me, self.above_at[column - 1]);
                }
                if fits && column + 1 < grid.width && self.above_at[column + 1] != NONE {
                    fits = self.union(me, self.above_at[column + 1]);
                }
                for &anchor in &grid.anchors_at[row][column] {
                    fits = fits && self.union(me, anchor);
                }
                self.placed.push(me);
            }
            let done = !fits
                || self.go(
                    column + 1,
                    mask | bit,
                    count + 1,
                    wasted,
                    saved + grid.saving[row][column],
                );
            if self.connect {
                self.placed.pop();
                while self.undo.len() > mark {
                    let root = self.undo.pop().unwrap();
                    self.parent[root as usize] = root;
                }
            }
            if !done {
                return false;
            }
        }
        // 白のまま。
        let wasted = wasted + (point && !left && !above_touch) as i32;
        self.go(column + 1, mask, count, wasted, saved)
    }

    /// この行まで置いたあとのつながりと、閉じた木(もう下とつながれない黒だけのかたまり)の数。
    fn groups(&self) -> (Box<[u8]>, i32) {
        let grid = self.grid;
        if !self.connect {
            return (Box::default(), 0);
        }
        let size = self.parent.len();
        // かたまりごとの、まだつながれるもののいちばん若い番号と、連なりを含むかどうか。
        let mut first = vec![NONE; size];
        let mut anchored = vec![false; size];
        for anchor in 0..grid.anchors {
            let root = self.find(anchor as u8) as usize;
            anchored[root] = true;
            if grid.anchor_last[anchor] > self.row && first[root] == NONE {
                first[root] = anchor as u8;
            }
        }
        for above in 0..self.above_blacks {
            let marker = self.marker_base + above;
            if self.parent[marker] as usize != marker {
                anchored[self.find(marker as u8) as usize] = true;
            }
        }
        let blacks = self.placed.len();
        let mut groups = vec![0u8; grid.anchors + 2 * blacks];
        for (at, &node) in self.placed.iter().enumerate() {
            let root = self.find(node) as usize;
            if first[root] == NONE {
                first[root] = (grid.anchors + at) as u8;
            }
        }
        for anchor in 0..grid.anchors {
            groups[anchor] = if grid.anchor_last[anchor] > self.row {
                first[self.find(anchor as u8) as usize]
            } else {
                NONE
            };
        }
        for (at, &node) in self.placed.iter().enumerate() {
            let root = self.find(node) as usize;
            groups[grid.anchors + at] = first[root];
            groups[grid.anchors + blacks + at] =
                (anchored[root] && first[root] as usize >= grid.anchors) as u8;
        }
        let mut closed = 0;
        for above in 0..self.above_blacks {
            let root = self.find((grid.anchors + above) as u8) as usize;
            if first[root] == NONE && !anchored[root] {
                anchored[root] = true; // 二度数えない
                closed += 1;
            }
        }
        (groups.into_boxed_slice(), closed)
    }
}

struct Pass {
    can_black: Vec<bool>,
    can_white: Vec<bool>,
    hint: Hint,
}

enum Outcome {
    Skipped,
    Broken,
    Done(Pass),
}

impl Grid {
    /// 上から下へ列挙し、下から上へ戻って、各マスが黒・白になれるかを出す。
    fn pass(
        &self,
        cells: usize,
        budget: usize,
        connect: bool,
        hint: Option<&Hint>,
        mut lines: Option<&mut [Vec<(u32, u64, u32)>]>,
    ) -> Outcome {
        let grid = self;
        // 木は 1 本以上。外周・確定黒の連なりがあれば、それを含む木は閉じた木に数えないので
        // そのぶん 1 を引く。なければ閉じた木が必ず 1 本できるので引かない。
        let limit = grid.limit + (connect && grid.anchors == 0) as i32;

        // layers[r + 1] は行 r まで置いた状態、layers[0] は「まだ何も置いていない」。
        struct Layer {
            states: Vec<State>,
            /// (前の層の添字, この層の添字, 増えたペナルティ)。
            edges: Vec<(u32, u32, i32)>,
        }
        let start = State {
            mask: 0,
            count: 0,
            penalty: 0,
            groups: if connect {
                (0..grid.anchors as u8).collect()
            } else {
                Box::default()
            },
        };
        let mut layers: Vec<Layer> = vec![Layer {
            states: vec![start],
            edges: Vec::new(),
        }];
        let mut steps = 0;
        let mut edge_total = 0;
        let floor = if connect && grid.width >= 10 {
            grid.floor(budget)
        } else {
            None
        };
        for row in 0..grid.height {
            let mut states: Vec<State> = Vec::new();
            let mut index: HashMap<(u64, i32, Box<[u8]>), u32> = HashMap::new();
            let mut edges = Vec::new();
            let below = grid.future(row + 1, 0);
            for (from, state) in layers[row].states.iter().enumerate() {
                let mut walk = Walk {
                    grid,
                    floor,
                    connect,
                    limit,
                    below,
                    hint: hint.map(|hint| &hint[row]),
                    row,
                    above: state.mask,
                    base_count: state.count,
                    base_penalty: state.penalty,
                    steps,
                    budget,
                    parent: Vec::new(),
                    above_at: Vec::new(),
                    above_blacks: 0,
                    marker_base: 0,
                    placed: Vec::new(),
                    undo: Vec::new(),
                    found: Vec::new(),
                };
                if connect {
                    let blacks = state.mask.count_ones() as usize;
                    let known = grid.anchors + blacks;
                    walk.marker_base = known + grid.width;
                    walk.parent = (0..(walk.marker_base + blacks) as u8).collect();
                    for node in 0..known {
                        if state.groups[node] != NONE {
                            walk.parent[node] = state.groups[node];
                        }
                    }
                    for black in 0..blacks {
                        if state.groups[known + black] != 0 {
                            walk.parent[walk.marker_base + black] = (grid.anchors + black) as u8;
                        }
                    }
                    walk.above_at = vec![NONE; grid.width];
                    for column in 0..grid.width {
                        if state.mask >> column & 1 == 1 {
                            walk.above_at[column] = (grid.anchors + walk.above_blacks) as u8;
                            walk.above_blacks += 1;
                        }
                    }
                }
                let finished = walk.go(0, 0, 0, 0, 0);
                steps = walk.steps;
                STEPS.store(steps, std::sync::atomic::Ordering::Relaxed);
                edge_total += walk.found.len();
                if !finished || edge_total > crate::tuning::rows_edges()
                    || !crate::work::spend((walk.found.len() * if connect { 25 } else { 10 }) as u64)
                {
                    return Outcome::Skipped;
                }
                for (mask, added, delta, groups) in walk.found {
                    let total = state.count + added;
                    let penalty = state.penalty + delta;
                    let key = (mask, total, groups);
                    let to = match index.get(&key) {
                        Some(&to) => to,
                        None => {
                            let to = states.len() as u32;
                            states.push(State {
                                mask,
                                count: total,
                                penalty: INF,
                                groups: key.2.clone(),
                            });
                            index.insert(key, to);
                            to
                        }
                    };
                    let known = &mut states[to as usize];
                    known.penalty = known.penalty.min(penalty);
                    edges.push((from as u32, to, delta));
                }
            }
            if states.is_empty() {
                return Outcome::Broken;
            }
            STATES.fetch_max(states.len(), std::sync::atomic::Ordering::Relaxed);
            layers.push(Layer { states, edges });
        }

        // 下から上へ。rest[i] は、その状態から最後まで行くのに要るペナルティの最小値。
        let bottom = grid.points[grid.height];
        let mut rest: Vec<i32> = layers[grid.height]
            .states
            .iter()
            .map(|state| {
                if state.count != grid.need {
                    return INF;
                }
                // 最後の行に残った、外周にも確定黒にもつながっていないかたまりも閉じた木。
                let mut trees = 0;
                if connect {
                    let blacks = state.mask.count_ones() as usize;
                    for black in 0..blacks {
                        let node = grid.anchors + black;
                        let alone = state.groups[node] as usize == node;
                        trees += (alone && state.groups[node + blacks] == 0) as i32;
                    }
                }
                (bottom & !(state.mask | state.mask << 1)).count_ones() as i32 + trees
            })
            .collect();
        let mut pass = Pass {
            can_black: vec![false; cells],
            can_white: vec![false; cells],
            hint: vec![HashMap::new(); grid.height],
        };
        for row in (0..grid.height).rev() {
            let layer = &layers[row + 1];
            let mut alive = false;
            let mut black = 0u64;
            let mut white = 0u64;
            for (at, state) in layer.states.iter().enumerate() {
                if rest[at] < INF && state.penalty + rest[at] <= limit {
                    alive = true;
                    black |= state.mask;
                    white |= !state.mask;
                }
                if !connect {
                    pass.hint[row].insert((state.mask, state.count), rest[at]);
                }
            }
            if !alive {
                return Outcome::Broken;
            }
            for column in 0..grid.width {
                if let Some(cell) = grid.cell_at[row][column] {
                    pass.can_black[cell] = black >> column & 1 == 1;
                    pass.can_white[cell] = white >> column & 1 == 1;
                }
            }
            let mut before = vec![INF; layers[row].states.len()];
            for &(from, to, delta) in &layer.edges {
                let after = rest[to as usize];
                if after < INF {
                    if let Some(records) = lines.as_mut() {
                        if layers[row].states[from as usize].penalty + delta + after <= limit {
                            records[row].push((from, layer.states[to as usize].mask, to));
                        }
                    }
                    let slot = &mut before[from as usize];
                    *slot = (*slot).min(delta + after);
                }
            }
            rest = before;
        }
        Outcome::Done(pass)
    }
}

impl RoomSearch<'_> {
    #[cfg(test)]
    pub(super) fn check_frontier(
        &self,
        patterns: &[Vec<(usize, CellState)>],
        exact: bool,
        label: &str,
    ) {
        let open: Vec<_> = (0..self.cells.len())
            .filter(|&i| self.state[i] == UNDECIDED)
            .collect();
        if self.need == 0 || open.is_empty() || patterns.is_empty() {
            return;
        }
        let grid = self.grid(&open).unwrap();
        let floor = grid.floor(10_000_000).unwrap();
        assert!(grid.frontier(self.cells.len(), floor, 0).is_none());
        let pass = grid
            .frontier(self.cells.len(), floor, 1_000_000)
            .expect(label);
        for at in open {
            for (state, can) in [
                (CellState::Black, pass.can_black[at]),
                (CellState::White, pass.can_white[at]),
            ] {
                let exists = patterns.iter().any(|pattern| pattern[at].1 == state);
                assert!(can || !exists, "{label} {at} {state:?}");
                if exact {
                    assert_eq!(can, exists, "{label} {at} {state:?}");
                }
            }
        }
    }

    /// 行ごとの部分列挙で決まるマス。`max_slack` より余りの大きい部屋は見ない。
    ///
    /// `relaxed` なら勘定だけの列挙を、`connect` ならつながりも持つ列挙をする。両方なら、
    /// 行単位で調べる場合、勘定だけで何も決まらなければ結果を次の列挙の先読みに使う。
    pub(super) fn forced_by_rows(
        &mut self,
        max_slack: i64,
        budget: usize,
        connect_budget: usize,
        relaxed: bool,
        connect: bool,
    ) -> Rows {
        let count = self.cells.len();
        let open: Vec<usize> = (0..count)
            .filter(|&at| self.state[at] == UNDECIDED)
            .collect();
        if open.is_empty() || self.placed != 0 {
            return Rows::Skipped;
        }
        match self.corner_slack(0, self.need) {
            None => return Rows::Broken,
            Some(slack) if slack < 0 => return Rows::Broken,
            Some(slack) if slack > max_slack => return Rows::Skipped,
            Some(_) => {}
        }
        // 同じ状態の部屋を何度も調べない(仮置きや場合分けの中で同じ形が繰り返し来る)。
        // 覚えるのは「何も決まらなかった」ことだけなので、取り違えても確定を逃すだけで済む。
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (
            self.board.cols,
            self.board.rows,
            self.need,
            budget,
            connect_budget,
            relaxed,
            connect,
        )
            .hash(&mut hasher);
        for &at in &open {
            (self.cells[at], &self.corners[at]).hash(&mut hasher);
        }
        self.corner_anchored.hash(&mut hasher);
        let fingerprint = hasher.finish();
        if fruitless().with(|seen| seen.borrow().contains(&fingerprint)) {
            return Rows::Skipped;
        }
        if after().with(|memo| {
            memo.borrow()
                .as_ref()
                .is_some_and(|last| last.matches(self, &open))
        }) {
            return Rows::Skipped;
        }
        let result = self.rows_fresh(&open, budget, connect_budget, relaxed, connect);
        if !crate::work::cut() && (matches!(&result, Rows::Skipped)
            || matches!(&result, Rows::Forced(found) if found.is_empty()))
        {
            fruitless().with(|seen| {
                let mut seen = seen.borrow_mut();
                if seen.len() > 200_000 {
                    seen.clear();
                }
                seen.insert(fingerprint);
            });
        }
        result
    }

    fn rows_fresh(
        &mut self,
        open: &[usize],
        budget: usize,
        connect_budget: usize,
        relaxed: bool,
        connect: bool,
    ) -> Rows {
        let count = self.cells.len();
        let Some(grid) = self.grid(open) else {
            return Rows::Skipped;
        };
        let forced = |pass: &Pass| -> Vec<(usize, CellState)> {
            open.iter()
                .filter_map(|&at| match (pass.can_black[at], pass.can_white[at]) {
                    (true, false) => Some((self.cells[at], CellState::Black)),
                    (false, true) => Some((self.cells[at], CellState::White)),
                    _ => None,
                })
                .collect()
        };
        // 行ごとの候補が多く、境界が固定長に収まるときは、まずマスごとに
        // 同じ境界を合流させる。打ち切った場合は従来の 2 通りの列挙に戻る。
        if connect && grid.width >= 10 && grid.anchors + grid.width < 21 && self.need > 0 {
            if let Some(floor) = grid.floor(connect_budget) {
                let work = crate::tuning::rows_edges().min(connect_budget);
                if let Some(pass) = grid.frontier(count, floor, work) {
                    let found = forced(&pass);
                    if !found.is_empty() {
                        let mut black = self.black.clone();
                        let mut need = self.need;
                        for &(i, colour) in &found {
                            if colour == CellState::Black {
                                black[i] = true;
                                need -= 1;
                            }
                        }
                        let open = open
                            .iter()
                            .copied()
                            .filter(|&at| pass.can_black[at] && pass.can_white[at])
                            .map(|at| self.cells[at])
                            .collect();
                        after().with(|memo| {
                            *memo.borrow_mut() = Some(After {
                                cols: self.board.cols,
                                rows: self.board.rows,
                                need,
                                open,
                                black,
                            })
                        });
                    }
                    return Rows::Forced(found);
                }
            }
        }
        let mut hint = None;
        let mut result = Rows::Skipped;
        if relaxed && !crate::work::cut() {
            match grid.pass(count, budget, false, None, None) {
                Outcome::Broken => return Rows::Broken,
                Outcome::Skipped => {}
                Outcome::Done(pass) => {
                    let found = forced(&pass);
                    if !found.is_empty() || !connect {
                        return Rows::Forced(found);
                    }
                    result = Rows::Forced(found);
                    hint = Some(pass.hint);
                }
            }
        }
        if connect && !crate::work::cut() {
            match grid.pass(count, connect_budget, true, hint.as_ref(), None) {
                Outcome::Broken => return Rows::Broken,
                Outcome::Skipped => {}
                Outcome::Done(pass) => return Rows::Forced(forced(&pass)),
            }
        }
        result
    }

    /// 盤面全体を調べるときの先読み。マス単独では両色とも可能でも、
    /// 部屋の行として最後まで通る並びは少ないことがある。
    pub(super) fn row_masks(&mut self) -> Option<Vec<super::RowChoices>> {
        let open: Vec<_> = (0..self.cells.len())
            .filter(|&i| self.state[i] == UNDECIDED)
            .collect();
        if self.corner_slack(0, self.need)? > 4 {
            return None;
        }
        let grid = self.grid(&open)?;
        let mut masks = vec![Vec::new(); grid.height];
        let pass = grid.pass(
            self.cells.len(),
            crate::tuning::rows_connect_budget(),
            true,
            None,
            Some(&mut masks),
        );
        if !matches!(pass, Outcome::Done(_)) {
            return None;
        }
        Some(
            grid.cell_at
                .into_iter()
                .zip(masks)
                .map(|(row, words)| super::RowChoices {
                    cells: row
                        .into_iter()
                        .map(|at| at.map(|a| self.cells[a]))
                        .collect(),
                    words,
                })
                .collect(),
        )
    }

    /// 黒を置けるマスを行と列に並べ直す。幅の狭い向きを行にする。
    fn grid(&self, open: &[usize]) -> Option<Grid> {
        let board = self.board;
        let spots: Vec<(i32, i32)> = open
            .iter()
            .map(|&at| board.position(self.cells[at]))
            .collect();
        let min_x = spots.iter().map(|spot| spot.0).min()?;
        let max_x = spots.iter().map(|spot| spot.0).max()?;
        let min_y = spots.iter().map(|spot| spot.1).min()?;
        let max_y = spots.iter().map(|spot| spot.1).max()?;
        let flip = max_x - min_x > max_y - min_y;
        let (width, height) = if flip {
            ((max_y - min_y + 1) as usize, (max_x - min_x + 1) as usize)
        } else {
            ((max_x - min_x + 1) as usize, (max_y - min_y + 1) as usize)
        };
        if width > 60 {
            return None;
        }
        let mut grid = Grid {
            width,
            height,
            open: vec![0; height],
            cell_at: vec![vec![None; width]; height],
            saving: vec![vec![0; width]; height],
            anchors_at: vec![vec![Vec::new(); width]; height],
            anchors: 0,
            anchor_last: Vec::new(),
            points: vec![0; height + 1],
            points_upto: vec![0; height],
            points_after: vec![0; height],
            capacity_from: vec![0; height + 2],
            saving_from: vec![0; height + 2],
            saving_rest: vec![vec![0; width + 2]; height],
            need: self.need as i32,
            limit: 0,
            cheap: vec![0; height],
            memo: RefCell::new(vec![HashMap::new(); height]),
            work: Cell::new(0),
            floor: OnceCell::new(),
        };
        // 格子点の総数(まとめた点も含む)と、外周・確定黒の連なりの番号。
        let mut anchor_of = vec![NONE; self.corner_touch.len()];
        let mut seen = vec![false; self.corner_touch.len()];
        let mut total = 0;
        for (&at, &(x, y)) in open.iter().zip(&spots) {
            let (column, row) = if flip {
                ((y - min_y) as usize, (x - min_x) as usize)
            } else {
                ((x - min_x) as usize, (y - min_y) as usize)
            };
            grid.open[row] |= 1 << column;
            grid.cell_at[row][column] = Some(at);
            grid.saving[row][column] = 4 - self.corners[at].len() as i32;
            if grid.saving[row][column] > 0 {
                grid.cheap[row] |= 1 << column;
            }
            for &corner in &self.corners[at] {
                if !seen[corner] {
                    seen[corner] = true;
                    total += 1;
                }
                if self.corner_anchored[corner] {
                    if anchor_of[corner] == NONE {
                        if grid.anchors >= 120 {
                            return None;
                        }
                        anchor_of[corner] = grid.anchors as u8;
                        grid.anchors += 1;
                        grid.anchor_last.push(row);
                    }
                    let anchor = anchor_of[corner];
                    grid.anchor_last[anchor as usize] = grid.anchor_last[anchor as usize].max(row);
                    grid.anchors_at[row][column].push(anchor);
                }
            }
        }
        if grid.anchors + 2 * width + 2 > 250 {
            return None;
        }
        grid.limit = total - 3 * grid.need - 1;
        for downward in [true, false] {
            let mut seen = vec![false; self.corner_touch.len()];
            let mut distinct = 0;
            for step in 0..height {
                let row = if downward { step } else { height - 1 - step };
                if !downward {
                    grid.points_after[row] = distinct;
                }
                for column in 0..width {
                    let Some(at) = grid.cell_at[row][column] else {
                        continue;
                    };
                    for &corner in &self.corners[at] {
                        if !seen[corner] {
                            seen[corner] = true;
                            distinct += 1;
                        }
                    }
                }
                if downward {
                    grid.points_upto[row] = distinct;
                }
            }
        }
        // 数える格子点: 盤面の内側で、まわりに確定黒がなく、黒を置けるマスに接するもの。
        // (外周と確定黒の連なりはまとめて 1 点ずつなので、無駄になったかは追わない。)
        for line in 0..=height {
            for column in 0..=width {
                let (vx, vy) = if flip {
                    (min_x + line as i32, min_y + column as i32)
                } else {
                    (min_x + column as i32, min_y + line as i32)
                };
                if vx <= 0 || vy <= 0 || vx >= board.cols || vy >= board.rows {
                    continue;
                }
                let around = [(vx - 1, vy - 1), (vx, vy - 1), (vx - 1, vy), (vx, vy)];
                if around.iter().any(|&(x, y)| self.black[board.index(x, y)]) {
                    continue;
                }
                let near = |row: usize| {
                    let cells = grid.open[row];
                    (cells | cells << 1) >> column & 1 == 1
                };
                if (line > 0 && near(line - 1)) || (line < height && near(line)) {
                    grid.points[line] |= 1 << column;
                }
            }
        }

        for row in (0..height).rev() {
            let mut run = 0;
            let mut capacity = 0;
            for column in 0..=width {
                if column < width && grid.open[row] >> column & 1 == 1 {
                    run += 1;
                } else {
                    capacity += (run + 1) / 2;
                    run = 0;
                }
            }
            grid.capacity_from[row] = grid.capacity_from[row + 1] + capacity;
            // 行の中でも隣どうしは両方置けないので、1 つおきに取った最大。
            for column in (0..width).rev() {
                let skip = grid.saving_rest[row][column + 1];
                let take = grid.saving[row][column] + grid.saving_rest[row][column + 2];
                grid.saving_rest[row][column] = skip.max(take);
            }
            grid.saving_from[row] = grid.pairing(row);
        }
        Some(grid)
    }
}

const FUTURE_WORK: usize = 2_000_000;

impl Grid {
    /// 行 `row` 以降で安くなるぶんの最大。行 `row` では `blocked` の列(すぐ上が黒)に置けない。
    ///
    /// 安いマスは外周沿いに並ぶので、ほとんどの行では両端の 2 マスしかなく、すぐ求まる。
    /// 安いマスだらけの部屋で手間がかさんだら、組の数え方の上界で代える。
    fn future(&self, row: usize, blocked: u64) -> i32 {
        if row >= self.height {
            return 0;
        }
        if self.work.get() > FUTURE_WORK {
            return self.saving_from[row];
        }
        let usable = self.cheap[row] & !blocked;
        if let Some(&known) = self.memo.borrow()[row].get(&usable) {
            return known;
        }
        let best = self.best_row(row, usable, 0, 0, 0);
        self.memo.borrow_mut()[row].insert(usable, best);
        best
    }

    /// 行 `row` の安いマスのうち `usable` から、隣り合わないように選ぶ場合を尽くす。
    fn best_row(&self, row: usize, usable: u64, from: usize, chosen: u64, saved: i32) -> i32 {
        self.work.set(self.work.get() + 1);
        let rest = usable >> from;
        let limited = self.work.get() > FUTURE_WORK || !crate::work::spend(4);
        if rest == 0 || limited {
            let below = if limited {
                self.saving_from[row + 1]
            } else {
                self.future(row + 1, chosen)
            };
            // 打ち切ったときは、残りの列も全部取れたものとして上界にする。
            let unseen = if rest == 0 {
                0
            } else {
                self.saving_rest[row][from]
            };
            return saved + unseen + below;
        }
        let column = from + rest.trailing_zeros() as usize;
        let skip = self.best_row(row, usable, column + 1, chosen, saved);
        let take = self.best_row(
            row,
            usable,
            column + 2,
            chosen | 1 << column,
            saved + self.saving[row][column],
        );
        skip.max(take)
    }

    /// 行 `from` 以降で安くなるぶんの上界。安いマスの隣どうしを組にして、組には 1 つまで。
    fn pairing(&self, from: usize) -> i32 {
        let mut used = vec![0u64; self.height + 1];
        let mut total = 0;
        for row in from..self.height {
            for column in 0..self.width {
                let bit = 1u64 << column;
                let saving = self.saving[row][column];
                if saving == 0 || used[row] & bit != 0 {
                    continue;
                }
                let right = column + 1 < self.width
                    && self.saving[row][column + 1] > 0
                    && used[row] & (bit << 1) == 0;
                let below = row + 1 < self.height
                    && self.saving[row + 1][column] > 0
                    && used[row + 1] & bit == 0;
                if right {
                    used[row] |= bit << 1;
                    total += saving.max(self.saving[row][column + 1]);
                } else if below {
                    used[row + 1] |= bit;
                    total += saving.max(self.saving[row + 1][column]);
                } else {
                    total += saving;
                }
            }
        }
        total
    }
}
