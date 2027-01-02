//! かべの数の勘定(大域)。「かべが足りないので、シマは四角く詰めて入るしかない」という読み。
//!
//! かべのマスの辺を数える。かべは B マス(盤面のマス数 − 数字の和)で 1 つながりなので、
//! かべどうしが隣り合う組は B − 1 組以上ある。かべの辺 4B 本からそのぶん(2 本ずつ)を引いた
//! 残りが、シマとの境目と盤面の外周に回る。シマの周りの長さで書き直すと、次の等式になる。
//!
//! ```text
//! (各シマの周りの長さの半分の合計) + (かべが盤面の外周に出る辺の数) + (かべの輪の数)
//!     = B + 1 + 横 + 縦
//! ```
//!
//! 右辺は問題から決まる定数(予算)。左辺を 2 通りに下から押さえる。
//!
//! **長方形の下限。** シマの周りの長さの半分は、そのシマを囲む長方形の (タテ + ヨコ) 以上。
//! n マスのシマが入る長方形は タテ × ヨコ ≥ n なので、大きいシマほど長い。
//! 外周で別々のシマに挟まれたところには、かべが少なくとも 1 マス出る。
//!
//! **外周の下限。** 外周のマスは、かべ(辺を 1 本か 2 本出す)か、どれかのシマのマス。
//! シマごとに「周りの長さの半分 − 外周に接する辺の数」を考えると、その合計は
//! B + 1 − 横 − 縦 に(かべの輪の数を引いて)等しい。この量は行と列に分けて数えられる。
//! 周りの長さの半分は、行ごとの「白の並びの数」と列ごとのそれを足したものなので、
//! 1 本の行が足す量は (その行でのシマの並びの数) − (行の両端のうちシマが接している数)。
//! - 行をまるごと埋めれば −1(シマに 横 マス以上が要る)
//! - 片方の端から 1 本で伸びるか、両端から 2 本で伸びれば 0
//! - 端に接しない並びがあれば 1 以上
//!
//! 角を 1 つだけ含むシマでは合計が 0 以上で、0 になるのはその角に寄せた階段形
//! (どの行も列も角の側に詰まった形)だけ。外周に触れないシマでは (タテ + ヨコ) 以上になる。
//! 盤面の角のマスはどれか 1 つのシマにしか入らないので、下限の合計は
//! 「4 つの角をどのシマに持たせるか」の割り振りのうち、いちばん小さいもので取る。
//!
//! いまの盤面から 2 つの下限を出し、どちらかが予算を超える置き方を捨てる。
//!
//! - どのシマも、余裕の内に収まる長方形ではそこまで広がれないマス → かべ
//! - かべにすると、外周に出るかべが余裕を超えるマス → 白
//! - かべにすると、余裕の内に収まる長方形がシマに残らなくなるマス → 白
//!
//! 数字が伏せられた盤面(`?`)では B が決まらないので使わない。
//! 予算がゆるい盤面(何も置いていない時点の余裕が `ROOT_SLACK_LIMIT` 以上)でも使わない。

use crate::answer_methods::{merge_status, AnswerMethods};
use crate::answer_model::{AnswerModel, CellState};
use crate::board::{Board, NO_CLUE, UNKNOWN_CLUE};
use crate::reasons::{WALL_COUNT_FILL, WALL_COUNT_REACH, WALL_COUNT_RIM};
use crate::status::Status;
use crate::techniques::reachable::reachable_sets;

/// 何も置いていない時点の余裕がこれ以上の盤面では、この手筋を回さない。
pub const ROOT_SLACK_LIMIT: i32 = 20;

/// n マスのシマを囲む長方形の (タテ + ヨコ) の最小。
pub fn smallest_span(n: i32) -> i32 {
    let mut best = n + 1;
    let mut rows = 1;
    while rows * rows <= n {
        best = best.min(rows + (n + rows - 1) / rows);
        rows += 1;
    }
    best
}

/// 予算(等式の右辺)。この数え方が使えない盤面では `None`。
pub fn budget(board: &Board) -> Option<i32> {
    if board.cols < 2 || board.rows < 2 {
        return None;
    }
    let mut sum = 0i64;
    let mut count = 0;
    for &clue in &board.clues {
        if clue == UNKNOWN_CLUE {
            return None;
        }
        if clue != NO_CLUE {
            sum += i64::from(clue);
            count += 1;
        }
    }
    let walls = board.cell_count() as i64 - sum;
    if count == 0 || walls < 1 {
        return None;
    }
    i32::try_from(walls + 1 + i64::from(board.cols) + i64::from(board.rows)).ok()
}

/// 何も置いていない時点の余裕。どのシマも最も詰めた長方形に入り、外周にかべが出ないとしたときの残り。
pub fn root_slack(board: &Board) -> Option<i32> {
    let total = budget(board)?;
    let spans: i32 = board
        .clues
        .iter()
        .filter(|&&clue| clue != NO_CLUE)
        .map(|&clue| smallest_span(clue))
        .sum();
    Some(total - spans)
}

/// 外周のマスを 1 周ぶん並べたもの(隣どうしはタテヨコに隣接する)。
fn ring(board: &Board) -> Vec<usize> {
    let (cols, rows) = (board.cols, board.rows);
    let mut out = Vec::with_capacity((2 * (cols + rows)) as usize);
    for x in 0..cols {
        out.push(board.index(x, 0));
    }
    for y in 1..rows {
        out.push(board.index(cols - 1, y));
    }
    for x in (0..cols - 1).rev() {
        out.push(board.index(x, rows - 1));
    }
    for y in (1..rows - 1).rev() {
        out.push(board.index(0, y));
    }
    out
}

/// そのマスが盤面の外周に出している辺の数(角は 2)。
fn rim_edges(board: &Board, index: usize) -> i32 {
    let (x, y) = board.position(index);
    i32::from(x == 0) + i32::from(x == board.cols - 1) + i32::from(y == 0) + i32::from(y == board.rows - 1)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rim {
    Wall,
    /// どのシマのマスか分かっている白。
    Owned(usize),
    Open,
}

/// 外周に出るかべの辺の数の下限。`states` は外周を 1 周した順のマスの状態で、
/// `change` があれば、その位置だけ差し替えて数える。
///
/// シマが外周に触れるところは 1 つながりになる(かべが 1 つながりなので)。
/// だから、外周を 1 周したとき別々のシマのあいだには、かべが少なくとも 1 マスある。
fn rim_cost(board: &Board, ring: &[usize], states: &[Rim], change: Option<(usize, Rim)>) -> i32 {
    let state = |at: usize| match change {
        Some((position, state)) if position == at => state,
        _ => states[at],
    };
    let Some(first) = (0..ring.len()).find(|&at| matches!(state(at), Rim::Owned(_))) else {
        return (0..ring.len())
            .filter(|&at| state(at) == Rim::Wall)
            .map(|at| rim_edges(board, ring[at]))
            .sum();
    };
    let Rim::Owned(mut last) = state(first) else {
        unreachable!()
    };
    let (mut cost, mut walls) = (0, 0);
    for step in 1..=ring.len() {
        let at = (first + step) % ring.len();
        match state(at) {
            Rim::Wall => walls += rim_edges(board, ring[at]),
            Rim::Owned(owner) => {
                cost += if owner != last { walls.max(1) } else { walls };
                walls = 0;
                last = owner;
            }
            Rim::Open => {}
        }
    }
    cost
}

/// 外周の並べ方。
///
/// かべは 1 つながりなので、1 つのシマが外周に持つマスは、外周を 1 周した並びの中で 1 つながりの弧になる
/// (2 か所に分かれると、あいだのかべが、ほかのかべから切り離される)。別々のシマの弧は隣り合えないので、
/// あいだには、かべが 1 マス以上ある。
///
/// 弧を取るシマは、確定しているマスと弧を囲む長方形まで広がるので、(タテ + ヨコ) がそのぶん増える。
/// 数えるのは、確定しているマスと弧を含み、シマが入りきる長方形のうちの最小(4x1 の範囲に 6 マスのシマは
/// 入らないので、そういう弧は、シマが入りきる大きさまで広げた長方形で数える)。
/// 「入りきる」は `Island::measure` の検査(面積と、中の使えるマスの数がシマの大きさ以上)で、
/// 実際につながった形が作れるかまでは見ていない。余分な長方形が残っても、最小が下がるだけ。
/// 外周を 1 周する並べ方のうち、「(タテ + ヨコ) の下限からの超過の合計 + 外周に出るかべの辺の数」の
/// 最小を出す。これが余裕を超える並べ方は捨てられる。
struct Arrange {
    /// 並べ方全体の最小。
    least: i32,
    /// wall[外周の位置] = そのマスをかべにする並べ方の最小。
    wall: Vec<i32>,
    /// white[外周の位置] = そのマスをどれかのシマの弧に入れる並べ方の最小。
    white: Vec<i32>,
    /// シマごとの、within[始点 * 外周のマス数 + 長さ] = その範囲に収まる弧を取ったときの、残りの並べ方の最小。
    within: Vec<Vec<i32>>,
    /// シマごとの、弧をどこかに取ったときの、残りの並べ方の最小。
    anywhere: Vec<i32>,
}

/// 並べ方がない印。足しても溢れない大きさにしてある。
const NO_WAY: i32 = i32::MAX / 4;

/// 並べ方の表(シマの数 × 外周のマス数の 2 乗)の要素数の上限。超える盤面では並べ方を使わない。
/// 20x20 でシマが 50 個なら 29 万。細長い盤面に小さいシマが並ぶ形だけが届く。
const ARRANGE_LIMIT: usize = 4_000_000;

impl Arrange {
    /// 外周のマスが 1 つのシマで埋まりうる盤面(かべが外周に出ない)と、表が大きくなりすぎる盤面では `None`。
    fn new(
        board: &Board,
        answer: &AnswerModel,
        ring: &[usize],
        owner: &[Option<usize>],
        own_boxes: &[(i32, i32, i32, i32)],
        islands: &[Island],
        loose: i32,
    ) -> Option<Self> {
        let count = ring.len();
        let mut own_counts = vec![0i32; islands.len()];
        for i in owner.iter().flatten() {
            own_counts[*i] += 1;
        }
        if islands.iter().any(|island| island.size >= count as i32)
            || islands.len().saturating_mul(count).saturating_mul(count) > ARRANGE_LIMIT
        {
            return None;
        }
        let edges: Vec<i32> = ring.iter().map(|&index| rim_edges(board, index)).collect();
        let black: Vec<bool> = ring.iter().map(|&index| answer.get(index) == CellState::Black).collect();
        // かべにできないマス(白と分かっているマス)
        let white: Vec<bool> = ring.iter().map(|&index| answer.get(index) == CellState::White).collect();

        let mut own_cells: Vec<Vec<(i32, i32)>> = vec![Vec::new(); islands.len()];
        for (index, i) in owner.iter().enumerate() {
            if let Some(i) = i {
                own_cells[*i].push(board.position(index));
            }
        }
        // arcs[始点] = (長さ, シマ, 超過)
        let mut arcs: Vec<Vec<(usize, usize, i32)>> = vec![Vec::new(); count];
        for (i, island) in islands.iter().enumerate() {
            // すでに外周にある自分のマスは、全部が弧に入る。
            let own_on_rim = ring.iter().filter(|&&index| owner[index] == Some(i)).count();
            // シマが入りきる長方形(使えるマスがシマの大きさ以上ある長方形)を、(タテ + ヨコ) の小さい順に並べたもの。
            let mut fits: Vec<((i32, i32, i32, i32), i32)> =
                island.boxes.iter().map(|&(bounds, m)| (bounds, m.span)).collect();
            fits.sort_by_key(|&(_, span)| span);
            // near[外周の位置] = 確定しているマスから、そのマスまでのいちばん近い距離。
            let near: Vec<i32> = ring
                .iter()
                .map(|&index| {
                    let (x, y) = board.position(index);
                    own_cells[i].iter().map(|&(ox, oy)| (ox - x).abs() + (oy - y).abs()).min().unwrap_or(0)
                })
                .collect();
            for (start, list) in arcs.iter_mut().enumerate() {
                let mut b = own_boxes[i];
                let (mut owned, mut cells) = (0, own_counts[i]);
                let (mut gap, mut fit) = (i32::MAX, 0);
                for len in 1..count {
                    let at = (start + len - 1) % count;
                    let index = ring[at];
                    if black[at] || !island.usable[index] {
                        break;
                    }
                    if owner[index] == Some(i) {
                        owned += 1;
                    } else {
                        cells += 1;
                    }
                    // 確定しているマスと弧をつなぐには、あいだに (距離 − 1) マスが要る。
                    gap = gap.min(near[at]);
                    if cells + (gap - 1).max(0) > island.size {
                        break;
                    }
                    let (x, y) = board.position(index);
                    b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                    // シマを囲む長方形は、確定しているマスと弧を含み、シマが入りきるもの。そのうちの最小で数える。
                    // 弧を伸ばすと囲む範囲は広がる一方なので、前に合った長方形から先だけを見ればよい。
                    while fits.get(fit).is_some_and(|&(f, _)| f.0 > b.0 || f.1 > b.1 || f.2 < b.2 || f.3 < b.3) {
                        fit += 1;
                    }
                    let Some(&(_, span)) = fits.get(fit) else {
                        break;
                    };
                    // つながったシマは、囲む長方形の (タテ + ヨコ − 1) マス以上ある。
                    let over = span - island.least;
                    if span - 1 > island.size || over > loose {
                        break;
                    }
                    if owned == own_on_rim {
                        list.push((len, i, over));
                    }
                }
            }
        }

        // 輪なので、かべにするマスを 1 つ決めて、そこから直線に並べる。
        // by_wall[切れ目 * count + j] = 切れ目の次から j マスを並べ、最後がかべ(j = 0 は切れ目そのもの)。
        let mut by_wall = vec![NO_WAY; count * count];
        let mut by_arc = vec![NO_WAY; count];
        let mut wall = vec![NO_WAY; count];
        for cut in 0..count {
            if white[cut] {
                continue;
            }
            let row = &mut by_wall[cut * count..(cut + 1) * count];
            by_arc.fill(NO_WAY);
            row[0] = edges[cut];
            for j in 0..count - 1 {
                let at = (cut + 1 + j) % count;
                let here = row[j].min(by_arc[j]);
                if here < NO_WAY && !white[at] {
                    row[j + 1] = row[j + 1].min(here + edges[at]);
                }
                // 弧の手前は、かべ。
                if row[j] < NO_WAY {
                    for &(len, _, over) in &arcs[at] {
                        if j + len < count {
                            by_arc[j + len] = by_arc[j + len].min(row[j] + over);
                        }
                    }
                }
            }
            wall[cut] = row[count - 1].min(by_arc[count - 1]);
        }
        let least = wall.iter().copied().min().unwrap_or(NO_WAY);

        // 弧ごとの「残り」= 弧の次のマスから、弧の手前のマスまで。両端はかべ。
        let mut white_cost = vec![NO_WAY; count];
        let mut rest = vec![vec![NO_WAY; count * count]; islands.len()];
        let mut anywhere = vec![NO_WAY; islands.len()];
        for (start, list) in arcs.iter().enumerate() {
            for &(len, i, over) in list {
                let next = (start + len) % count;
                let others = by_wall[next * count + (count - len - 1)];
                if others >= NO_WAY {
                    continue;
                }
                rest[i][start * count + len] = others;
                anywhere[i] = anywhere[i].min(others);
                for step in 0..len {
                    let at = (start + step) % count;
                    white_cost[at] = white_cost[at].min(others + over);
                }
            }
        }
        // within[始点][長さ] = その範囲に収まる弧の「残り」の最小。短い範囲から広げる。
        for table in &mut rest {
            for len in 2..count {
                for start in 0..count {
                    let shorter = table[start * count + len - 1].min(table[(start + 1) % count * count + len - 1]);
                    let here = &mut table[start * count + len];
                    *here = (*here).min(shorter);
                }
            }
        }
        Some(Arrange {
            least,
            wall,
            white: white_cost,
            within: rest,
            anywhere,
        })
    }

    /// シマ `i` が長方形 `bounds` に収まるとき、ほかのシマと外周のかべに要る量の下限。
    /// シマが外周に持つ弧は長方形の中にあるので、弧を取らない場合と、長方形の中の弧を取る場合の最小。
    fn others(&self, board: &Board, i: usize, bounds: (i32, i32, i32, i32)) -> i32 {
        let count = self.wall.len();
        let (cols, rows) = (board.cols, board.rows);
        let (x0, y0, x1, y1) = bounds;
        // 長方形が外周と重なる範囲を、外周を 1 周する順(上 → 右 → 下 → 左)に並べる。角は 2 つの辺で重なる。
        let mut runs: [(usize, usize); 4] = [(0, 0); 4];
        let mut used = 0;
        let mut push = |start: i32, len: i32| {
            let start = start as usize % count;
            let len = len as usize;
            if used > 0 && (runs[used - 1].0 + runs[used - 1].1 - 1) % count == start {
                runs[used - 1].1 += len - 1;
            } else {
                runs[used] = (start, len);
                used += 1;
            }
        };
        if y0 == 0 {
            push(x0, x1 - x0 + 1);
        }
        if x1 == cols - 1 {
            push(cols - 1 + y0, y1 - y0 + 1);
        }
        if y1 == rows - 1 {
            push(cols - 1 + rows - 1 + (cols - 1 - x1), x1 - x0 + 1);
        }
        if x0 == 0 {
            push(2 * (cols - 1) + rows - 1 + (rows - 1 - y1), y1 - y0 + 1);
        }
        // 1 周して最初の範囲につながる場合
        if used > 1 && (runs[used - 1].0 + runs[used - 1].1 - 1) % count == runs[0].0 {
            runs[used - 1].1 += runs[0].1 - 1;
            runs[0] = runs[used - 1];
            used -= 1;
        }
        let mut least = self.least;
        for &(start, len) in &runs[..used] {
            least = least.min(if len >= count {
                self.anywhere[i]
            } else {
                self.within[i][start * count + len]
            });
        }
        least
    }
}

/// 1 回の呼び出しで調べる長方形の数の上限。超える盤面では何もしない。
const BOX_LIMIT: i64 = 400_000;

/// 1 本の行(または列)で、シマが「周りの長さの半分 − 外周に接する辺の数」に足す量の下限。
///
/// その行でのシマの並び(連続した白のかたまり)の数から、行の両端(盤面の外周)に
/// 接している数を引いたもの。行をまるごと埋めれば −1、片方の端から 1 本で伸びれば 0。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Line {
    /// 下限。まるごと埋められる行は 0 にして、`full` で別に数える。
    value: i32,
    /// まるごと埋められる(−1 になりうる)。
    full: bool,
}

/// 行(または列) 1 本ぶんの下限を、端に接してよいかの 4 通りで出す。
/// 添字は (手前の端に接してよい) + 2 × (奥の端に接してよい)。
///
/// `own` はその行にある確定したシマのマスの位置(昇順)。
fn line_terms(len: i32, usable: impl Fn(i32) -> bool, own: &[i32]) -> [Line; 4] {
    const NEVER: i32 = i32::MAX;
    // 確定したマスどうしが使えないマスで分かれていれば、並びはそのぶん増える。
    let mut groups = i32::from(!own.is_empty());
    for pair in own.windows(2) {
        if (pair[0] + 1..pair[1]).any(|at| !usable(at)) {
            groups += 1;
        }
    }
    let low_gap = own.first().is_some_and(|&first| (0..first).any(|at| !usable(at)));
    let high_gap = own.last().is_some_and(|&last| (last + 1..len).any(|at| !usable(at)));
    let neither = groups.max(1);
    let low = if usable(0) {
        (if own.is_empty() { 1 } else { groups + i32::from(low_gap) }) - 1
    } else {
        NEVER
    };
    let high = if usable(len - 1) {
        (if own.is_empty() { 1 } else { groups + i32::from(high_gap) }) - 1
    } else {
        NEVER
    };
    let both = if usable(0) && usable(len - 1) {
        let runs = if own.is_empty() {
            if (0..len).all(&usable) { 1 } else { 2 }
        } else {
            groups + i32::from(low_gap) + i32::from(high_gap)
        };
        runs - 2
    } else {
        NEVER
    };
    let plain = |value: i32| Line { value, full: false };
    let all = neither.min(low).min(high).min(both);
    [
        plain(neither),
        plain(neither.min(low)),
        plain(neither.min(high)),
        if all < 0 { Line { value: 0, full: true } } else { plain(all) },
    ]
}

/// 行ごと(または列ごと)の下限と、その累積和。
struct Lines {
    terms: Vec<[Line; 4]>,
    /// 4 通りそれぞれの `value` の累積和。
    values: [Vec<i32>; 4],
    /// まるごと埋められる行が、手前の端から何本続くか。
    ///
    /// シマが途中の行をまるごと埋めると、かべが上下に分かれる。かべは 1 つながりなので
    /// 片側にはかべが無く、そちらの行も全部同じシマになる。だから、まるごと埋まる行は
    /// 盤面の端から続く帯になる。
    low_band: i32,
    /// 奥の端から何本続くか。
    high_band: i32,
}

impl Lines {
    fn new(terms: Vec<[Line; 4]>) -> Self {
        let sums = |combo: usize| {
            let mut out = vec![0i32; terms.len() + 1];
            for (at, term) in terms.iter().enumerate() {
                out[at + 1] = out[at] + term[combo].value;
            }
            out
        };
        Self {
            values: [0, 1, 2, 3].map(sums),
            low_band: terms.iter().take_while(|term| term[3].full).count() as i32,
            high_band: terms.iter().rev().take_while(|term| term[3].full).count() as i32,
            terms,
        }
    }

    /// `from..=to` の下限の合計。
    fn sum(&self, combo: usize, from: i32, to: i32) -> i32 {
        self.values[combo][to as usize + 1] - self.values[combo][from as usize]
    }

    /// `from..=to` を囲む長方形の中で、まるごと埋められる行の本数。
    /// `broken` の行は埋められないものとして数える。
    /// `allow_low`・`allow_high` は、手前・奥の端の行をまるごと埋めてよいか(両側の角を持てるか)。
    fn full(&self, from: i32, to: i32, broken: Option<i32>, allow_low: bool, allow_high: bool) -> i32 {
        let len = self.terms.len() as i32;
        let mut low = if allow_low { self.low_band } else { 0 };
        let mut high = if allow_high { self.high_band } else { 0 };
        // 端の行を埋められないなら、反対側からの帯もその行には届かない。
        if !allow_low {
            high = high.min(len - 1);
        }
        if !allow_high {
            low = low.min(len - 1);
        }
        if let Some(at) = broken {
            low = low.min(at);
            high = high.min(len - 1 - at);
        }
        let low = if from == 0 { low.min(to + 1) } else { 0 };
        let high = if to == len - 1 { high.min(len - from) } else { 0 };
        (low + high).min(to - from + 1)
    }
}

struct Island {
    size: i32,
    /// 確定している自分のシマを囲む長方形 (左, 上, 右, 下)。両端を含む。
    own: (i32, i32, i32, i32),
    /// 使えるマスを囲む長方形。シマを囲む長方形はこの中で探せば足りる。
    wide: (i32, i32, i32, i32),
    /// このシマに入りうるマス。
    usable: Vec<bool>,
    /// `usable` の 2 次元の累積和。(cols + 1) x (rows + 1)。
    count: Vec<i32>,
    /// 行ごとの、確定したシマのマスの x(昇順)。
    row_cells: Vec<Vec<i32>>,
    /// 列ごとの、確定したシマのマスの y(昇順)。
    col_cells: Vec<Vec<i32>>,
    row_lines: Lines,
    col_lines: Lines,
    /// 長方形の下限: シマを囲む長方形の (タテ + ヨコ) の最小。
    least: i32,
    /// 外周の下限: 「周りの長さの半分 − 外周に接する辺の数」の最小。
    /// 添字は、このシマが持ってよい盤面の角の組(`TOP_LEFT` などの和)。
    hugs: [i32; 16],
    /// シマが入りきる長方形と、その測り。
    boxes: Vec<((i32, i32, i32, i32), Measure)>,
}

/// 盤面の角。角のマスはどれか 1 つのシマにしか入らないので、シマどうしで取り合いになる。
const TOP_LEFT: u8 = 1;
const TOP_RIGHT: u8 = 2;
const BOTTOM_LEFT: u8 = 4;
const BOTTOM_RIGHT: u8 = 8;
const ALL_CORNERS: u8 = 15;

/// `corners` に含まれる角の組を全部。
fn corner_subsets(corners: u8) -> impl Iterator<Item = u8> {
    (0..=ALL_CORNERS).filter(move |held| held & !corners == 0)
}

/// 長方形 1 つの測り。
#[derive(Clone, Copy)]
struct Measure {
    /// タテ + ヨコ
    span: i32,
    /// 「周りの長さの半分 − 外周に接する辺の数」の下限(長方形の中の角を全部持てるとき)
    hug: i32,
    /// この長方形に入っていて、シマが使える盤面の角
    corners: u8,
}

/// 1 マスを使えなくしたときの、そのマスの行と列の下限。
struct Without {
    index: usize,
    x: i32,
    y: i32,
    row: [Line; 4],
    col: [Line; 4],
}

fn prefix_sum(board: &Board, value: impl Fn(usize) -> i32) -> Vec<i32> {
    let stride = (board.cols + 1) as usize;
    let mut out = vec![0i32; stride * (board.rows + 1) as usize];
    for y in 0..board.rows as usize {
        let mut row = 0;
        for x in 0..board.cols as usize {
            row += value(y * board.cols as usize + x);
            out[(y + 1) * stride + x + 1] = out[y * stride + x + 1] + row;
        }
    }
    out
}

fn window_sum(board: &Board, prefix: &[i32], left: i32, top: i32, right: i32, bottom: i32) -> i32 {
    let stride = board.cols + 1;
    let at = |x: i32, y: i32| prefix[(y * stride + x) as usize];
    at(right + 1, bottom + 1) - at(left, bottom + 1) - at(right + 1, top) + at(left, top)
}

/// まるごと埋める行と列を合わせて何本まで取れるか。`full_rows` 本・`full_cols` 本まで選べて、
/// 埋めたマスの数がシマの大きさを超えない範囲で。
fn most_full(board: &Board, size: i32, full_rows: i32, full_cols: i32) -> i32 {
    let mut best = 0;
    for rows in 0..=full_rows {
        let left = size - rows * board.cols;
        if left < 0 {
            break;
        }
        let cols = if board.rows > rows { full_cols.min(left / (board.rows - rows)) } else { 0 };
        best = best.max(rows + cols);
    }
    best
}

impl Island {
    fn row_terms(&self, board: &Board, y: i32, without: Option<usize>) -> [Line; 4] {
        line_terms(
            board.cols,
            |x| {
                let index = board.index(x, y);
                self.usable[index] && Some(index) != without
            },
            &self.row_cells[y as usize],
        )
    }

    fn col_terms(&self, board: &Board, x: i32, without: Option<usize>) -> [Line; 4] {
        line_terms(
            board.rows,
            |y| {
                let index = board.index(x, y);
                self.usable[index] && Some(index) != without
            },
            &self.col_cells[x as usize],
        )
    }

    fn without(&self, board: &Board, index: usize) -> Without {
        let (x, y) = board.position(index);
        Without {
            index,
            x,
            y,
            row: self.row_terms(board, y, Some(index)),
            col: self.col_terms(board, x, Some(index)),
        }
    }

    /// 取り除くマスが、この長方形の勘定に入っているか。
    fn removed_in<'a>(
        &self,
        (left, top, right, bottom): (i32, i32, i32, i32),
        without: Option<&'a Without>,
    ) -> Option<&'a Without> {
        without.filter(|w| self.usable[w.index] && w.x >= left && w.x <= right && w.y >= top && w.y <= bottom)
    }

    /// 長方形の測り。`without` のマスは使えないものとして測る。シマが入りきらなければ `None`。
    fn measure(&self, board: &Board, bounds: (i32, i32, i32, i32), without: Option<&Without>) -> Option<Measure> {
        let (left, top, right, bottom) = bounds;
        let (width, height) = (right - left + 1, bottom - top + 1);
        if i64::from(width) * i64::from(height) < i64::from(self.size) {
            return None;
        }
        let removed = self.removed_in(bounds, without);
        let available = window_sum(board, &self.count, left, top, right, bottom) - i32::from(removed.is_some());
        if available < self.size {
            return None;
        }
        let (last_x, last_y) = (board.cols - 1, board.rows - 1);
        let mut corners = 0;
        for (corner, x, y) in [
            (TOP_LEFT, 0, 0),
            (TOP_RIGHT, last_x, 0),
            (BOTTOM_LEFT, 0, last_y),
            (BOTTOM_RIGHT, last_x, last_y),
        ] {
            let index = board.index(x, y);
            let inside = x >= left && x <= right && y >= top && y <= bottom;
            if inside && self.usable[index] && !removed.is_some_and(|w| w.index == index) {
                corners |= corner;
            }
        }
        Some(Measure {
            span: width + height,
            hug: self.hug_in(board, bounds, removed, corners),
            corners,
        })
    }

    /// 持ってよい角を `held` に限ったときの、外周の下限。
    fn hug_with(&self, board: &Board, bounds: (i32, i32, i32, i32), without: Option<&Without>, held: u8) -> i32 {
        self.hug_in(board, bounds, self.removed_in(bounds, without), held)
    }

    /// 外周の下限。`removed` は長方形の中の、取り除くマス。`held` は持ってよい角。
    fn hug_in(
        &self,
        board: &Board,
        (left, top, right, bottom): (i32, i32, i32, i32),
        removed: Option<&Without>,
        held: u8,
    ) -> i32 {
        let (last_x, last_y) = (board.cols - 1, board.rows - 1);
        // 行は左右の端、列は上下の端に、この長方形が届いているときだけ接しうる。
        let row_combo = usize::from(left == 0) + 2 * usize::from(right == last_x);
        let col_combo = usize::from(top == 0) + 2 * usize::from(bottom == last_y);
        let row_term = |y: i32, combo: usize| match removed {
            Some(w) if w.y == y => w.row[combo].value,
            _ => self.row_lines.terms[y as usize][combo].value,
        };
        let col_term = |x: i32, combo: usize| match removed {
            Some(w) if w.x == x => w.col[combo].value,
            _ => self.col_lines.terms[x as usize][combo].value,
        };
        let mut total = self.row_lines.sum(row_combo, top, bottom) + self.col_lines.sum(col_combo, left, right);
        if let Some(w) = removed {
            total += w.row[row_combo].value - self.row_lines.terms[w.y as usize][row_combo].value;
            total += w.col[col_combo].value - self.col_lines.terms[w.x as usize][col_combo].value;
        }
        // 角を持てないシマは、外周の行・列で、その角の側の端に接することができない。
        let has = |corner: u8| held & corner != 0;
        let ends = |low: bool, high: bool| usize::from(low) + 2 * usize::from(high);
        if top == 0 {
            let combo = row_combo & ends(has(TOP_LEFT), has(TOP_RIGHT));
            total += row_term(0, combo) - row_term(0, row_combo);
        }
        if bottom == last_y {
            let combo = row_combo & ends(has(BOTTOM_LEFT), has(BOTTOM_RIGHT));
            total += row_term(last_y, combo) - row_term(last_y, row_combo);
        }
        if left == 0 {
            let combo = col_combo & ends(has(TOP_LEFT), has(BOTTOM_LEFT));
            total += col_term(0, combo) - col_term(0, col_combo);
        }
        if right == last_x {
            let combo = col_combo & ends(has(TOP_RIGHT), has(BOTTOM_RIGHT));
            total += col_term(last_x, combo) - col_term(last_x, col_combo);
        }
        // まるごと埋められる行・列。両端に届いている長方形で、両側の角を持てるときだけ数える。
        let full_rows = if row_combo == 3 {
            self.row_lines.full(
                top,
                bottom,
                removed.filter(|w| !w.row[3].full).map(|w| w.y),
                has(TOP_LEFT) && has(TOP_RIGHT),
                has(BOTTOM_LEFT) && has(BOTTOM_RIGHT),
            )
        } else {
            0
        };
        let full_cols = if col_combo == 3 {
            self.col_lines.full(
                left,
                right,
                removed.filter(|w| !w.col[3].full).map(|w| w.x),
                has(TOP_LEFT) && has(BOTTOM_LEFT),
                has(TOP_RIGHT) && has(BOTTOM_RIGHT),
            )
        } else {
            0
        };
        total - most_full(board, self.size, full_rows, full_cols)
    }

    /// 確定したシマを含み、(タテ + ヨコ) が `limit` 以下の長方形を、小さい順に近い並びで渡す。
    /// `visit` が `false` を返したら打ち切る。
    fn each_box(&self, limit: i32, mut visit: impl FnMut((i32, i32, i32, i32)) -> bool) {
        let (x0, y0, x1, y1) = self.own;
        let (l, t, r, b) = self.wide;
        let own_height = y1 - y0 + 1;
        for left in (l..=x0).rev() {
            if x1 - left + 1 + own_height > limit {
                break;
            }
            for right in x1..=r {
                let width = right - left + 1;
                if width + own_height > limit {
                    break;
                }
                for top in (t..=y0).rev() {
                    if width + y1 - top + 1 > limit {
                        break;
                    }
                    for bottom in y1..=b {
                        if width + bottom - top + 1 > limit {
                            break;
                        }
                        if !visit((left, top, right, bottom)) {
                            return;
                        }
                    }
                }
            }
        }
    }
}

struct Analysis {
    islands: Vec<Island>,
    ring: Vec<usize>,
    /// 外周を 1 周した順の、マスの状態。
    rim_states: Vec<Rim>,
    /// 外周に出るかべの辺の数の下限。
    rim: i32,
    /// 長方形の下限で見た余裕。
    room: i32,
    /// 外周の下限で見た余裕。
    hug_room: i32,
    /// 長方形の下限の合計だけを引いた余裕(外周のかべを引く前)。外周の並べ方の最小と比べる。
    loose: i32,
    /// 外周の並べ方。使えない盤面では `None`。
    arrange: Option<Arrange>,
    /// allow[i][角の組] = シマ i がその角の組を持つとき、外周の下限に使ってよい量。
    /// 残りの角をほかのシマでいちばん得になるように分けた上での残り。
    allow: Vec<[i32; 16]>,
}

/// 角の取り合い。`a`・`b` は「その角の組までを持てるとき」の下限で、
/// 返すのは、角の組を 2 つに分けて持たせたときの合計の最小。
fn share_corners(a: &[i32; 16], b: &[i32; 16]) -> [i32; 16] {
    let mut out = [i32::MAX; 16];
    for corners in 0..=ALL_CORNERS {
        for first in corner_subsets(corners) {
            let sum = a[first as usize] + b[(corners & !first) as usize];
            out[corners as usize] = out[corners as usize].min(sum);
        }
    }
    out
}

/// シマ `i` が長方形 `bounds` に収まるとき、(タテ + ヨコ) の下限から超えてよい量。
/// 外周のかべの下限だけを引いた余裕と、外周の並べ方で見た余裕の小さいほう。
fn box_room(
    board: &Board,
    arrange: Option<&Arrange>,
    room: i32,
    loose: i32,
    i: usize,
    bounds: (i32, i32, i32, i32),
) -> i32 {
    match arrange {
        Some(arrange) => room.min(loose - arrange.others(board, i, bounds)),
        None => room,
    }
}

/// いまの盤面での下限の勘定。使えない盤面は `Ok(None)`、すでに破綻していれば `Err`。
///
/// `arranging` が偽なら、外周の並べ方を使わない(比べるためのもの)。
fn analyse(board: &Board, answer: &AnswerModel, arranging: bool) -> Result<Option<Analysis>, ()> {
    let Some(total) = budget(board) else {
        return Ok(None);
    };
    let count = board.cell_count();
    let clues = board.clue_cells();
    let sets = reachable_sets(board, answer, None);

    let mut owner: Vec<Option<usize>> = vec![None; count];
    for (i, (own, _)) in sets.iter().enumerate() {
        if own.len() as i32 > clues[i].1 {
            return Err(());
        }
        for &index in own {
            if owner[index].is_some() {
                return Err(()); // 2 つの数字が 1 つのシマに入っている
            }
            owner[index] = Some(i);
        }
    }

    let ring = ring(board);
    let rim_states: Vec<Rim> = ring
        .iter()
        .map(|&index| match (answer.get(index), owner[index]) {
            (CellState::Black, _) => Rim::Wall,
            (_, Some(i)) => Rim::Owned(i),
            _ => Rim::Open,
        })
        .collect();
    let rim = rim_cost(board, &ring, &rim_states, None);

    // どの数字のシマに隣り合うか。2 つ以上のシマに隣り合うマスは、どのシマにも入れない。
    const NOBODY: usize = usize::MAX;
    const SHARED: usize = usize::MAX - 1;
    let mut beside = vec![NOBODY; count];
    let claim = |beside: &mut Vec<usize>, index: usize, i: usize| {
        beside[index] = if beside[index] == NOBODY || beside[index] == i { i } else { SHARED };
    };
    for (i, (own, _)) in sets.iter().enumerate() {
        for &index in own {
            let (x, y) = board.position(index);
            claim(&mut beside, index, i);
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if board.in_board(nx, ny) {
                    claim(&mut beside, board.index(nx, ny), i);
                }
            }
        }
    }

    // 確定しているシマを囲む長方形と、そこから分かる (タテ + ヨコ) の下限。
    let bounds_of = |cells: &mut dyn Iterator<Item = usize>| {
        let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for index in cells {
            let (x, y) = board.position(index);
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
        b
    };
    let own_boxes: Vec<(i32, i32, i32, i32)> =
        sets.iter().map(|(own, _)| bounds_of(&mut own.iter().copied())).collect();
    // 余裕の割り振り(`solver` の `split_search`)が置いた下限・上限があれば、それも使う。
    let limits: Vec<(i32, i32)> = (0..clues.len()).map(|i| answer.span_limits(i)).collect();
    let floors: Vec<i32> = own_boxes
        .iter()
        .zip(&clues)
        .zip(&limits)
        .map(|((b, &(_, size)), &(floor, _))| smallest_span(size).max(b.2 - b.0 + 1 + b.3 - b.1 + 1).max(floor))
        .collect();
    // どのシマも下限ちょうどに収まったとしたときの余裕。本当の余裕はこれ以下なので、
    // シマ i の長方形は (下限 + この余裕) までを調べれば足りる。
    let loose_room = total - rim - floors.iter().sum::<i32>();
    if loose_room < 0 {
        return Err(());
    }

    let mut islands = Vec::with_capacity(clues.len());
    let mut boxes = 0i64;
    for (i, (own, reach)) in sets.iter().enumerate() {
        // ほかのシマのマスと、その隣は使えない。
        let usable: Vec<bool> = (0..count)
            .map(|index| reach[index] && (beside[index] == NOBODY || beside[index] == i))
            .collect();
        let wide = bounds_of(&mut (0..count).filter(|&index| usable[index]));
        let mut row_cells = vec![Vec::new(); board.rows as usize];
        let mut col_cells = vec![Vec::new(); board.cols as usize];
        for &index in own {
            let (x, y) = board.position(index);
            row_cells[y as usize].push(x);
            col_cells[x as usize].push(y);
        }
        row_cells.iter_mut().chain(col_cells.iter_mut()).for_each(|cells| cells.sort_unstable());
        let mut island = Island {
            size: clues[i].1,
            own: own_boxes[i],
            wide,
            count: prefix_sum(board, |index| i32::from(usable[index])),
            usable,
            row_cells,
            col_cells,
            row_lines: Lines::new(Vec::new()),
            col_lines: Lines::new(Vec::new()),
            least: 0,
            hugs: [i32::MAX; 16],
            boxes: Vec::new(),
        };
        island.row_lines = Lines::new((0..board.rows).map(|y| island.row_terms(board, y, None)).collect());
        island.col_lines = Lines::new((0..board.cols).map(|x| island.col_terms(board, x, None)).collect());
        let mut found = Vec::new();
        let (floor, cap) = (floors[i], limits[i].1);
        island.each_box((floor + loose_room).min(cap), |bounds| {
            boxes += 1;
            // シマを囲む長方形そのものは下限以上なので、それより小さい長方形は候補にしない。
            if bounds.2 - bounds.0 + 1 + bounds.3 - bounds.1 + 1 >= floor {
                if let Some(m) = island.measure(board, bounds, None) {
                    found.push((bounds, m));
                }
            }
            boxes <= BOX_LIMIT
        });
        if boxes > BOX_LIMIT {
            return Ok(None);
        }
        // 余裕の内には、入りきる長方形がない
        island.least = found.iter().map(|(_, m)| m.span).min().ok_or(())?;
        island.boxes = found;
        islands.push(island);
    }

    let room = total - islands.iter().map(|island| island.least).sum::<i32>() - rim;
    if room < 0 {
        return Err(());
    }
    let loose = room + rim;
    let arrange = if arranging {
        Arrange::new(board, answer, &ring, &owner, &own_boxes, &islands, loose)
    } else {
        None
    };
    if arrange.as_ref().is_some_and(|arrange| arrange.least > loose) {
        return Err(());
    }
    // 外周の下限は、長方形の下限の余裕に収まる長方形だけで取る。
    for (i, island) in islands.iter_mut().enumerate() {
        let mut hugs = [i32::MAX; 16];
        let fitting = island.boxes.iter().filter(|(bounds, m)| {
            m.span <= island.least + box_room(board, arrange.as_ref(), room, loose, i, *bounds)
        });
        for &(bounds, m) in fitting {
            if m.corners == 0 {
                hugs.iter_mut().for_each(|hug| *hug = (*hug).min(m.hug));
                continue;
            }
            // 角を含む長方形は、持てる角の組ごとに測り直す。
            let mut by_held = [m.hug; 16];
            for held in corner_subsets(m.corners) {
                by_held[held as usize] = island.hug_in(board, bounds, None, held);
            }
            for allowed in 0..=ALL_CORNERS {
                let hug = &mut hugs[allowed as usize];
                *hug = (*hug).min(by_held[(allowed & m.corners) as usize]);
            }
        }
        island.hugs = hugs;
    }

    // 外周の下限は、角をシマに割り振った上での合計。前からと後ろからの累積で、
    // 「シマ i を除いた残り」の最小を角の組ごとに出す。
    let hug_budget = total - 2 * (board.cols + board.rows);
    let mut before = vec![[0i32; 16]];
    for island in &islands {
        before.push(share_corners(&before[before.len() - 1], &island.hugs));
    }
    let mut after = vec![[0i32; 16]; islands.len() + 1];
    for (i, island) in islands.iter().enumerate().rev() {
        after[i] = share_corners(&island.hugs, &after[i + 1]);
    }
    let hug_room = hug_budget - before[islands.len()][ALL_CORNERS as usize];
    if hug_room < 0 {
        return Err(());
    }
    let allow = (0..islands.len())
        .map(|i| {
            let rest = share_corners(&before[i], &after[i + 1]);
            let mut allow = [0i32; 16];
            for held in 0..=ALL_CORNERS {
                allow[held as usize] = hug_budget - rest[(ALL_CORNERS & !held) as usize];
            }
            allow
        })
        .collect();
    Ok(Some(Analysis {
        islands,
        ring,
        rim_states,
        rim,
        room,
        hug_room,
        loose,
        arrange,
        allow,
    }))
}

impl Analysis {
    /// 長方形の下限で見た余裕。外周の並べ方が使える盤面では、その最小も引いたもの。
    fn arranged_room(&self) -> i32 {
        match &self.arrange {
            Some(arrange) => self.room.min(self.loose - arrange.least),
            None => self.room,
        }
    }
}

/// (長方形の下限の合計, 外周の下限の合計, 予算)。確定した正しい盤面では、どちらの下限も予算を超えない。検算用。
pub fn bounds_and_budget(board: &Board, answer: &AnswerModel) -> Option<(i32, i32, i32)> {
    let total = budget(board)?;
    let analysis = analyse(board, answer, false).ok()??;
    Some((total - analysis.room, total - analysis.hug_room, total))
}

/// 外周の並べ方まで入れた、長方形の側の下限。確定した正しい盤面では予算を超えない。検算用。
pub fn arranged_bound(board: &Board, answer: &AnswerModel) -> Option<i32> {
    let total = budget(board)?;
    let analysis = analyse(board, answer, true).ok()??;
    Some(total - analysis.arranged_room())
}

/// いまの盤面での余裕 (長方形の下限で見たもの, 外周の下限で見たもの)。
/// この手筋を回さない盤面と、すでに破綻している盤面では `None`。
pub fn rooms(board: &Board, answer: &AnswerModel, arranging: bool) -> Option<(i32, i32)> {
    if !root_slack(board).is_some_and(|slack| slack < ROOT_SLACK_LIMIT) {
        return None;
    }
    let analysis = analyse(board, answer, arranging).ok()??;
    Some((analysis.arranged_room(), analysis.hug_room))
}

/// 余裕の割り振り用: シマごとの長方形の下限と、長方形の下限で見た余裕(外周の並べ方も入れたもの)。
/// この手筋を回さない盤面では `Ok(None)`、すでに破綻していれば `Err`。
pub(crate) fn span_floors(board: &Board, answer: &AnswerModel, arranging: bool) -> Result<Option<(Vec<i32>, i32)>, ()> {
    if !root_slack(board).is_some_and(|slack| slack < ROOT_SLACK_LIMIT) {
        return Ok(None);
    }
    Ok(analyse(board, answer, arranging)?
        .map(|analysis| (analysis.islands.iter().map(|island| island.least).collect(), analysis.arranged_room())))
}

/// いまの盤面での勘定の中身。確認用。
pub struct Report {
    /// 予算(等式の右辺)。
    pub budget: i32,
    /// 外周に出るかべの辺の数の下限。
    pub rim: i32,
    /// 長方形の下限で見た余裕。
    pub room: i32,
    /// 外周の並べ方も入れた余裕。
    pub arranged_room: i32,
    /// 外周の下限で見た余裕。
    pub hug_room: i32,
    /// シマごとの (数字, 長方形の下限, 外周の下限)。
    pub islands: Vec<(i32, i32, i32)>,
}

pub fn report(board: &Board, answer: &AnswerModel) -> Option<Report> {
    let budget = budget(board)?;
    let analysis = analyse(board, answer, true).ok()??;
    Some(Report {
        budget,
        rim: analysis.rim,
        room: analysis.room,
        arranged_room: analysis.arranged_room(),
        hug_room: analysis.hug_room,
        islands: analysis
            .islands
            .iter()
            .map(|i| (i.size, i.least, i.hugs[ALL_CORNERS as usize]))
            .collect(),
    })
}

const NEVER: i32 = i32::MAX;

pub fn wall_count(answer: &mut AnswerMethods<'_>) -> Status {
    count_walls(answer, true)
}

/// 外周の並べ方を使わない版(比べるためのもの)。
pub fn wall_count_plain(answer: &mut AnswerMethods<'_>) -> Status {
    count_walls(answer, false)
}

fn count_walls(answer: &mut AnswerMethods<'_>, arranging: bool) -> Status {
    let board = answer.board;
    if !root_slack(board).is_some_and(|slack| slack < ROOT_SLACK_LIMIT) {
        return Status::Stopped;
    }
    let analysis = match analyse(board, answer.answer, arranging) {
        Err(()) => return Status::Broken,
        Ok(None) => return Status::Stopped,
        Ok(Some(analysis)) => analysis,
    };
    let count = board.cell_count();
    let room = analysis.room;
    let (cols, rows) = (board.cols as usize, board.rows as usize);
    let stride = cols + 1;
    // 外周の 4 辺(上・下・左・右)は、(タテ + ヨコ) の超過の段ごとに 1 次元の差分で持つ。
    let levels = room as usize + 1;
    let line = cols.max(rows) + 1;
    let mut marks = vec![0i32; stride * (rows + 1)];
    let mut edge_marks = vec![0i32; 4 * levels * line];
    let mut above = vec![0i32; stride];

    // シマごとに、余裕の内に収まる長方形を並べる。
    // cover[i][マス] = そのマスを含む長方形のうち、(タテ + ヨコ) の下限からの超過が最小のもの。
    // 超過が要るのは外周のマスだけなので、内側のマスは覆われていれば 0 にする。
    let mut cover: Vec<Vec<i32>> = Vec::with_capacity(analysis.islands.len());
    // かべにすると、そのシマに余裕の内の長方形が残らなくなるマス。
    let mut needed: Vec<usize> = Vec::new();
    for (i, (island, allow)) in analysis.islands.iter().zip(&analysis.allow).enumerate() {
        // 長方形が余裕の内に収まるか。外周の下限は、角の持ち方のどれかで勘定が合えばよい。
        let fits = |bounds: (i32, i32, i32, i32), m: &Measure, without: Option<&Without>| {
            let room = box_room(board, analysis.arrange.as_ref(), room, analysis.loose, i, bounds);
            if m.span > island.least + room || m.hug > allow[0] {
                return false;
            }
            m.corners == 0
                || corner_subsets(m.corners)
                    .any(|held| island.hug_with(board, bounds, without, held) <= allow[held as usize])
        };
        let fitting: Vec<((i32, i32, i32, i32), Measure)> = island
            .boxes
            .iter()
            .filter(|(bounds, m)| fits(*bounds, m, None))
            .copied()
            .collect();
        marks.fill(0);
        edge_marks.fill(0);
        let mut common: Option<(i32, i32, i32, i32)> = None;
        for &(bounds, m) in &fitting {
            common = Some(match common {
                None => bounds,
                Some(c) => (c.0.max(bounds.0), c.1.max(bounds.1), c.2.min(bounds.2), c.3.min(bounds.3)),
            });
            let (l, t, r, b) = (bounds.0 as usize, bounds.1 as usize, bounds.2 as usize + 1, bounds.3 as usize + 1);
            marks[t * stride + l] += 1;
            marks[t * stride + r] -= 1;
            marks[b * stride + l] -= 1;
            marks[b * stride + r] += 1;
            let level = (m.span - island.least) as usize;
            let touching = [(t == 0, l, r), (b == rows, l, r), (l == 0, t, b), (r == cols, t, b)];
            for (side, &(touches, from, to)) in touching.iter().enumerate() {
                if touches {
                    let base = (side * levels + level) * line;
                    edge_marks[base + from] += 1;
                    edge_marks[base + to] -= 1;
                }
            }
        }
        let mut least = vec![NEVER; count];
        above.fill(0);
        for y in 0..rows {
            let mut run = 0;
            for x in 0..cols {
                run += marks[y * stride + x];
                above[x] += run;
                if above[x] > 0 {
                    least[y * cols + x] = 0;
                }
            }
        }
        // 外周のマスを覆う長方形は、そのマスのある辺に必ず接している。
        // 超過の小さい段から足し上げて、初めて覆われた段を取る。
        for side in 0..4 {
            let len = if side < 2 { cols } else { rows };
            let cell = |at: usize| match side {
                0 => at,
                1 => (rows - 1) * cols + at,
                2 => at * cols,
                _ => at * cols + cols - 1,
            };
            for at in 0..len {
                least[cell(at)] = NEVER;
            }
            for level in 0..levels {
                let base = (side * levels + level) * line;
                let mut run = 0;
                for at in 0..len {
                    run += edge_marks[base + at];
                    if run > 0 && least[cell(at)] == NEVER {
                        least[cell(at)] = level as i32;
                    }
                }
            }
        }
        // どの長方形にも入っているマスだけが、取り除くと全部の長方形を潰しうる。
        if let Some(common) = common {
            for y in common.1..=common.3 {
                for x in common.0..=common.2 {
                    let index = board.index(x, y);
                    if !island.usable[index] || !answer.answer.is_unknown(index) {
                        continue;
                    }
                    // マスを取り除いて測りが良くなる長方形はないので、いま収まっているものだけ測り直せば足りる。
                    let without = island.without(board, index);
                    let survives = fitting.iter().any(|&(bounds, _)| {
                        island
                            .measure(board, bounds, Some(&without))
                            .is_some_and(|m| fits(bounds, &m, Some(&without)))
                    });
                    if !survives {
                        needed.push(index);
                    }
                }
            }
        }
        cover.push(least);
    }

    let mut ring_at = vec![usize::MAX; count];
    for (at, &index) in analysis.ring.iter().enumerate() {
        ring_at[index] = at;
    }
    let on_rim = |index: usize| ring_at[index] != usize::MAX;
    let rim_with = |index: usize, state: Rim| {
        rim_cost(board, &analysis.ring, &analysis.rim_states, Some((ring_at[index], state)))
    };

    let mut decided: Vec<(usize, CellState, &'static str)> = Vec::new();
    let unknown: Vec<usize> = (0..count).filter(|&index| answer.answer.is_unknown(index)).collect();
    for index in unknown {
        // 白にできるか: どれかのシマが、余裕の内に収まる長方形でこのマスを含められるか。
        let mut can_be_white = false;
        for (i, island) in analysis.islands.iter().enumerate() {
            if !island.usable[index] || cover[i][index] == NEVER {
                continue;
            }
            let extra = cover[i][index];
            // 外周のマスなら、そのシマのマスとして外周の勘定も動く。
            let rim_extra = if on_rim(index) {
                rim_with(index, Rim::Owned(i)) - analysis.rim
            } else {
                0
            };
            if extra + rim_extra <= room {
                can_be_white = true;
                break;
            }
        }
        // 外周のマスは、外周の並べ方でも見る: どのシマの弧にも入れられないなら白にできず、
        // かべにする並べ方がないならかべにできない。
        let (arranged_white, arranged_black) = match (&analysis.arrange, on_rim(index)) {
            (Some(arrange), true) => (
                arrange.white[ring_at[index]] <= analysis.loose,
                arrange.wall[ring_at[index]] <= analysis.loose,
            ),
            _ => (true, true),
        };
        can_be_white &= arranged_white;
        // かべにできるか: 外周に出るかべが増えすぎないか。
        let can_be_black =
            arranged_black && (!on_rim(index) || rim_with(index, Rim::Wall) - analysis.rim <= room);
        match (can_be_white, can_be_black) {
            (false, false) => return Status::Broken,
            (false, true) => decided.push((index, CellState::Black, WALL_COUNT_REACH)),
            (true, false) => decided.push((index, CellState::White, WALL_COUNT_RIM)),
            (true, true) => {}
        }
    }
    for index in needed {
        decided.push((index, CellState::White, WALL_COUNT_FILL));
    }

    // どの確定も同じ盤面から導いたものなので、まとめて置いてよい。
    let mut result = Status::Stopped;
    for (index, state, reason) in decided {
        result = merge_status(result, answer.set(index, state, reason));
        if result == Status::Broken {
            return result;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solution::validate_solution;

    fn board_with(cols: i32, rows: i32, clues: &[(i32, i32, i32)]) -> Board {
        let mut cells = vec![NO_CLUE; (cols * rows) as usize];
        for &(x, y, clue) in clues {
            cells[(y * cols + x) as usize] = clue;
        }
        Board::new(cols, rows, cells).unwrap()
    }

    #[test]
    fn the_smallest_span_is_the_squarest_box() {
        let expected = [(1, 2), (2, 3), (3, 4), (4, 4), (5, 5), (6, 5), (7, 6), (9, 6), (10, 7), (16, 8), (17, 9), (25, 10)];
        for (n, span) in expected {
            assert_eq!(smallest_span(n), span, "n = {n}");
        }
    }

    #[test]
    fn the_budget_counts_walls_and_the_board_edge() {
        // 7x7 の四隅に 9。かべは 13 マス、予算は 13 + 1 + 14 = 28。最も詰めて 4 x 6 = 24。
        let board = board_with(7, 7, &[(0, 0, 9), (6, 0, 9), (0, 6, 9), (6, 6, 9)]);
        assert_eq!(budget(&board), Some(28));
        assert_eq!(root_slack(&board), Some(4));
        // 外周で隣り合う数字のあいだに、かべが 1 マスずつ出る。余裕は残らない。
        let answer = AnswerModel::new(&board);
        assert_eq!(bounds_and_budget(&board, &answer), Some((28, 28, 28)));
    }

    #[test]
    fn not_used_when_a_clue_is_hidden() {
        assert_eq!(budget(&board_with(3, 3, &[(1, 1, UNKNOWN_CLUE)])), None);
        assert_eq!(budget(&board_with(1, 5, &[(0, 0, 2)])), None);
    }

    #[test]
    fn four_corner_islands_leave_a_cross_of_walls() {
        // 余裕 0。どのシマも 3x3 に入るしかないので、まんなかの行と列はかべ。
        let board = board_with(7, 7, &[(0, 0, 9), (6, 0, 9), (0, 6, 9), (6, 6, 9)]);
        let mut answer = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(wall_count(&mut methods), Status::Advanced);
        for i in 0..7 {
            assert!(answer.is_black(board.index(3, i)), "列 3 の {i}");
            assert!(answer.is_black(board.index(i, 3)), "行 3 の {i}");
        }
        // 3x3 をちょうど使い切るので、シマのマスは全部白。
        for (x, y) in [(1, 1), (2, 2), (5, 0), (0, 5), (4, 4)] {
            assert!(answer.is_white(board.index(x, y)), "({x}, {y})");
        }
        assert!(answer.is_complete());
        assert!(validate_solution(&board, &answer).is_empty());
    }

    #[test]
    fn a_wall_on_the_rim_uses_up_the_room() {
        // 4x3 の左上に 6、右下に 2。かべは 4 マス、予算は 4 + 1 + 7 = 12。
        // 6 は 2x3(5)、2 は 1x2(3)、外周で隣り合うので かべが 2 か所。長方形の下限は 10。
        let board = board_with(4, 3, &[(0, 0, 6), (3, 2, 2)]);
        let answer = AnswerModel::new(&board);
        assert_eq!(bounds_and_budget(&board, &answer).map(|b| (b.0, b.2)), Some((10, 12)));
        // 外周の並べ方: 6 と 2 のあいだは 2 か所とも 1 マスでは足りない(2 が 1x2 で外周に 2 マス、
        // 6 が 2x3 で 4 マス。外周 10 マスの残り 4 マスがかべ)。予算ちょうどになる。
        assert_eq!(arranged_bound(&board, &answer), Some(12));
    }

    #[test]
    fn too_many_rim_walls_is_a_contradiction() {
        let board = board_with(7, 7, &[(0, 0, 9), (6, 0, 9), (0, 6, 9), (6, 6, 9)]);
        let mut answer = AnswerModel::new(&board);
        // 上の辺にかべを 2 マス。余裕 0 なので 1 マスまで。
        answer.set(board.index(2, 0), CellState::Black).unwrap();
        answer.set(board.index(4, 0), CellState::Black).unwrap();
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(wall_count(&mut methods), Status::Broken);
    }

    #[test]
    fn islands_away_from_the_rim_still_hug_their_corners() {
        // 7x7、数字は角から 1 マス内側。かべは 13 = 横 + 縦 - 1 マスしかないので、
        // 4 つのシマはそれぞれ角を含む階段形。角と数字のあいだは白。
        let board = board_with(7, 7, &[(1, 1, 9), (5, 1, 9), (1, 5, 9), (5, 5, 9)]);
        let answer = AnswerModel::new(&board);
        // 外周の下限は予算ちょうど。長方形の下限には余裕が 4 残る。
        assert_eq!(bounds_and_budget(&board, &answer), Some((24, 28, 28)));
        assert_eq!(arranged_bound(&board, &answer), Some(28));
        let mut answer = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(wall_count(&mut methods), Status::Advanced);
        for (x, y) in [(0, 0), (1, 0), (0, 1), (6, 0), (6, 1), (5, 0), (0, 6), (6, 6), (5, 6)] {
            assert!(answer.is_white(board.index(x, y)), "({x}, {y})");
        }
        // 外周の並べ方で長方形の側も予算ちょうどと分かるので、どのシマも 3x3 に詰まる。
        assert!(answer.is_complete());
        assert!(validate_solution(&board, &answer).is_empty());
    }

    #[test]
    fn a_band_along_the_rim_takes_two_corners() {
        // 6x6。答えは、上の 2 行が 12 のシマ、3 行めがかべ、左下に 2x3 の 6、右下に 3x3 の 9。
        // かべは 9 = 横 + 縦 - 3 マスしかない。外周の勘定が合うのは、12 が行を 2 本まるごと埋めて
        // 上の角を 2 つとも持ち、6 と 9 が下の角を 1 つずつ持つ割り振りだけ。
        let board = board_with(6, 6, &[(2, 1, 12), (1, 4, 6), (4, 4, 9)]);
        assert_eq!(budget(&board), Some(22));
        let answer = AnswerModel::new(&board);
        // 長方形の下限は 3x4・2x3・3x3 の 18 で余裕が 4 残る。外周の下限は予算ちょうど。
        assert_eq!(bounds_and_budget(&board, &answer), Some((18, 22, 22)));
        assert_eq!(arranged_bound(&board, &answer), Some(22));
        let mut answer = AnswerModel::new(&board);
        loop {
            let mut methods = AnswerMethods::new(&board, &mut answer, None);
            match wall_count(&mut methods) {
                Status::Advanced => {}
                Status::Stopped => break,
                Status::Broken => panic!("正しい盤面が破綻と判定された"),
            }
        }
        for x in 0..6 {
            assert!(answer.is_white(board.index(x, 0)), "行 0 の {x}");
            assert!(answer.is_white(board.index(x, 1)), "行 1 の {x}");
            assert!(answer.is_black(board.index(x, 2)), "行 2 の {x}");
        }
        assert!(answer.is_complete());
        assert!(validate_solution(&board, &answer).is_empty());
    }

    #[test]
    fn the_rim_arrangement_counts_the_walls_between_islands() {
        // 6x6。数字は 5 つで、4・9・4・3 は外周から 1 マス内側。外周に確定したシマは 2 だけなので、
        // 外周のかべは「確定したシマのあいだ」では 1 つも数えられない。
        let board = board_with(6, 6, &[(1, 1, 4), (3, 2, 9), (1, 3, 4), (3, 4, 3), (5, 5, 2)]);
        assert_eq!(budget(&board), Some(27));
        let answer = AnswerModel::new(&board);
        // 長方形の下限は 4 + 6 + 4 + 4 + 3 = 21 で余裕 6、外周の下限でも余裕 1。
        assert_eq!(bounds_and_budget(&board, &answer), Some((21, 26, 27)));
        // 外周を 1 周して並べると、シマが外周に出るぶんのふくらみと、あいだのかべで予算ちょうど。
        assert_eq!(arranged_bound(&board, &answer), Some(27));
        // 並べ方を使うと、1 回で決まるマスが大きく増える。
        let unknown = |answer: &AnswerModel| (0..board.cell_count()).filter(|&index| answer.is_unknown(index)).count();
        let mut plain = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut plain, None);
        wall_count_plain(&mut methods);
        let mut answer = AnswerModel::new(&board);
        let mut methods = AnswerMethods::new(&board, &mut answer, None);
        assert_eq!(wall_count(&mut methods), Status::Advanced);
        assert!(unknown(&answer) + 10 <= unknown(&plain), "{} と {}", unknown(&answer), unknown(&plain));
    }

    #[test]
    fn an_arc_is_counted_with_a_box_that_holds_the_island() {
        // 自前の 6x6。12 のシマ(数字は左から 5 列目・上から 5 行目)が、下の辺の左端の 2 マスを弧に取るとき、
        // 数字と弧を囲む長方形は 5x2 で 10 マスしかなく、12 マスは入りきらない。
        // 弧の費用は、数字と弧を含み、12 マスが入りきる長方形のうちの最小(タテ + ヨコ = 10)で数える。
        let board = board_with(6, 6, &[(1, 0, 3), (2, 1, 1), (1, 3, 4), (3, 3, 1), (4, 4, 12)]);
        assert_eq!(budget(&board), Some(28));
        let answer = AnswerModel::new(&board);
        assert_eq!(bounds_and_budget(&board, &answer), Some((21, 27, 28)));
        // 数字と弧を囲む長方形だけで数えると 25。
        assert_eq!(arranged_bound(&board, &answer), Some(26));
        // 答え(唯一解)では予算を超えない。
        let found = crate::search::count_solutions(&board, 2, 2_000_000);
        assert!(!found.aborted && found.solutions.len() == 1);
        assert!(arranged_bound(&board, &found.solutions[0]).is_some_and(|bound| bound <= 28));
    }

    #[test]
    fn a_long_thin_board_skips_the_arrangement() {
        // 2 行 600 列。上の行に 1 つおきに 1 を置くと、シマ 300 個 × 外周 1,200 マスで、並べ方の表が大きくなりすぎる。
        // その盤面では並べ方を使わず、残りの勘定だけを返す。
        let clues: Vec<(i32, i32, i32)> = (0..300).map(|i| (2 * i, 0, 1)).collect();
        let board = board_with(600, 2, &clues);
        let answer = AnswerModel::new(&board);
        let report = report(&board, &answer).expect("勘定が出る");
        assert_eq!(report.arranged_room, report.room);
    }

    #[test]
    fn a_corner_can_go_to_only_one_island() {
        // 6x6。左上の 3 は、左上の角を持てば外周の勘定が 0、持てなければ 2 以上。
        // 上の 8 は、上の行をまるごと埋めれば -1 だが、それには左上の角も要る。
        // シマごとの最小を足すだけだと -1 + 0 で余裕が 1 残るように見える。
        // 角はどちらか一方にしか入らないので、本当の下限は 0 で、予算ちょうど。
        let board = board_with(6, 6, &[(0, 2, 3), (2, 0, 8), (3, 4, 12), (0, 4, 2)]);
        let answer = AnswerModel::new(&board);
        assert_eq!(bounds_and_budget(&board, &answer), Some((23, 24, 24)));
        let mut answer = AnswerModel::new(&board);
        loop {
            let mut methods = AnswerMethods::new(&board, &mut answer, None);
            match wall_count(&mut methods) {
                Status::Advanced => {}
                Status::Stopped => break,
                Status::Broken => panic!("正しい盤面が破綻と判定された"),
            }
        }
        // 3 が左上の角を持ち、8 は右上の 2x4 に、12 は右下の 3x4 に詰まる。
        for (x, y) in [(0, 0), (0, 1), (5, 0), (5, 1), (2, 1), (5, 5), (2, 3), (0, 5)] {
            assert!(answer.is_white(board.index(x, y)), "({x}, {y})");
        }
        for (x, y) in [(1, 0), (1, 1), (0, 3), (2, 2), (5, 2), (1, 5)] {
            assert!(answer.is_black(board.index(x, y)), "({x}, {y})");
        }
        assert!(answer.is_complete());
        assert!(validate_solution(&board, &answer).is_empty());
    }

    /// 乱数で作った正しい盤面で、等式そのものと、途中の盤面からの確定が答えに合うことを確かめる。
    #[test]
    fn sound_on_random_valid_boards() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut checked, mut fired) = (0, 0);
        for round in 0..120_000 {
            let cols = 2 + (round % 5) as i32;
            let rows = 2 + ((round / 5) % 4) as i32;
            let n = (cols * rows) as usize;
            let bits = next();
            // 白を多めにする(かべが少ない盤面で効く手筋なので)
            let white: Vec<bool> = (0..n).map(|i| (bits >> (2 * i)) & 3 != 0).collect();
            let shape = Board::new(cols, rows, vec![NO_CLUE; n]).unwrap();
            let mut clues = vec![NO_CLUE; n];
            let mut seen = vec![false; n];
            for start in 0..n {
                if !white[start] || seen[start] {
                    continue;
                }
                let mut stack = vec![start];
                let mut cells = Vec::new();
                seen[start] = true;
                while let Some(cell) = stack.pop() {
                    cells.push(cell);
                    for next_cell in shape.neighbours(cell) {
                        if white[next_cell] && !seen[next_cell] {
                            seen[next_cell] = true;
                            stack.push(next_cell);
                        }
                    }
                }
                // 数字はシマのどこか 1 マスに置く
                let at = cells[(next() % cells.len() as u64) as usize];
                clues[at] = cells.len() as i32;
            }
            let board = Board::new(cols, rows, clues).unwrap();
            let mut full = AnswerModel::new(&board);
            for (index, &is_white) in white.iter().enumerate() {
                let state = if is_white { CellState::White } else { CellState::Black };
                full.set(index, state).unwrap();
            }
            if !validate_solution(&board, &full).is_empty() {
                continue;
            }
            let Some(total) = budget(&board) else {
                continue;
            };

            // 等式: シマの周りの長さの半分の合計 + 外周のかべの辺 + かべの輪 = 予算
            let (mut perimeter, mut rim, mut walls, mut touching) = (0, 0, 0, 0);
            for index in 0..n {
                let (x, y) = board.position(index);
                let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                if white[index] {
                    perimeter += around
                        .iter()
                        .filter(|&&(ax, ay)| !board.in_board(ax, ay) || !white[board.index(ax, ay)])
                        .count() as i32;
                } else {
                    walls += 1;
                    rim += rim_edges(&board, index);
                    touching += [(x + 1, y), (x, y + 1)]
                        .iter()
                        .filter(|&&(ax, ay)| board.in_board(ax, ay) && !white[board.index(ax, ay)])
                        .count() as i32;
                }
            }
            let loops = touching - walls + 1;
            assert_eq!(perimeter % 2, 0);
            assert_eq!(perimeter / 2 + rim + loops, total, "{cols}x{rows} {white:?}");

            // 正しい盤面では下限が予算を超えない
            let (boxes, hugs, _) = bounds_and_budget(&board, &full).expect("正しい盤面が破綻と判定された");
            assert!(boxes <= total && hugs <= total, "{cols}x{rows} {white:?}");
            let arranged = arranged_bound(&board, &full).expect("正しい盤面が破綻と判定された");
            assert!(boxes <= arranged && arranged <= total, "{cols}x{rows} {white:?}");
            let blank = AnswerModel::new(&board);
            let arranged = arranged_bound(&board, &blank).expect("正しい盤面が破綻と判定された");
            assert!(arranged <= total, "{cols}x{rows} {white:?}");

            // マスを一部だけ明かした盤面から手筋を回し、確定が答えに合うか
            for _ in 0..4 {
                let mask = next();
                let mut partial = AnswerModel::new(&board);
                for index in 0..n {
                    if (mask >> index) & 3 == 0 && partial.is_unknown(index) {
                        partial.set(index, full.get(index)).unwrap();
                    }
                }
                let before = partial.clone();
                let mut methods = AnswerMethods::new(&board, &mut partial, None);
                let status = wall_count(&mut methods);
                assert_ne!(status, Status::Broken, "{cols}x{rows} {white:?} {:?}", before.cells());
                for index in 0..n {
                    if !partial.is_unknown(index) {
                        assert_eq!(
                            partial.get(index),
                            full.get(index),
                            "{cols}x{rows} マス {index} {white:?} {:?}",
                            before.cells()
                        );
                    }
                }
                if status == Status::Advanced {
                    fired += 1;
                }
                checked += 1;

                // シマを囲む長方形の本当の (タテ + ヨコ) を下限・上限に置いても、確定は答えに合う。
                let mut limited = before.clone();
                for (i, &(clue, _)) in board.clue_cells().iter().enumerate() {
                    let mut seen = vec![false; n];
                    let mut stack = vec![clue];
                    seen[clue] = true;
                    let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                    while let Some(cell) = stack.pop() {
                        let (x, y) = board.position(cell);
                        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                        for near in board.neighbours(cell) {
                            if white[near] && !seen[near] {
                                seen[near] = true;
                                stack.push(near);
                            }
                        }
                    }
                    let span = b.2 - b.0 + 1 + b.3 - b.1 + 1;
                    limited.raise_span_floor(i, span);
                    limited.lower_span_cap(i, span);
                }
                let mut methods = AnswerMethods::new(&board, &mut limited, None);
                let status = wall_count(&mut methods);
                assert_ne!(status, Status::Broken, "{cols}x{rows} {white:?} {:?}", before.cells());
                for index in 0..n {
                    if !limited.is_unknown(index) {
                        assert_eq!(limited.get(index), full.get(index), "{cols}x{rows} マス {index} {white:?}");
                    }
                }
                // 上限 1 を置くと破綻する(いちばん小さい 1×1 の長方形でも タテ + ヨコ は 2)。
                let mut wrong = before.clone();
                wrong.lower_span_cap(0, 1);
                let mut methods = AnswerMethods::new(&board, &mut wrong, None);
                if root_slack(&board).is_some_and(|slack| slack < ROOT_SLACK_LIMIT) {
                    assert_eq!(wall_count(&mut methods), Status::Broken, "{cols}x{rows} {white:?}");
                }
            }
        }
        assert!(checked > 2_000, "正しい盤面が {checked} 個しか作れなかった");
        assert!(fired > 200, "手筋が {fired} 回しか発火しなかった");
    }
    #[test]
    fn sound_on_boards_grown_from_a_wall_tree() {
        // かべを 1 マスから木の形に伸ばして作った盤面。かべが少なく、シマが大きく、外周に並ぶ。
        // 数字はなるべく外周から離して置く(外周の並べ方が働く形)。
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut checked, mut fired, mut tight) = (0, 0, 0);
        for round in 0..12_000u64 {
            let cols = 5 + (round % 4) as i32;
            let rows = 5 + ((round / 4) % 4) as i32;
            let n = (cols * rows) as usize;
            let shape = Board::new(cols, rows, vec![NO_CLUE; n]).unwrap();
            let target = (cols + rows - 3) as usize + (next() % 8) as usize;
            let mut white = vec![true; n];
            let mut walls = vec![(next() % n as u64) as usize];
            white[walls[0]] = false;
            for _ in 0..40 * target {
                if walls.len() >= target {
                    break;
                }
                let from = walls[(next() % walls.len() as u64) as usize];
                let around = shape.neighbours(from);
                let cell = around[(next() % around.len() as u64) as usize];
                if !white[cell] {
                    continue;
                }
                white[cell] = false;
                let (x, y) = shape.position(cell);
                let square = (x - 1..=x).any(|left| {
                    (y - 1..=y).any(|top| {
                        [(left, top), (left + 1, top), (left, top + 1), (left + 1, top + 1)]
                            .iter()
                            .all(|&(ax, ay)| shape.in_board(ax, ay) && !white[shape.index(ax, ay)])
                    })
                });
                if square {
                    white[cell] = true;
                } else {
                    walls.push(cell);
                }
            }
            let mut clues = vec![NO_CLUE; n];
            let mut seen = vec![false; n];
            for start in 0..n {
                if !white[start] || seen[start] {
                    continue;
                }
                let mut stack = vec![start];
                let mut cells = Vec::new();
                seen[start] = true;
                while let Some(cell) = stack.pop() {
                    cells.push(cell);
                    for next_cell in shape.neighbours(cell) {
                        if white[next_cell] && !seen[next_cell] {
                            seen[next_cell] = true;
                            stack.push(next_cell);
                        }
                    }
                }
                let inner: Vec<usize> = cells.iter().copied().filter(|&cell| rim_edges(&shape, cell) == 0).collect();
                let pool = if inner.is_empty() || next() % 4 == 0 { &cells } else { &inner };
                clues[pool[(next() % pool.len() as u64) as usize]] = cells.len() as i32;
            }
            let board = Board::new(cols, rows, clues).unwrap();
            let mut full = AnswerModel::new(&board);
            for (index, &is_white) in white.iter().enumerate() {
                let state = if is_white { CellState::White } else { CellState::Black };
                full.set(index, state).unwrap();
            }
            if !validate_solution(&board, &full).is_empty() {
                continue;
            }
            let Some(total) = budget(&board) else {
                continue;
            };
            if !root_slack(&board).is_some_and(|slack| slack < ROOT_SLACK_LIMIT) {
                continue;
            }
            for answer in [&full, &AnswerModel::new(&board)] {
                let arranged = arranged_bound(&board, answer).expect("正しい盤面が破綻と判定された");
                assert!(arranged <= total, "{cols}x{rows} {white:?}");
                tight += i32::from(arranged == total);
            }
            // マスを一部だけ明かした盤面から、止まるまで手筋を回す
            for reveal in [0u64, 7, 3, 1] {
                let mut partial = AnswerModel::new(&board);
                for index in 0..n {
                    if reveal != 0 && next() % 8 < reveal && partial.is_unknown(index) {
                        partial.set(index, full.get(index)).unwrap();
                    }
                }
                let before = partial.clone();
                for _ in 0..8 {
                    let mut methods = AnswerMethods::new(&board, &mut partial, None);
                    let status = wall_count(&mut methods);
                    assert_ne!(status, Status::Broken, "{cols}x{rows} {white:?} {:?}", before.cells());
                    if status != Status::Advanced {
                        break;
                    }
                    fired += 1;
                }
                for index in 0..n {
                    if !partial.is_unknown(index) {
                        assert_eq!(
                            partial.get(index),
                            full.get(index),
                            "{cols}x{rows} マス {index} {white:?} {:?}",
                            before.cells()
                        );
                    }
                }
                checked += 1;
            }
        }
        assert!(checked > 10_000, "正しい盤面が {checked} 個しか作れなかった");
        assert!(fired > 5_000, "手筋が {fired} 回しか発火しなかった");
        assert!(tight > 500, "下限が予算ちょうどになった盤面が {tight} 個しかなかった");
    }
}
