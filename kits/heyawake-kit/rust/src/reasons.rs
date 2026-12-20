//! 手筋の名前。
//!
//! `&'static str` 定数にしておき、Recorder のキーにする。確定マス数は解説と内訳の表示に
//! 使う。難易度スコアには入れない(発火数は盤面の広さで決まり、難しさを説明しない)。

// 段階 1: 部屋の数字と黒隣接禁
/// 部屋の黒が数字ぶん置けたので、残りは白。
pub const CLUE_FULL: &str = "部屋の黒が数字ぶん";
/// 未確定が残り必要な黒数と同じなので、全部黒。
pub const CLUE_SATURATED: &str = "部屋の残りが必要黒数ぶん";
/// 黒マスのタテヨコ隣は白。
pub const BLACK_ADJACENT: &str = "黒マスの隣";

// 段階 2: 部屋の黒配置の全列挙
/// 部屋の置き方すべてで黒だったマス。飛び石定理・重隅定理をこの形で包含する。
pub const ROOM_ALL_BLACK: &str = "部屋のどの置き方でも黒";
/// 部屋の置き方すべてで白だったマス。腹の白・足下の白をこの形で包含する。
pub const ROOM_ALL_WHITE: &str = "部屋のどの置き方でも白";

// 段階 3: 3 連続禁
/// 白の直線が部屋境界を 2 本またぐ窓に黒が 1 マスしか置けない。内向き・外向きの両形。
pub const THREE_IN_LINE: &str = "白の三部屋連続を止める黒";

// 段階 4: 分断禁
/// そこを黒にすると白が将来もつながらない。寸断・二重アース・ループを含む。
pub const CUT_WHITE: &str = "白を分断する位置";

// 段階 5・8: 大部屋の詰め込み
/// 大部屋(未確定 10 マス以上)のどの置き方でも黒。分割充填法・限界線の攻防にあたる。
pub const ROOM_LARGE_BLACK: &str = "大部屋のどの置き方でも黒";
pub const ROOM_LARGE_WHITE: &str = "大部屋のどの置き方でも白";

/// 詰め込みの上限に近い大部屋。格子点(ペナルティ)の勘定から決まるマス。
pub const ROOM_PENALTY_BLACK: &str = "格子点を無駄にできない大部屋の黒";
pub const ROOM_PENALTY_WHITE: &str = "格子点を無駄にできない大部屋の白";

// 段階 6・7: 場合分け(どっちにしても作戦)
/// 部屋の置き方のどれを選んでも同じ色。腹の白・足下の白・城壁などを含む。
pub const ROOM_CASES: &str = "部屋の置き方のどれでも同じ";
/// 窓を止める黒のどれを選んでも同じ色。渡り廊下・押し出しの 1 などを含む。
pub const WINDOW_CASES: &str = "窓の黒のどれでも同じ";

// 段階 5: 部屋の外への結論
/// 部屋のどの置き方でも、このマスの隣に黒が来る。腹の白・足下の白・端の肩の白。
pub const ROOM_OUTSIDE_WHITE: &str = "部屋のどの置き方でも黒の隣";
/// このマスが白だと、部屋の置き方がなくなる(窓の黒を部屋の中でまかなえない)。
pub const ROOM_OUTSIDE_BLACK: &str = "白だと部屋の置き方がない";

// 段階 9: 置き方の総当たり
/// 大部屋の置き方を 1 つずつ盤面全体で確かめ、生き残ったものの共通部分。限界線の攻防。
pub const ROOM_SWEEP: &str = "部屋の置き方の総当たり";

// 段階 9 で他の手筋が止まった後に調べる。
pub const BOARD_PACKING: &str = "盤面全体の格子点と窓の勘定";
pub const BAND: &str = "帯の窓と部屋の残数と黒のつながり";
pub const WHOLE_BOARD: &str = "全盤の窓と部屋の残数と黒のつながり";
pub const LINKED_BANDS: &str = "帯の交差部と部屋の置き方で共通の色";

// 仮置き
pub const TRIAL_CONTRADICTION: &str = "仮置きによる矛盾";
pub const TRIAL_ANY_CASE: &str = "いずれの色にしても確定";
