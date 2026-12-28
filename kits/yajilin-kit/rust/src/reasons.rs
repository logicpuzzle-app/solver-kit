pub const WHITE_AROUND_BLACK: &str = "黒の周りの白";
pub const BLACK_FROM_TWO_CHOICE: &str = "2択の黒が確定";
pub const ZERO_WHITE: &str = "0の白";
pub const BLACK_ALREADY_PLACED_WHITE: &str = "黒マスもうあるの白";
pub const SUBTRACTED_ZERO_WHITE: &str = "ヒント引き算による0の白";
pub const SUBTRACTED_BLACK_ALREADY_PLACED_WHITE: &str = "ヒント引き算&黒マスもうあるの白";
pub const EVERY_SECOND_BLACK: &str = "1つ飛ばしの黒";
pub const TWO_N_IN_N_WHITE_NEAR: &str = "2n in nの白(手前)";
pub const TWO_N_IN_N_WHITE_FAR: &str = "2n in nの白(奥)";
pub const EXTEND_LINE_END: &str = "線端のばし";
pub const SMALL_LOOP_BAN: &str = "小ループ禁";
pub const SMALL_LOOP_BAN_EXTENSION: &str = "小ループ禁による線延長";
pub const LINE_FIXED: &str = "線確定";
pub const SIMPLE_LOOP_TECHNIQUE: &str = "シンプルループ手筋";
pub const UNREACHABLE_BLACK: &str = "通れずの黒";
pub const SMALL_LOOP_BAN_BLACK: &str = "小ループ禁止の黒";
pub const EXIT_TECHNIQUE: &str = "出口の手筋";
pub const SMALL_LOOP_BAN_WHITE: &str = "小ループ禁止の白";
pub const BRANCH_BAN_WHITE: &str = "分岐禁の白";
pub const ROW_COUNT_BLACK: &str = "行の本数定理による黒確定";
pub const ROW_COUNT_WHITE: &str = "行の本数定理による白確定";
pub const ROW_COUNT_LINE: &str = "行の本数定理による線確定";
pub const ROW_COUNT_TWO_WHITE: &str = "行の本数定理による2マス白確定";
pub const ROW_GLOBAL_SMALL_LOOP_TWO_WHITE: &str = "行の大域小ループ禁による2マス白確定";
pub const COL_COUNT_BLACK: &str = "列の本数定理による黒確定";
pub const COL_COUNT_WHITE: &str = "列の本数定理による白確定";
pub const COL_COUNT_LINE: &str = "列の本数定理による線確定";
pub const COL_COUNT_TWO_WHITE: &str = "列の本数定理による2マス白確定";
pub const COL_GLOBAL_SMALL_LOOP_TWO_WHITE: &str = "列の大域小ループ禁による2マス白確定";
pub const INVISIBLE_WALL_BY_COUNT: &str = "本数定理による見えない壁";
pub const INVISIBLE_WALL_BY_GLOBAL_SMALL_LOOP: &str = "大域小ループ禁による見えない壁";
pub const CUT_PARITY_LINE: &str = "カット偶奇による線確定";
pub const TRIAL_CONTRADICTION: &str = "仮置きによる矛盾";
pub const TRIAL_ANY_CASE: &str = "いずれの色にしても確定";
pub const TRIAL_LINE_CONTRADICTION: &str = "線先読みによる矛盾";

pub fn weight(reason: &str) -> i32 {
    match reason {
        WHITE_AROUND_BLACK | ZERO_WHITE | EXTEND_LINE_END | LINE_FIXED => 1,
        BLACK_FROM_TWO_CHOICE
        | BLACK_ALREADY_PLACED_WHITE
        | EVERY_SECOND_BLACK
        | UNREACHABLE_BLACK => 2,
        SUBTRACTED_ZERO_WHITE
        | SUBTRACTED_BLACK_ALREADY_PLACED_WHITE
        | SMALL_LOOP_BAN
        | SMALL_LOOP_BAN_EXTENSION => 3,
        SMALL_LOOP_BAN_BLACK | EXIT_TECHNIQUE => 4,
        SIMPLE_LOOP_TECHNIQUE | SMALL_LOOP_BAN_WHITE => 5,
        TWO_N_IN_N_WHITE_NEAR | BRANCH_BAN_WHITE => 6,
        TWO_N_IN_N_WHITE_FAR => 8,
        ROW_COUNT_BLACK | ROW_COUNT_WHITE | ROW_COUNT_LINE | COL_COUNT_BLACK | COL_COUNT_WHITE
        | COL_COUNT_LINE | CUT_PARITY_LINE => 10,
        ROW_COUNT_TWO_WHITE | COL_COUNT_TWO_WHITE => 14,
        ROW_GLOBAL_SMALL_LOOP_TWO_WHITE | COL_GLOBAL_SMALL_LOOP_TWO_WHITE => 16,
        INVISIBLE_WALL_BY_COUNT => 20,
        INVISIBLE_WALL_BY_GLOBAL_SMALL_LOOP => 24,
        TRIAL_CONTRADICTION | TRIAL_ANY_CASE | TRIAL_LINE_CONTRADICTION => 0,
        _ => 1,
    }
}

pub const CLOSED_LOOP_BLACK: &str = "輪が閉じたあとの黒";
pub const EDGE_TECHNIQUE: &str = "辺の手筋";
pub const FORBIDDEN_PATTERN: &str = "禁止形";
pub const ARROW_COUNT: &str = "矢印の勘定";
pub const WALL_TECHNIQUE: &str = "壁際定理";
pub const NN_TECHNIQUE: &str = "nn の手筋";
pub const SPLIT_FILL: &str = "分割充填";
pub const GENERAL_PARITY: &str = "偶奇";
pub const GLOBAL_SMALL_LOOP: &str = "大域小ループ禁";
pub const DISCONNECTION_WHITE: &str = "分断禁の白";
pub const CHECKERBOARD: &str = "市松";
pub const TWO_CHOICE_CONTRADICTION: &str = "2 択の片方が矛盾";
pub const BOTH_CHOICES: &str = "どちらにしても";
pub const ARROW_CASE_ONE: &str = "黒の置き方の場合分け（1 通りに決まる）";
pub const ARROW_CASE_COMMON: &str = "黒の置き方の場合分け（どちらにしても）";
pub const SHORT_BLACK: &str = "短い仮定（黒）";
pub const SHORT_WHITE: &str = "短い仮定（白）";
pub const SHORT_LINE: &str = "短い仮定（線）";
pub const SHORT_BAR: &str = "短い仮定（線なし）";

pub const SIMULTANEOUS_PARITY: &str = "連立の偶奇";
pub const BOTTLENECK: &str = "大域小ループ禁（隘路）";
pub const PATH_CASE_ONE: &str = "通り方の場合分け（1 通りに決まる）";
pub const PATH_CASE_COMMON: &str = "通り方の場合分け（どちらにしても）";
pub const PARITY_LIMIT: &str = "偶奇による上限";
