//! 難易度スコア。整数演算だけで作る。
//!
//! へやわけでは「どの段階まで要ったか」を主軸にしない。主軸にするのは
//! **各段階の手筋が止まった時点で、盤面がどれだけ残っていたか**。
//!
//! ```text
//! DP = BASE + Σ 段階の重み × L(その段階が止まった時点の未確定マス数)
//!           + 盤面の広さ・数字の合計の重み × L(…) − 部屋の数・数字の数の重み × L(…)
//! L(n) = log2(1 + n) × 256
//! ```
//!
//! 段階が 12 まであると、到達した段階そのものは難しさをあまり分けない(段階 5・6・7 に
//! 全体の 73% が入り、申告の平均は ★2.75・2.88・2.99 でほとんど重なる)。同じ段階 7 でも、
//! 基本手筋でほぼ埋まって最後の数マスだけ場合分けが要る問題と、基本手筋では何も決まらない
//! 問題がある。止まった時点の残りマス数はこの違いを見ている。
//!
//! puzsq 6,931 問での比較(2026-12-20。交差検証は重みも境界も fold ごとに当てはめ直す):
//!
//! | 式 | 順位相関 | ★の一致 | 5-fold CV |
//! |---|---:|---:|---:|
//! | 段階が主、手間が従(以前の式) | 0.572 | 59.8% | 59.3% |
//! | 段階が主、下の式の値が従 | 0.615 | 62.4% | 61.9% |
//! | **残りマス数と盤面の足し合わせ(この式)** | **0.737** | **65.0%** | **64.7%** |
//!
//! 重みは `fit_weights.py` が出す(非負の最小二乗)。単位は ★1 つ = 1,000,000。

use crate::board::Board;
use crate::reasons::{ROOM_PENALTY_BLACK, ROOM_PENALTY_WHITE};
use crate::solver::{SolveOutcome, SolveStatus, TIER_COUNT};

/// 難易度モデルの版。手筋セットや重みを変えたら上げる。
/// 2: 段階を 9 段 + 仮置き 4 段に組み直した(2026-12-20)。
/// 3: 段階を 12 段にし、式を残りマス数と盤面の足し合わせに替えた(2026-12-20)。
/// 4: 最大充填の型で解ける問題を、下限つきで割り引いた(2026-12-20)。
pub const DIFFICULTY_VERSION: u32 = 10;

/// 段階 n の手筋が止まった時点の未確定マス数にかける重み(添字は n − 1)。
///
/// 効くのは段階 2(小部屋の置き方まで)・4(分断禁まで = 基本手筋)・5(大部屋と部屋の外)・
/// 8(行ごとの列挙)。段階 1・7 は隣の段階とほぼ同じ値になるので 0 になった。
/// 段階 12 は、コーパスに止まる問題がないので当てはめられない。段階 11 と同じにしてある。
pub const STALL_WEIGHTS: [i32; TIER_COUNT as usize] =
    [0, 420, 35, 478, 177, 95, 0, 235, 59, 60, 42, 42];

/// 盤面のマス数。広い盤面は難しい。
pub const CELLS_WEIGHT: i32 = 837;
/// 部屋の数字の合計。黒が多いほど難しい。
pub const CLUE_SUM_WEIGHT: i32 = 509;
/// 部屋の数。多いほどやさしい(引く)。
pub const ROOMS_WEIGHT: i32 = 436;
/// 数字のある部屋の数。手がかりが多いほどやさしい(引く)。
pub const CLUED_WEIGHT: i32 = 1047;

pub const BASE: i32 = 522_781;

/// 仮置きが要った問題の下限。レーティング 4.5 の境界に置く。
///
/// コーパスには仮置きの要る問題がないので、当てはめではなく決めごと。盤面全体の列挙まで
/// 使っても決まらなかった問題は ★5 として扱う。
pub const TRIAL_FLOOR: i32 = 4_848_485;
/// 仮置きの段階 1 つぶんの上乗せ。
pub const TRIAL_STEP: i32 = 300_000;

pub const MAX_DIFFICULTY: i32 = 6_499_999;

/// 最大充填の型で解ける問題の下限。★4 の下端(レーティング 3.5 の境界)に置く。
///
/// 数字のある部屋が 1 つだけで、その部屋に「格子点を無駄にできない」勘定が効く問題は、
/// 大部屋に入る黒の最大数とその並べ方を知っていれば、盤面の広さに関係なくすぐ埋まる。
/// 上の式は「段階 8 まで全マスが残っていた」と数えるので、こういう問題をいちばん難しい側に
/// 置いていた(推定の上位 4 問のうち 3 問)。
///
/// puzsq のコメントに書かれた解答時間で確かめた(2026-12-20、`testdata/times.tsv`)。
/// 該当する 15 問のうち時間のある 13 問は中央 67 秒・0.26 秒/マスで、申告 ★2 の中央(53 秒)に
/// 近い。数字が 1 つでも勘定が出ない段階 8 以上の 31 問は 1.86 秒/マス。勘定が出ても数字の
/// ある部屋が 2 つ以上の段階 8 の 7 問は中央 244 秒で、こちらは割り引かない。
///
/// 型を知っていること自体が要るので、★4 の下端より下には下げない(申告は ★4 が 9 問、
/// ★5 が 5 問、★3 が 1 問)。下限を超えたぶんは `PATTERN_SHARE` 分の 1 だけ残す。
/// 残す割合は当てはめではなく決めごと。
pub const PATTERN_FLOOR: i32 = 3_416_985;
pub const PATTERN_SHARE: i32 = 4;

/// スコアを puzzle-square の 1〜5 に写すアンカー。`[スコア, レーティング×100]`。
///
/// 較正(2026-12-20、puzsq 6,931 問)。境界は「四捨五入で申告と一致する数を最大化する
/// 単調な境界」を区間 DP で求めたもの(`calibrate.py`)。
///
/// 出力は 0.50〜5.49 で、これは四捨五入すると 1〜5 になる区間そのもの。
/// 小数は「バンドの中のどのあたりか」であって、細かい評価として読むものではない。
///
/// ★5 と表示されるのは 29 問で、申告 ★5 の 223 問のうち 22 問しか拾わない。境界を
/// 下げれば拾えるが、そのぶん ★4 を ★5 と表示する。申告 ★5 かどうかの見分け(AUC 0.938)は、
/// 手筋ごとの回数や時間まで使った勾配ブースティングと同じで、これ以上はこの特徴では出ない。
///
/// レーティングは 100 倍の整数で持つ。補間を整数演算で閉じるため。
const PUZSQ_RATING_POINTS: [(i32, i32); 6] = [
    (0, 50),
    (1_618_281, 150),
    (2_571_821, 250),
    (PATTERN_FLOOR, 350),
    (TRIAL_FLOOR, 450),
    (MAX_DIFFICULTY, 549),
];

/// puzzle-square の 1〜5 での評価。100 倍の整数なので、273 は 2.73。
pub fn puzsq_rating_hundredths(score: i32) -> i32 {
    let points = PUZSQ_RATING_POINTS;
    if score <= points[0].0 {
        return points[0].1;
    }
    let last = points[points.len() - 1];
    if score >= last.0 {
        return last.1;
    }
    for i in 1..points.len() {
        let (x1, y1) = points[i];
        if score < x1 {
            let (x0, y0) = points[i - 1];
            let span = x1 - x0;
            if span <= 0 {
                return y1;
            }
            let rise = i64::from(score - x0) * i64::from(y1 - y0) * 2 + i64::from(span);
            return y0 + (rise / (2 * i64::from(span))) as i32;
        }
    }
    last.1
}

/// `log2(1 + n)` の 256 倍。2 のべきの間は直線でつなぐ。
///
/// 浮動小数点を使わないので、どの言語で書いても同じ値になる。
pub fn log_units(n: i32) -> i32 {
    let value = n.max(0) as u64 + 1;
    let power = 63 - u64::from(value.leading_zeros());
    (power * 256 + (((value - (1 << power)) << 8) >> power)) as i32
}

/// スコアの内訳の 1 行。
#[derive(Clone, Debug)]
pub struct Term {
    pub label: String,
    /// マス数・部屋の数など、数えた値。
    pub count: i32,
    /// スコアへの寄与(引く項は負)。
    pub points: i32,
}

const TIER_LABELS: [&str; TIER_COUNT as usize] = [
    "数字と黒の隣",
    "小部屋の置き方",
    "3 連続禁",
    "分断禁",
    "大部屋と部屋の外",
    "部屋の場合分け",
    "窓の場合分け",
    "行ごとの列挙",
    "置き方の総当たり",
    "盤面全体の勘定",
    "幅 6 の帯",
    "全盤と広い帯",
];

/// 仮置きの上乗せを除いた、スコアの内訳。
pub fn terms(board: &Board, outcome: &SolveOutcome) -> Vec<Term> {
    let mut rows = Vec::new();
    for (tier, &count) in outcome.stats.stall.iter().enumerate() {
        let points = STALL_WEIGHTS[tier] * log_units(count);
        if points != 0 {
            rows.push(Term {
                label: format!("段階 {}({})で止まった時点の残り", tier + 1, TIER_LABELS[tier]),
                count,
                points,
            });
        }
    }
    let clued = board.clue_rooms();
    let clue_sum: i32 = clued.iter().map(|&(_, n)| n).sum();
    let shape = [
        ("盤面のマス数", board.cell_count() as i32, CELLS_WEIGHT),
        ("数字の合計", clue_sum, CLUE_SUM_WEIGHT),
        ("部屋の数", board.rooms.len() as i32, -ROOMS_WEIGHT),
        ("数字のある部屋の数", clued.len() as i32, -CLUED_WEIGHT),
    ];
    for (label, count, weight) in shape {
        rows.push(Term {
            label: label.to_string(),
            count,
            points: weight * log_units(count),
        });
    }
    rows
}

/// 最大充填の型で解ける問題か。数字のある部屋が 1 つだけで、その部屋に格子点の勘定が効き、
/// 仮置きなしで解けたもの。
pub fn is_packing_pattern(board: &Board, outcome: &SolveOutcome) -> bool {
    let fired = |reason| outcome.recorder.counts.get(reason).copied().unwrap_or(0) > 0;
    outcome.level <= TIER_COUNT
        && board.clue_rooms().len() == 1
        && (fired(ROOM_PENALTY_BLACK) || fired(ROOM_PENALTY_WHITE))
}

/// 型の割り引き。下限を超えたぶんを `PATTERN_SHARE` 分の 1 にする。
fn pattern_discount(score: i32) -> i32 {
    if score <= PATTERN_FLOOR {
        score
    } else {
        PATTERN_FLOOR + (score - PATTERN_FLOOR) / PATTERN_SHARE
    }
}

pub fn difficulty(board: &Board, outcome: &SolveOutcome) -> i32 {
    if outcome.status == SolveStatus::Broken {
        return 0;
    }
    let sum: i32 = terms(board, outcome).iter().map(|term| term.points).sum();
    let mut score = (BASE + sum).max(0);
    if is_packing_pattern(board, outcome) {
        score = pattern_discount(score);
    }
    if outcome.level > TIER_COUNT {
        score = score.max(TRIAL_FLOOR) + i32::from(outcome.level - TIER_COUNT) * TRIAL_STEP;
    }
    score.min(MAX_DIFFICULTY)
}

pub fn format_breakdown(board: &Board, outcome: &SolveOutcome) -> String {
    let mut out = format!("BREAKDOWN\n  要った読みの段階\t{}\n", outcome.level);
    out.push_str(&format!("  基準\t-\t{BASE}\n"));
    for term in terms(board, outcome) {
        out.push_str(&format!("  {}\t{}\t{:+}\n", term.label, term.count, term.points));
    }
    if is_packing_pattern(board, outcome) {
        let sum: i32 = terms(board, outcome).iter().map(|term| term.points).sum();
        let plain = (BASE + sum).max(0);
        out.push_str(&format!(
            "  最大充填の型\t下限 {PATTERN_FLOOR}、超えたぶんの 1/{PATTERN_SHARE}\t{:+}\n",
            pattern_discount(plain) - plain
        ));
    }
    if outcome.level > TIER_COUNT {
        out.push_str(&format!(
            "  仮置き\t{} 回(入れ子 {} 回)\t下限 {TRIAL_FLOOR} + {}\n",
            outcome.stats.deductions,
            outcome.stats.nested_deductions,
            i32::from(outcome.level - TIER_COUNT) * TRIAL_STEP
        ));
    }
    let mut rows: Vec<(&str, i32)> = outcome
        .recorder
        .counts
        .iter()
        .map(|(&reason, &count)| (reason, count))
        .collect();
    rows.sort_by_key(|&(reason, _)| reason);
    out.push_str("  手筋ごとの確定マス数(スコアには入れない)\n");
    for (reason, count) in rows {
        out.push_str(&format!("    {reason}\t{count}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::{run_all, SolveOptions};

    #[test]
    fn log_units_joins_powers_of_two_with_straight_lines() {
        assert_eq!(log_units(0), 0);
        assert_eq!(log_units(1), 256);
        assert_eq!(log_units(2), 256 + 128);
        assert_eq!(log_units(3), 512);
        assert_eq!(log_units(255), 8 * 256);
        assert_eq!(log_units(-5), 0);
    }

    /// すぐ解ける小さな盤面は ★1 に入る。
    #[test]
    fn a_trivial_board_rates_one_star() {
        let board = Board::new(2, 1, vec![false], vec![], vec![Some(0)]).unwrap();
        let outcome = run_all(&board, SolveOptions::default());
        let score = difficulty(&board, &outcome);
        assert!(score < PUZSQ_RATING_POINTS[1].0, "{score}");
        assert!(puzsq_rating_hundredths(score) < 150);
    }

    /// 型と数えるのは、数字のある部屋が 1 つ・格子点の勘定が出た・仮置きなし、の 3 つが
    /// そろったときだけ。
    #[test]
    fn a_packing_pattern_needs_one_clued_room_and_the_lattice_count() {
        let one = Board::new(2, 1, vec![false], vec![], vec![Some(0)]).unwrap();
        let mut outcome = run_all(&one, SolveOptions::default());
        assert!(!is_packing_pattern(&one, &outcome));
        outcome.recorder.counts.insert(ROOM_PENALTY_WHITE, 2);
        assert!(is_packing_pattern(&one, &outcome));
        let plain = BASE + terms(&one, &outcome).iter().map(|t| t.points).sum::<i32>();
        assert_eq!(difficulty(&one, &outcome), pattern_discount(plain.max(0)));
        outcome.level = TIER_COUNT + 1;
        assert!(!is_packing_pattern(&one, &outcome));

        let two = Board::new(2, 1, vec![true], vec![], vec![Some(0), Some(0)]).unwrap();
        let mut outcome = run_all(&two, SolveOptions::default());
        outcome.recorder.counts.insert(ROOM_PENALTY_BLACK, 1);
        assert!(!is_packing_pattern(&two, &outcome));
    }

    #[test]
    fn the_pattern_discount_keeps_the_floor_and_the_order() {
        assert_eq!(pattern_discount(PATTERN_FLOOR - 1), PATTERN_FLOOR - 1);
        assert_eq!(pattern_discount(PATTERN_FLOOR), PATTERN_FLOOR);
        assert_eq!(pattern_discount(PATTERN_FLOOR + 400), PATTERN_FLOOR + 100);
        assert!(pattern_discount(MAX_DIFFICULTY) < TRIAL_FLOOR);
    }

    #[test]
    fn rating_is_monotone_and_stays_in_range() {
        let mut last = 0;
        for score in (0..=MAX_DIFFICULTY + 100_000).step_by(50_000) {
            let rating = puzsq_rating_hundredths(score);
            assert!((50..=549).contains(&rating) && rating >= last, "{score} {rating}");
            last = rating;
        }
    }
}
