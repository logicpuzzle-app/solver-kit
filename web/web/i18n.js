import { CSPUZ_KINDS } from "./sdk/cspuz-kinds.js";

export const I18N = {
  "other_cspuz_puzzles": {"ja": "その他（対応パズル一覧を参照）", "en": "Others (see supported puzzles)"},
  "supported_puzzles": {"ja": "対応パズル（日英名）", "en": "Supported puzzles (Japanese / English)"},
  "cspuz_support": {"ja": "ナンバーリンクと、cspuz が対応する{n}種を解けます。うち数独・スリザーリンク・ヤジリン・ぬりかべ・美術館・ましゅ・へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ は難易度も推定します。", "en": "Numberlink and the {n} types supported by cspuz. Difficulty is also estimated for Sudoku, Slitherlink, Yajilin, Nurikabe, Akari, Masyu, Heyawake, Hashiwokakero, Star Battle, Nurimisaki, Shakashaka, LITS, Double Choco and Shikaku."},
  "common_cells": {"ja": "確定しているマスのみ", "en": "Cells determined in all solutions"},
  "example_solution": {"ja": "解の一例", "en": "One example solution"},
  "undetermined": {"ja": "判定できず", "en": "Could not determine uniqueness"},
  "unsupported_puzzle": {"ja": "対応していないパズルです。", "en": "Unsupported puzzle type."},

  "lead": {
    "ja": "puzz.link の URL を貼ると、パズルを解いて唯一解かどうかと解答を示します。対応は{total}種です。数独・スリザーリンク・ヤジリン・ぬりかべ・美術館・ましゅ・へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ は難易度も推定します。すべてブラウザ内(WebAssembly)で動きます。",
    "en": "Paste a puzz.link URL to solve the puzzle, check whether its solution is unique and view the answer. {total} puzzle types are supported. For Sudoku, Slitherlink, Yajilin, Nurikabe, Akari, Masyu, Heyawake, Hashiwokakero, Star Battle, Nurimisaki, Shakashaka, LITS, Double Choco and Shikaku, difficulty is also estimated. Everything runs in your browser (WebAssembly)."
  },
  "solve": {
    "ja": "解く",
    "en": "Solve"
  },
  "engine": {
    "ja": "エンジン",
    "en": "Engine"
  },
  "sat": {
    "ja": "並列SAT",
    "en": "Parallel SAT"
  },
  "dfs": {
    "ja": "行走査DFS",
    "en": "Row-scan DFS"
  },
  "portfolio": {
    "ja": "行走査DFS + 並列SAT の並走",
    "en": "Row-scan DFS and parallel SAT in parallel"
  },
  "hybrid": {
    "ja": "ハイブリッド",
    "en": "Hybrid"
  },
  "workers": {
    "ja": "ワーカー数",
    "en": "Workers"
  },
  "auto": {
    "ja": "自動",
    "en": "Auto"
  },
  "settings": {
    "ja": "ナンバーリンクの設定",
    "en": "Numberlink settings"
  },
  "auto_choice": {
    "ja": "自動: {engine} · {threads} ワーカー",
    "en": "Auto: {engine} · {threads} workers"
  },
  "engine_hint": {
    "ja": "既定のハイブリッドは、行走査DFS と協調SAT（学習節を交換する並列 SAT）を並走させ、先に解けた方を使う。400 マス以下の盤面では DFS を先に始め、0.5 秒で終わらなければ SAT を加える。",
    "en": "Hybrid, the default, runs row-scan DFS and cooperative SAT (parallel SAT workers that exchange learned clauses) side by side and uses whichever finishes first. Up to 400 cells it starts with DFS and adds SAT if DFS has not finished within 0.5 s."
  },
  "puzzle_square": {
    "ja": "パズルスクエア",
    "en": "Puzzle Square"
  },
  "sudoku": {
    "ja": "数独",
    "en": "Sudoku"
  },
  "yajilin": {
    "ja": "ヤジリン",
    "en": "Yajilin"
  },
  "slitherlink": {
    "ja": "スリザーリンク",
    "en": "Slitherlink"
  },
  "nurikabe": {
    "ja": "ぬりかべ",
    "en": "Nurikabe"
  },
  "akari": {
    "ja": "美術館",
    "en": "Akari"
  },
  "masyu": {
    "ja": "ましゅ",
    "en": "Masyu"
  },
  "heyawake": {
    "ja": "へやわけ",
    "en": "Heyawake"
  },
  "solving": {
    "ja": "解析中…",
    "en": "Solving…"
  },
  "cancel": {
    "ja": "中断",
    "en": "Stop"
  },
  "details": {
    "ja": "詳細",
    "en": "Details"
  },
  "changelog": {
    "ja": "更新履歴",
    "en": "Changelog"
  },
  "source_code": {
    "ja": "ソースコード(MIT / 数独エンジンは GPL-3.0)",
    "en": "Source code (MIT / Sudoku engine GPL-3.0)"
  },
  "close": {
    "ja": "閉じる",
    "en": "Close"
  },
  "footer_intro": {
    "ja": "LogicPuzzle Solver は",
    "en": "LogicPuzzle Solver is a puzzle solver by "
  },
  "footer_outro": {
    "ja": "のパズルソルバーです。",
    "en": "."
  },
  "calibration_intro": {
    "ja": "難易度は",
    "en": "Difficulty ratings are estimates calibrated against human ratings on "
  },
  "calibration_outro": {
    "ja": "の人手評価との較正に基づく推定です。スリザーリンクとヤジリンは盤面の大きさで補正しますが、数独は 9×9 の較正をそのまま使うため、それ以外の大きさでは★がずれることがあります。橋をかけろの難易度は、hashi-solver の 2 通りの判定（手筋優先・先読み優先）の記録（星・手数・手筋の種類など）を、パズルスクエアの申告難易度に合わせて読み替えたものです。",
    "en": ". Slitherlink and Yajilin ratings account for board size. Sudoku uses 9×9 calibration, so ratings for other sizes may be less accurate. Hashiwokakero difficulty maps the records of two hashi-solver analyses, techniques first and lookahead first (stars, step count, variety of techniques), to the reported difficulty on Puzzle Square."
  },
  "puzzle": {
    "ja": "パズル",
    "en": "Puzzle"
  },
  "calibration": {
    "ja": "較正",
    "en": "Calibration"
  },
  "model": {
    "ja": "モデル",
    "en": "Model"
  },
  "rust_rewrite_license": {
    "ja": "の Rust リライト(GPL-3.0)",
    "en": " rewritten in Rust (GPL-3.0)"
  },
  "sudoku_calibration": {
    "ja": "211 問(9×9 が 85%)",
    "en": "211 puzzles (85% are 9×9)"
  },
  "slither_calibration": {
    "ja": "1,585 問",
    "en": "1,585 puzzles"
  },
  "nuri_calibration": {
    "ja": "1,234 問",
    "en": "1,234 puzzles"
  },
  "akari_calibration": {
    "ja": "2,591 問",
    "en": "2,591 puzzles"
  },
  "yajilin_calibration": {
    "ja": "8,631 問",
    "en": "8,631 puzzles"
  },
  "yajilin_edge_wall": {"ja": "辺・壁際の手筋", "en": "Edge and wall patterns"},
  "yajilin_parity": {"ja": "本数と偶奇", "en": "Line counts and parity"},
  "yajilin_loop_bottleneck": {"ja": "小ループ禁・隘路", "en": "Loop closure and bottlenecks"},
  "yajilin_arrow_counts": {"ja": "矢印の組の勘定", "en": "Counting across arrows"},
  "yajilin_forbidden_counts": {"ja": "禁止形つきの勘定", "en": "Counting with forbidden shapes"},
  "yajilin_case_analysis": {"ja": "場合分け", "en": "Case analysis"},
  "yajilin_short_assumption": {"ja": "短い仮定", "en": "Short assumptions"},
  "yajilin_step_1": {"ja": "基本手筋", "en": "Basic techniques"},
  "yajilin_step_2": {"ja": "辺・壁際の手筋", "en": "Edge and wall patterns"},
  "yajilin_step_3": {"ja": "行・列の本数", "en": "Row and column line counts"},
  "yajilin_step_4": {"ja": "切り口の偶奇", "en": "Cut parity"},
  "yajilin_step_5": {"ja": "領域の偶奇", "en": "Region parity"},
  "yajilin_step_6": {"ja": "分断禁", "en": "Keeping the loop connected"},
  "yajilin_step_7": {"ja": "連立の偶奇", "en": "Simultaneous parity"},
  "yajilin_step_8": {"ja": "線の本数", "en": "Line counts"},
  "yajilin_step_9": {"ja": "大域小ループ禁", "en": "Global loop closure"},
  "yajilin_step_10": {"ja": "隘路", "en": "Bottleneck"},
  "yajilin_step_11": {"ja": "矢印 2 本の勘定", "en": "Counting across two arrows"},
  "yajilin_step_12": {"ja": "市松", "en": "Checkerboard"},
  "yajilin_step_13": {"ja": "矢印 3 本の勘定", "en": "Counting across three arrows"},
  "yajilin_step_14": {"ja": "禁止形つきの勘定", "en": "Counting with forbidden shapes"},
  "yajilin_step_15": {"ja": "禁止形つきの勘定（矢印 3 本）", "en": "Counting with forbidden shapes (three arrows)"},
  "yajilin_step_16": {"ja": "偶奇による上限", "en": "Upper bound from parity"},
  "yajilin_step_17": {"ja": "偶奇による上限（矢印 3 本）", "en": "Upper bound from parity (three arrows)"},
  "yajilin_step_18": {"ja": "2 択の場合分け", "en": "Two-way case analysis"},
  "yajilin_step_19": {"ja": "黒の置き方の場合分け", "en": "Cases of shaded placement"},
  "yajilin_step_20": {"ja": "矢印の組の場合分け", "en": "Cases across two arrows"},
  "yajilin_step_21": {"ja": "通り方の場合分け", "en": "Cases of how the loop passes"},
  "yajilin_step_22": {"ja": "短い仮定", "en": "Short assumption"},
  "yajilin_step_23": {"ja": "仮置き", "en": "Assumption"},
  "yajilin_step_24": {"ja": "広い場合分け（黒の置き方）", "en": "Wide cases of shaded placement"},
  "yajilin_step_25": {"ja": "広い場合分け（通り方）", "en": "Wide cases of how the loop passes"},
  "yajilin_step_26": {"ja": "長い読み（矢印の組・隘路つき）", "en": "Long reading with arrow pairs and bottlenecks"},
  "yajilin_step_27": {"ja": "長い読み（禁止形つき）", "en": "Long reading with forbidden shapes"},
  "yajilin_step_28": {"ja": "長い読み（場合分けつき）", "en": "Long reading with case splits"},
  "yajilin_step_start": {"ja": "問題。黒マスと線はまだ入っていません。", "en": "Problem. No shaded cells or lines have been placed yet."},
  "yajilin_step_text": {"ja": "{reasons}。{marks}。", "en": "{reasons}. {marks}."},
  "yajilin_step_text_plain": {"ja": "{marks}。", "en": "{marks}."},
  "yajilin_list_sep": {"ja": "、", "en": ", "},
  "yajilin_fix_black": {"ja": "黒マス {n}", "en": "shaded cells: {n}"},
  "yajilin_fix_white": {"ja": "線が通るマス {n}", "en": "loop cells: {n}"},
  "yajilin_fix_line": {"ja": "線 {n} 本", "en": "line segments: {n}"},
  "yajilin_fix_bar": {"ja": "線なし {n} か所", "en": "segments without a line: {n}"},
  "news_yajilin_fast_title": {"ja": "ヤジリンの判定が速くなりました。", "en": "Yajilin is checked faster."},
  "news_yajilin_fast": {"ja": "難易度と解く手順が、前より早く出ます。手筋で解ける問題も少し増えました。", "en": " The difficulty estimate and the step-by-step solution appear sooner, and a few more puzzles are solved by techniques."},
  "news_yajilin_resort_title": {"ja": "ヤジリンで、手筋で解ける問題が増えました。", "en": "Yajilin: more puzzles are solved by techniques."},
  "news_yajilin_resort": {"ja": "これまで手筋では解ききれなかった問題の多くで、難易度と解く手順を出せるようになりました。", "en": " Many puzzles the techniques could not finish now get a difficulty estimate and a step-by-step solution."},
  "news_yajilin_steps": {"ja": "解く手順を 1 手ずつ見られます。", "en": " The solution can be viewed one step at a time."},
  "yajilin_too_large": {"ja": "この大きさの盤面は難易度を測りません", "en": "Boards this large are not rated"},
  "news_yajilin_v6_title": {"ja": "ヤジリンの難易度を v6 に更新しました。", "en": "Yajilin difficulty has been updated to v6."},
  "news_yajilin_v6": {"ja": "偶奇や隘路など、人が使う手筋を増やしました。難易度は、使った手筋とその回数から推定します。", "en": " The solver knows more of the techniques people use, such as parity and bottlenecks, and rates a puzzle by which techniques it needed and how often."},
  "masyu_calibration": {
    "ja": "2,715 問",
    "en": "2,715 puzzles"
  },
  "heyawake_calibration": {
    "ja": "7,357 問",
    "en": "7,357 puzzles"
  },
  "unsupported": {
    "ja": "未対応",
    "en": "Not supported"
  },
  "numberlink": {
    "ja": "ナンバーリンク",
    "en": "Numberlink"
  },
  "news_heyawake_v8_title": {
    "ja": "へやわけの難易度を v8 に更新しました。",
    "en": "Updated Heyawake difficulty to v8."
  },
  "news_heyawake_v8": {
    "ja": "部屋いっぱいに黒が入る形を、決まった形か崩れた形か、置き方が 1 通りか複数通りかで分けて数えるようにしました。易しい問題と難しい問題を見分けやすくなり、★1 と ★5 が出やすくなります。最高手筋と解く手順は変わりません。",
    "en": " Rooms packed with the maximum number of shaded cells are now counted separately by whether the packing is a standard shape or an irregular one, and whether it can be placed in one way or several. Easy and hard puzzles are told apart better, so ★1 and ★5 appear more often. The hardest technique and the solution steps are unchanged."
  },
  "news_heyawake_steps_title": {
    "ja": "へやわけで、解く手順を 1 手ずつ見られるようになりました。",
    "en": "Heyawake now shows its solution steps one at a time."
  },
  "news_heyawake_steps": {
    "ja": "答えの盤面の下の「手順」を開くと、難易度の判定に使っている人間の順の手を、最初から 1 手ずつたどれます。その手で決まるマス、手がかりにした部屋や窓、仮定した置き方を盤面に重ねて表示します。",
    "en": " Open “Solution steps” under the answer to walk through the human-order moves the difficulty rating is based on. Each step marks the cells it decides, the room or stretch it relies on, and any assumption it tests."
  },
  "news_heyawake_v7_title": {
    "ja": "へやわけの難易度を v7 に更新しました。",
    "en": "Updated Heyawake difficulty to v7."
  },
  "news_heyawake_v7": {
    "ja": "「3 連続禁でどちらかが黒になるので、ここは通れない」（通れない窓）、3 連続禁で黒の入る場所が限られて部屋の残りが白に決まる形、2 通りの置き方の片方がすぐ破綻する形（2 択の形）を、読みではなく手筋として数えるようにしました。最高手筋にも表示します。",
    "en": " Three more patterns now count as techniques rather than look-ahead: a gap that cannot be crossed because one of its cells must be shaded (blocked window), a room whose remaining cells are unshaded because the shaded cell is confined by the three-room rule, and a room with two fillings where one fails at once (two-way room). They also appear as the hardest technique."
  },
  "news_heyawake_v6_title": {
    "ja": "へやわけの難易度を v6 に更新しました。",
    "en": "Updated Heyawake difficulty to v6."
  },
  "news_heyawake_v6": {
    "ja": "「どう埋めても黒がつながるので、ここは白」（分断の予約）と、「この範囲に黒がいくつ要るか」の数え上げ（領域の勘定）を、手筋として数えるようにしました。最高手筋にも表示します。",
    "en": " Two more techniques now count: a cell that must stay unshaded because shaded cells connect whichever way a room is filled (reserved cut), and counting how many shaded cells a region needs (region count). They also appear as the hardest technique."
  },
  "news_heyawake_answer_first_title": {
    "ja": "へやわけは、答えを先に表示するようにしました。",
    "en": "Heyawake now shows the answer first."
  },
  "news_heyawake_answer_first": {
    "ja": "唯一解かどうかと解答図を先に出し、難易度は測定が終わりしだい表示します。",
    "en": " Uniqueness and the answer board appear first; the difficulty follows when its measurement finishes."
  },
  "news_heyawacky_title": {
    "ja": "不定形へやわけに対応しました。",
    "en": "Irregular Heyawake (Heyawacky) is now supported."
  },
  "news_heyawacky": {
    "ja": "部屋が長方形でない盤面や、部屋を仕切らない太線のある盤面も、手筋で解いて難易度を推定します。白マスの並びは太線を 2 本またげません。puzz.link の heyawacky の URL も貼れます。",
    "en": " Boards with non-rectangular rooms, or with thick lines that do not close off a room, are solved by techniques and rated too. A run of unshaded cells may not cross two thick lines. puzz.link heyawacky URLs are accepted."
  },
  "news_heyawake_v4_title": {
    "ja": "へやわけの難易度を v4 に更新しました。",
    "en": "Updated Heyawake difficulty to v4."
  },
  "news_heyawake_v4": {
    "ja": "大部屋 1 つに最大数の黒が入る型の問題を、★5 ではなく ★4 として扱います。",
    "en": " Puzzles built on one large room packed with the maximum number of shaded cells now rate ★4 instead of ★5."
  },
  "news_rating_scale_title": {
    "ja": "難易度の数値の表記を変えました。",
    "en": "Changed how ratings are written."
  },
  "news_rating_scale": {
    "ja": "★n を n.00〜n.99 で表します(これまでの数値に 0.5 を足した値です)。★の数は変わりません。",
    "en": " ★n now reads n.00–n.99, which is the previous value plus 0.5. Star counts are unchanged."
  },
  "news_heyawake_title": {
    "ja": "へやわけの難易度推定に対応しました。",
    "en": "Added Heyawake difficulty ratings."
  },
  "news_heyawake": {
    "ja": "パズルスクエアの 6,931 問すべてを手筋で解き切ります。人手評価との一致は 65.0%(±1 以内 98.9%)です。",
    "en": " Techniques solve all 6,931 Puzzle Square puzzles. Difficulty ratings match human ratings in 65.0% of cases (98.9% within one star)."
  },
  "news_numlin_title": {
    "ja": "ナンバーリンクに対応しました。",
    "en": "Added Numberlink support."
  },
  "news_numlin": {
    "ja": "解の有無と唯一性の判定、解答図を表示します。 難易度判定は未対応です。複数の Web Worker で並列に解きます。",
    "en": " Check whether a solution exists, whether it is unique, and view the answer. Difficulty ratings are not yet supported. Solving runs in parallel using multiple Web Workers."
  },
  "news_masyu_title": {
    "ja": "ましゅに対応しました。",
    "en": "Added Masyu support."
  },
  "news_masyu": {
    "ja": "2,716 問中 2,713 問(99.9%)を手筋で 解き切ります。人手評価との一致は 57.4%(±1 以内 97.2%)です。",
    "en": " Techniques solve 2,713 of 2,716 puzzles (99.9%). Difficulty ratings match human ratings in 57.4% of cases (97.2% within one star)."
  },
  "news_akari_title": {
    "ja": "美術館に対応しました。",
    "en": "Added Akari support."
  },
  "news_akari": {
    "ja": "照らされているマスを薄い色で示すので、 途中まで解けた盤面でも「まだ暗いのはどこか」が分かります。 人手評価との一致は 62.8%(±1 以内 98.6%)で、いま対応している中では最も高い精度です。 2,591 問中 2,585 問を手筋で解き切ります。",
    "en": " Lit cells have a pale background, making unlit areas visible even in partial solutions. Ratings match human ratings in 62.8% of cases (98.6% within one star), the highest accuracy among supported puzzles. Techniques solve 2,585 of 2,591 puzzles."
  },
  "news_multiple_title": {
    "ja": "解が複数ある問題に難易度をつけないようにしました。",
    "en": "Puzzles with multiple solutions no longer receive difficulty ratings."
  },
  "news_multiple": {
    "ja": "答えが 1 つに決まらない問題に「難しさ」は定義できないためです。 解の個数が確かめられなかったときは、複数あると決めつけずに難易度を出します。",
    "en": " Difficulty is undefined when a puzzle has no single answer. If the solution count cannot be confirmed, a rating is still shown without assuming there are multiple solutions."
  },
  "news_nurikabe_title": {
    "ja": "ぬりかべに対応しました。",
    "en": "Added Nurikabe support."
  },
  "news_nurikabe": {
    "ja": "パズルスクエアの 1,234 問で較正し、 93% を解けます。",
    "en": " Calibrated on 1,234 Puzzle Square puzzles; 93% can be solved."
  },
  "news_scale": {
    "ja": "あわせて、同じ難易度の中の細かい差が数値で分かるようにしました。これまでは推定が 段階ごとに固まっていて、同じ読みの深さの問題がどれも同じ値になっていました。 いまは 0.1 刻みのどこにも問題が入るよう、較正コーパスの分布で目盛りを割っています。",
    "en": "Numeric ratings now show finer differences within each difficulty level. Previously, puzzles requiring the same depth of reasoning received the same value. The scale now follows the calibration corpus distribution, allowing ratings at any 0.1 increment."
  },
  "news_stop_before": {
    "ja": "難しい盤面は仮置きを深く潜るため、解析に数十秒かかることがあります。 待てないときは",
    "en": "Hard puzzles may take tens of seconds as the solver explores deeper assumptions. To end the search, press "
  },
  "news_stop_after": {
    "ja": "を押してください。",
    "en": "."
  },
  "news_v5_before": {
    "ja": "ヤジリンの難易度を",
    "en": "Updated Yajilin difficulty ratings to "
  },
  "news_v5_after": {
    "ja": "に更新しました。難しさの主軸を「解くのに要った読みの段階」 に変えています。基本手筋だけで解けるのか、本数の勘定まで要るのか、仮置きが要るのか—— 人が難しさを言うときの区別をそのまま目盛りにしました。あわせて「手筋だけでどこまで進めたか」を 評価に加えています。人手評価との一致は 58.7% から 59.7% に上がりました。",
    "en": ". Ratings now primarily reflect the reasoning required: basic techniques, counting lines, or making assumptions. They also account for how far techniques alone can take the solution. Agreement with human ratings rose from 58.7% to 59.7%."
  },
  "news_v4_after": {
    "ja": "に更新しました。盤面の大きさに応じた補正が強すぎて、 小さい盤面を高く(6×6 で ★0.55 ぶん)、大きい盤面を低く見積もっていたのを補正し直しています。 どの盤面サイズでもずれは ★0.13 以内に収まり、人手評価との一致は 56% から 57% に上がりました。",
    "en": ". Corrected an excessive board-size adjustment that overrated small boards (by 0.55 stars for 6×6) and underrated large ones. The bias is now within 0.13 stars at every size, and agreement with human ratings rose from 56% to 57%."
  },
  "news_v3_after": {
    "ja": "に更新しました。v2 では最上位の目盛りを低く取りすぎて、 94 問が上限の 5.99 に張り付き、上位の順序が潰れていました。目盛りの上端を広げて 5 問まで減らしています。 ★の判定そのものは変わりません。",
    "en": ". In v2, 94 puzzles hit the 5.99 ceiling, obscuring differences among the hardest puzzles. Expanding the upper scale reduced that number to five. Star classifications are unchanged."
  },
  "news_v2_before": {
    "ja": "ヤジリンの",
    "en": "Updated the Yajilin "
  },
  "news_v2_title": {
    "ja": "難易度モデルを v2 に更新",
    "en": "difficulty model to v2"
  },
  "news_v2_after": {
    "ja": "しました。カット偶奇の手筋 (盤面を直線で分けたとき境界を横切る線は偶数、かつ両側に必ず通るマスがあれば 2 本以上) をソルバーに追加し、パズルスクエアの 8,814 問で再較正しています。 人手評価との完全一致は 47% から 56% に上がりました。",
    "en": ". Added cut-parity reasoning: a straight cut crosses an even number of lines, with at least two if both sides contain cells the loop must visit. Recalibrated on 8,814 Puzzle Square puzzles. Exact agreement with human ratings rose from 47% to 56%."
  },
  "news_workers": {
    "ja": "解答中に固まらないよう、解く処理を Web Worker に分離しました。あわせて 難易度バー・解析中アニメーションを追加しています。",
    "en": "Moved solving into a Web Worker to keep the page responsive. Added a difficulty bar and a solving animation."
  },
  "news_slither_title": {
    "ja": "スリザーリンクに対応",
    "en": "Added Slitherlink support"
  },
  "news_slither": {
    "ja": "しました。数独・スリザーリンク・ヤジリンの 3 種を ★1〜5 の推定つきで解けます。",
    "en": ". Sudoku, Slitherlink and Yajilin can be solved with estimated ratings of one to five stars."
  },
  "news_launch": {
    "ja": "LogicPuzzle Solver を公開しました。",
    "en": "Launched LogicPuzzle Solver."
  },
  "title": {
    "ja": "LogicPuzzle Solver — {total}種のパズルに対応",
    "en": "LogicPuzzle Solver — {total} puzzle types"
  },
  "description": {
    "ja": "puzz.link の URL から{total}種のパズルを解き、唯一解かどうかと解答を示すソルバー。数独など9種は難易度も推定。ブラウザ内で動作。",
    "en": "Solve {total} puzzle types from a puzz.link URL, check uniqueness and view the answer. Difficulty is also estimated for nine types including Sudoku. Runs in your browser."
  },
  "og_title": {
    "ja": "LogicPuzzle Solver — {total}種のパズルに対応",
    "en": "LogicPuzzle Solver — {total} puzzle types"
  },
  "og_description": {
    "ja": "puzz.link の URL から{total}種のパズルを解き、唯一解かどうかと解答を示します。数独など9種は難易度も推定。",
    "en": "Solve {total} puzzle types from a puzz.link URL and check uniqueness. Difficulty is also estimated for nine types including Sudoku."
  },
  "placeholder": {
    "ja": "https://puzz.link/p?sudoku/9/9/… または p?numlin/15/15/…",
    "en": "https://puzz.link/p?sudoku/9/9/… or p?numlin/15/15/…"
  },
  "puzzle_url": {
    "ja": "問題URL",
    "en": "Puzzle URL"
  },
  "language": {
    "ja": "言語",
    "en": "Language"
  },
  "solver_failed": {
    "ja": "ソルバーの実行に失敗しました",
    "en": "The solver failed to run."
  },
  "solving_button": {
    "ja": "解析中",
    "en": "Solving…"
  },
  "stopped_error": {
    "ja": "中断・エラー",
    "en": "Stopped / error"
  },
  "multiple_solutions": {
    "ja": "解が複数あります",
    "en": "Multiple solutions"
  },
  "unique_solution": {
    "ja": "唯一解",
    "en": "Unique solution"
  },
  "no_solution": {
    "ja": "解がありません",
    "en": "No solution"
  },
  "numlin_difficulty": {
    "ja": "難易度判定は未対応(解の有無と唯一性のみ)",
    "en": "Difficulty ratings are not yet supported (solutions and uniqueness only)"
  },
  "answer": {
    "ja": "解答図",
    "en": "Answer"
  },
  "problem": {
    "ja": "問題図",
    "en": "Puzzle"
  },
  "board_size": {
    "ja": "盤面サイズ",
    "en": "Board size"
  },
  "answers_limit": {
    "ja": "解の数(上限 2)",
    "en": "Solutions (up to 2)"
  },
  "detour_note": {
    "ja": "トポロジーによる複数解があります",
    "en": "Multiple solutions exist due to topology"
  },
  "at_least_two": {
    "ja": "2 以上",
    "en": "2 or more"
  },
  "winner": {
    "ja": "先着",
    "en": "Finished first"
  },
  "plain_sat": {
    "ja": "単体 SAT",
    "en": "Plain SAT"
  },
  "cube_split": {
    "ja": "cube 分割",
    "en": "Cubes"
  },
  "coop_sat": {
    "ja": "協調 SAT",
    "en": "Cooperative SAT"
  },
  "elapsed": {
    "ja": "解析時間",
    "en": "Elapsed"
  },
  "direction": {
    "ja": "方向",
    "en": "Direction"
  },
  "steps": {
    "ja": "ステップ数",
    "en": "Steps"
  },
  "cubes": {
    "ja": "キューブ数",
    "en": "Cubes"
  },
  "multiple_short": {
    "ja": "複数解",
    "en": "Multiple solutions"
  },
  "none_short": {
    "ja": "解なし",
    "en": "No solution"
  },
  "uniqueness_stopped": {
    "ja": "唯一解の確認は打ち切り",
    "en": "Uniqueness check stopped early"
  },
  "board": {
    "ja": "盤面",
    "en": "Board"
  },
  "dp_techniques": {
    "ja": "DP(手筋のみ)",
    "en": "DP (techniques only)"
  },
  "unresolved": {
    "ja": "手筋で未確定",
    "en": "Unresolved by techniques"
  },
  "dp_adjusted": {
    "ja": "DP(補正後)",
    "en": "DP (adjusted)"
  },
  "solution_count": {
    "ja": "解の個数",
    "en": "Solutions"
  },
  "difficulty_model": {
    "ja": "難易度モデル",
    "en": "Difficulty model"
  },
  "sudoku_engine": {
    "ja": "NPGenerator V2.0.2 (Rust リライト)",
    "en": "NPGenerator V2.0.2 (Rust rewrite)"
  },
  "partial_solution": {
    "ja": "完解できず(表示は途中まで)",
    "en": "Could not finish (partial solution shown)"
  },
  "dp_raw": {
    "ja": "DP(生スコア)",
    "en": "DP (raw score)"
  },
  "dpn_normalized": {
    "ja": "DPN(正規化)",
    "en": "DPN (normalized)"
  },
  "band": {
    "ja": "バンド",
    "en": "Band"
  },
  "solver_status": {
    "ja": "ソルバー状態",
    "en": "Solver status"
  },
  "unrated": {
    "ja": "判定不能",
    "en": "Unable to rate"
  },
  "rating_measuring": {
    "ja": "難易度を測定中…",
    "en": "Measuring difficulty…"
  },
  "steps_measuring": {
    "ja": "手順を求めています…（難しい盤面のため時間がかかります）",
    "en": "Working out the steps… (this is a hard puzzle and takes a while)"
  },
  "rating_stopped": {
    "ja": "難易度の測定を中断しました",
    "en": "Difficulty measurement stopped"
  },
  "within_level": {
    "ja": "段階内のスコア",
    "en": "Score within level"
  },
  "basic": {
    "ja": "基本手筋",
    "en": "Basic techniques"
  },
  "row_column_counts": {
    "ja": "行・列の本数",
    "en": "Row and column line counts"
  },
  "cut_parity": {
    "ja": "切り口のパリティ",
    "en": "Cut parity"
  },
  "line_count_theory": {
    "ja": "線の本数の理論",
    "en": "Line-count reasoning"
  },
  "assumptions": {
    "ja": "仮置き",
    "en": "Assumptions"
  },
  "techniques_incomplete": {
    "ja": "手筋では未完",
    "en": "Techniques insufficient"
  },
  "unknown": {
    "ja": "不明",
    "en": "Unknown"
  },
  "circle_degree": {
    "ja": "丸の基本と次数",
    "en": "Circle basics and vertex degrees"
  },
  "white_turns": {
    "ja": "白丸の曲がりと小ループ禁",
    "en": "White-circle turns and avoiding small loops"
  },
  "connectivity_parity": {
    "ja": "連結性とカット偶奇",
    "en": "Connectivity and cut parity"
  },
  "circle_cases": {
    "ja": "丸まわりの場合分け",
    "en": "Case analysis around circles"
  },
  "shallow": {
    "ja": "浅い仮置き",
    "en": "Shallow assumptions"
  },
  "nested": {
    "ja": "入れ子の仮置き",
    "en": "Nested assumptions"
  },
  "nested_deep": {
    "ja": "入れ子の仮置き（2 段）",
    "en": "Nested assumptions (two deep)"
  },
  "lattice_slack": {
    "ja": "格子点の余裕",
    "en": "Lattice-point slack"
  },
  "lattice_cells": {
    "ja": "格子点の勘定で決まったマス",
    "en": "Cells decided by lattice-point counting"
  },
  "wall_count_slack": {
    "ja": "かべの数の余裕",
    "en": "Wall-count slack"
  },
  "wall_count_cells": {
    "ja": "かべの数の勘定で決まったマス",
    "en": "Cells decided by wall counting"
  },
  "split_branches": {
    "ja": "余裕の割り振りで調べた場合の数",
    "en": "Cases tried when splitting the slack"
  },
  "hardest_technique": {
    "ja": "最高手筋: {name}",
    "en": "Hardest technique: {name}"
  },
  "hardest_technique_label": {
    "ja": "最高手筋",
    "en": "Hardest technique"
  },
  "sb_tech_around": {"ja": "星のまわり", "en": "Around a star"},
  "sb_tech_around_text": {"ja": "★ のまわりの 8 マスには × が入ります。", "en": "Mark the eight cells around a star with crosses."},
  "sb_tech_full": {"ja": "数がそろった列", "en": "Quota filled"},
  "sb_tech_full_text": {"ja": "★ がそろった行・列・部屋の、残りのマスには × が入ります。", "en": "Cross out the remaining cells of a row, column or region that has all its stars."},
  "sb_tech_last": {"ja": "残りのマス", "en": "Remaining cells"},
  "sb_tech_last_text": {"ja": "★ を置けるマスが、足りない数と同じだけしか残っていなければ、そこはすべて ★ です。", "en": "If the number of available cells equals the number of stars still needed, every one of those cells must contain a star."},
  "sb_tech_placements": {"ja": "置き方を並べる", "en": "Enumerate placements"},
  "sb_tech_placements_text": {"ja": "行・列・部屋に残りの ★ を置く方法を、すべて考えます。どう置いても ★ になるマスには ★ が、どう置いても ★ が来ないマスや ★ の隣になるマスには × が入ります。", "en": "Consider every placement of the remaining stars in a row, column or region. Place stars where every placement has a star, and crosses where no placement has a star or every placement touches a star."},
  "sb_tech_band": {"ja": "行と部屋の数え合わせ", "en": "Band and region counts"},
  "sb_tech_band_text": {"ja": "何本かの行（列）に、同じ数の部屋がすっぽり入っていれば、その行の残りのマスには × が入ります。行（列）の空きマスがすべて同じ数の部屋のマスなら、その部屋の外側のマスには × が入ります。", "en": "If a band of rows or columns contains the same number of whole regions, cross out its remaining cells. If all available cells in a band belong to the same number of regions, cross out the cells of those regions outside the band."},
  "sb_tech_block": {"ja": "部屋をふさぐ", "en": "Block a region"},
  "sb_tech_block_text": {"ja": "そのマスに ★ を置くと、まわりのマスや、★ がそろう行・列の残りのマスに × が入り、ある部屋に ★ を置ける場所がなくなります。なので、そのマスには × が入ります。", "en": "Placing a star here would cross out nearby cells and the remaining cells of any filled row or column, leaving a region with no place for a star. Cross out this cell."},
  "sb_tech_tiling": {"ja": "2×2 に分ける", "en": "2×2 tiling"},
  "sb_tech_tiling_text": {"ja": "2×2 のマスには ★ が 1 個しか入りません。隣り合う 2 本の行（列）を 2×2 の塊に分けて、塊の数が残りの ★ の数と同じなら、どの塊にも ★ が 1 個入ります。", "en": "A 2×2 block can hold at most one star. Divide two adjacent rows or columns into 2×2 blocks. If their number equals the remaining star quota, each block must contain one star."},
  "sb_tech_reserve": {"ja": "予約", "en": "Reservation"},
  "sb_tech_reserve_text": {"ja": "1 本の行（列）について、各部屋がそこに必ず置く ★ の数と、置ける ★ の数の上限を数えます。足りなくなる側のマスには × が入ります。", "en": "For a row or column, count the minimum and maximum stars each region can place there. Cross out cells whose use would cause a shortage."},
  "sb_tech_count": {"ja": "数え合わせ（一般）", "en": "General counting"},
  "sb_tech_count_text": {"ja": "何本かの行（列）について、掛かっている各部屋がそこに置ける ★ の数の幅を数えます。合計が合わなくなる側のマスには × が入ります。", "en": "For a band of rows or columns, count the range of stars each intersecting region can place there. Cross out cells that would make the total impossible."},
  "sb_tech_remainder": {"ja": "数え合わせの余り", "en": "Remaining quota"},
  "sb_tech_remainder_text": {"ja": "何本かの行（列）に入る ★ の数から、すっぽり入っている部屋の ★ を引くと、残りの ★ は、はみ出している部屋のその行の中のマスに入ります。その入れ方をすべて考えて、★ が入らないマスや、どう入っても ★ の隣になるマスには × が入ります。", "en": "Subtract the stars in wholly contained regions from the quota of a band of rows or columns. The remaining stars must lie in the parts of other regions inside the band. Consider all their placements and cross out cells that cannot hold a star or always touch one."},
  "sb_tech_enclose": {"ja": "囲んで考える", "en": "Enclosure"},
  "sb_tech_enclose_text": {"ja": "★ がいくつ入るか分かるマスを囲みます。囲みを部屋のように使ったり、中の ★ を行・列・部屋ごとに分けたりして、★ や × が入るマスを探します。", "en": "Enclose cells with a known star count. Treat the enclosure as a region or split its stars by row, column or region to find forced stars and crosses."},
  "sb_tech_bounds": {"ja": "数の幅を持ち回る", "en": "Propagate bounds"},
  "sb_tech_bounds_text": {"ja": "ある範囲に ★ が何個以上、何個まで入るかを考えます。その数を行・列・部屋の残りの数から引いて、別の範囲に入る ★ の数を絞ります。", "en": "Find the minimum and maximum stars in an area. Subtract these bounds from the remaining row, column or region quota to narrow the range of stars in another area."},
  "sb_tech_overlap": {"ja": "行と列の帯を重ねる", "en": "Overlapping bands"},
  "sb_tech_overlap_text": {"ja": "行の帯と列の帯で、それぞれ帯に収まる部屋の分を引き、残りの ★ を置けるマスを調べます。2 つの範囲が重なるマスに ★ を置くと、両方の残りが 1 個ずつ減ります。これでほかの部屋に必要な ★ が足りなくなるなら、そのマスは × です。", "en": "Subtract the wholly contained regions from the quotas of a row band and a column band, and find where their remaining stars can go. A star in the overlap reduces both quotas by one. If this leaves too few stars for other regions, cross out that cell."},
  "sb_tech_trial": {"ja": "仮置き", "en": "Trial assumption"},
  "sb_tech_trial_text": {"ja": "そのマスに ★（または ×）を仮に置くと、ほかの手筋で行き詰まります。なので、そのマスには逆の印が入ります。", "en": "Assuming a star or cross in this cell leads to a contradiction using other techniques. Place the opposite mark."},
  "sb_step_start": {"ja": "問題。★ と × はまだ入っていません。", "en": "Problem. No stars or crosses have been placed yet."},
  "sb_step_position": {"ja": "{at} / 全 {total} 手目", "en": "Step {at} / {total}"},
  "sb_step_count": {"ja": "手数", "en": "Steps"},
  "sb_star_count": {"ja": "★ の数（1 行・1 列・1 部屋あたり）", "en": "Stars per row, column and region"},
  "sb_remaining": {"ja": "手筋では {n} マス残る（盤面はキットの解答）", "en": "{n} cells unresolved by techniques (full solution shown)"},
  "sb_step_current": {"ja": "今回入れた印", "en": "Marks placed this step"},
  "sb_step_seed": {"ja": "根拠のマス", "en": "Cells used as evidence"},
  "sb_step_assume": {"ja": "仮置き", "en": "Trial assumption"},
  "sb_assume_star": {"ja": "このマスに ★ を仮に置くと行き詰まる。", "en": "Assuming a star in this cell leads to a contradiction."},
  "sb_assume_cross": {"ja": "このマスに × を仮に置くと行き詰まる。", "en": "Assuming a cross in this cell leads to a contradiction."},
  "sb_place_both": {"ja": "★ を {stars} 個、× を {crosses} 個入れる。", "en": "Place {stars} star(s) and {crosses} cross(es)."},
  "sb_place_stars": {"ja": "★ を {stars} 個入れる。", "en": "Place {stars} star(s)."},
  "sb_place_crosses": {"ja": "× を {crosses} 個入れる。", "en": "Place {crosses} cross(es)."},
  "shakashaka": {"ja": "シャカシャカ", "en": "Shakashaka"},
  "shakashaka_calibration": {"ja": "1,976 問", "en": "1,976 puzzles"},
  "shakashaka_clues": {"ja": "黒マスの数", "en": "Black cells"},
  "shakashaka_step_chain": {"ja": "読みの進み", "en": "Forced by the assumption"},
  "shakashaka_start": {"ja": "問題。", "en": "Problem."},
  "shakashaka_both": {"ja": "三角形を {n} 個、白マスを {m} 個決める。", "en": "Fixes {n} {triangle} and {m} {white}."},
  "shakashaka_triangles": {"ja": "三角形を {n} 個決める。", "en": "Fixes {n} {triangle}."},
  "shakashaka_white": {"ja": "白マスを {m} 個決める。", "en": "Fixes {m} {white}."},
  "shakashaka_shaded": {"ja": "三角形が入るマスを {k} 個決める（向きは未定）。", "en": "Marks {k} {cell} as containing a triangle of unknown orientation."},
  "shakashaka_read": {"ja": "破線のマスに仮に置くと、{n} 巡で矛盾する。", "en": "The assumption in the dashed cell leads to a contradiction in {n} {round}."},
  "shakashaka_trial": {"ja": "破線のマスをすべての置き方で試した。", "en": "Tries all possible states of the dashed cell."},
  "shikaku": {"ja": "四角に切れ", "en": "Shikaku"},
  "shikaku_calibration": {"ja": "418 問", "en": "418 puzzles"},
  "shikaku_too_large": {"ja": "盤面が大きすぎます（四角に切れは 65,536 マスまで）", "en": "Board too large (Shikaku supports up to 65,536 cells)"},
  "news_nurikabe_slack_split": {"ja": "ぬりかべの難易度推定で、かべの数の余裕をどのシマが使うかを場合に分けて調べるようになりました。かべが少なく、仮置きを重ねても進まなかった問題の一部が解けます。", "en": "Nurikabe ratings now split the cases of which islands use up the spare walls. Some puzzles with few walls that nested trials could not finish are now solved."},
  "news_nurikabe_arc_fit": {"ja": "ぬりかべの難易度推定で、かべの数を数える解き方の精度を上げました。解ける問題が少し増え、一部の問題で推定が変わります。", "en": "Nurikabe ratings now count walls more tightly. A few more puzzles are solved, and some ratings change."},
  "news_nurikabe_rim_arrange": {"ja": "ぬりかべの難易度推定で、かべの数を数える解き方が、外周でのシマの並び方も数えるようになりました。数字が外周から離れている問題で、手筋で解ける問題が増えました。", "en": "Nurikabe ratings now also count how the islands line up around the rim when counting walls. More puzzles whose clues sit away from the rim are solved by techniques alone."},
  "news_nurimisaki_patterns": {"ja": "ぬりみさきの手順に、角の岬の配置や③の正方形などの手筋が加わりました（mukki さん作）。手筋だけで解ける問題が増え、難易度推定もこの手順に合わせました。", "en": "Nurimisaki steps now use more named techniques, such as cape patterns around a corner and squares of threes (by mukki). More puzzles are solved by techniques alone, and the ratings follow the new steps."},
  "news_nurikabe_wall_count": {"ja": "ぬりかべの難易度推定が、かべの数を数える解き方（かべが足りないのでシマは四角く詰めて入るしかない、という読み）を使うようになりました。大きいシマが多い問題で、手筋で解ける問題が増えました。", "en": "Nurikabe ratings now count the walls: when walls are scarce, islands must pack into tight boxes. More puzzles with large islands are solved by techniques."},
  "news_nurikabe_lattice": {"ja": "ぬりかべの難易度推定が、格子点を数える解き方（格子点理論）を使うようになりました。詳細に「格子点の余裕」を表示します。", "en": "Nurikabe ratings now use lattice-point counting. The details show the lattice-point slack."},
  "news_shikaku_large": {"ja": "四角に切れで、256×256 までの大きい盤面でも難易度と手順が出るようになりました。", "en": "Shikaku now shows difficulty ratings and solution steps for large boards up to 256×256."},
  "shikaku_remaining": {"ja": "手筋だけでは解ききれませんでした（未定のマスが {n} 個）。", "en": "The technique solver could not finish it ({n} undecided cells)."},
  "shikaku_start": {"ja": "問題。数字のマスと初めから確定する長方形を表示。", "en": "Problem. Number cells and initially fixed rectangles are shown."},
  "shikaku_fix_one": {"ja": "1 マスが決まる。", "en": "Fixes 1 cell."},
  "shikaku_fix": {"ja": "{n} マスが決まる。", "en": "Fixes {n} cells."},
  "shikaku_rect_one": {"ja": "長方形が 1 個決まる。", "en": "Completes 1 rectangle."},
  "shikaku_rect": {"ja": "長方形が {m} 個決まる。", "en": "Completes {m} rectangles."},
  "shikaku_read": {"ja": "破線のマスを仮にその数字のものとすると、{n} 巡で矛盾する。", "en": "Assigning the dashed cell to the assumed clue leads to a contradiction in {n} {round}."},
  "shikaku_trial": {"ja": "破線のマスの入り方をすべて試した。", "en": "Tried every possible owner of the dashed cell."},
  "shikaku_step_current": {"ja": "今回決めたマス", "en": "Cells decided in this step"},
  "shikaku_step_seed": {"ja": "根拠の数字", "en": "Clues used as evidence"},
  "shikaku_step_assume": {"ja": "仮置き", "en": "Assumed cells"},
  "news_shikaku_title": {"ja": "四角に切れの難易度推定に対応しました。", "en": "Shikaku now gets a difficulty estimate."},
  "news_shikaku": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "dbchoco": {"ja": "ダブルチョコ", "en": "Double Choco"},
  "dbchoco_calibration": {"ja": "1,825 問", "en": "1,825 puzzles"},
  "dbchoco_clues": {"ja": "数字の数", "en": "Number clues"},
  "dbchoco_remaining": {"ja": "手筋だけでは解ききれませんでした（未定の線が {n} 本）。", "en": "The technique solver could not finish it ({n} undecided edges)."},
  "dbchoco_start": {"ja": "問題。まだ辺は決まっていません。", "en": "Problem. No edges have been decided yet."},
  "dbchoco_fix_both": {"ja": "線を {n} 本引き、{m} か所をつなぐ。", "en": "Draws {n} {wall} and connects {m} {pair} of cells."},
  "dbchoco_fix_wall": {"ja": "線を {n} 本引く。", "en": "Draws {n} {wall}."},
  "dbchoco_fix_open": {"ja": "{m} か所をつなぐ。", "en": "Connects {m} {pair} of cells."},
  "dbchoco_shape": {"ja": "{n} マスの形", "en": "{n}-cell shape"},
  "dbchoco_shapes": {"ja": "残っていた形: {names}（置き方 {m} 通り）", "en": "Remaining shapes: {names} ({m} {placement})."},
  "dbchoco_shape_count": {"ja": "形 {n} 種類・置き方 {m} 通り。", "en": "{n} {shape}, {m} {placement}."},
  "dbchoco_placements": {"ja": "置き方 {m} 通り。", "en": "{m} {placement}."},
  "dbchoco_partial": {"ja": "大きい形の一部だけを比べた。", "en": "Compared only part of a large shape."},
  "dbchoco_read": {"ja": "破線の辺を仮に決めると、{n} 巡で矛盾する。", "en": "Assuming the dashed edge leads to a contradiction in {n} {round}."},
  "dbchoco_trial": {"ja": "破線の辺を、線あり・線なしの両方で試した。", "en": "The dashed edge was tried both with and without a wall."},
  "dbchoco_long_read": {"ja": "破線の辺を仮に決めると、その先をどう決めても行き詰まる。", "en": "Assuming the dashed edge leads to a dead end however the rest is decided."},
  "dbchoco_long_nodes": {"ja": "調べた場合の数 {n}。", "en": "Cases examined: {n}."},
  "dbchoco_long_reused": {"ja": "前の長い読みの結果から決まる。", "en": "Follows from the earlier long read."},
  "dbchoco_moves": {"ja": "相手と向きの候補 {m} 通り。", "en": "{m} {move} to match a partner cell and orientation."},
  "dbchoco_step_current": {"ja": "今回決めた線", "en": "Edges decided in this step"},
  "dbchoco_step_seed": {"ja": "根拠のマス", "en": "Focus cells"},
  "dbchoco_step_assume": {"ja": "仮置き", "en": "Assumed edges"},
  "news_kit_more_title": {"ja": "LITS・シャカシャカ・ダブルチョコで、大きい問題も手筋で解けるようになりました。", "en": "LITS, Shakashaka and Double Choco now solve large puzzles by techniques."},
  "news_kit_more": {"ja": "これまで難易度と解く手順が出なかった大きい問題や難しい問題の多くで、表示されるようになりました。時間のかかる問題も、途中で打ち切らずに解き続けます（「中断」で止められます）。", "en": " The difficulty estimate and the step-by-step solution now appear for most of the large or hard puzzles that had none before. A slow puzzle is no longer cut short by an overall work limit; press Stop if you do not want to wait."},
  "news_dbchoco_title": {"ja": "ダブルチョコの難易度推定に対応しました。", "en": "Double Choco now gets a difficulty estimate."},
  "news_dbchoco": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "lits_rooms": {"ja": "部屋の数", "en": "Rooms"},
  "lits_calibration": {"ja": "3,713 問", "en": "3,713 puzzles"},
  "lits_read": {"ja": "破線のマスに仮に置くと、{n} 巡で矛盾する。", "en": "Assuming the dashed cell's colour leads to a contradiction in {n} {round}."},
  "lits_trial": {"ja": "破線のマスを黒・白の両方で試した。", "en": "The dashed cell was tried as both black and white."},
  "news_lits_title": {"ja": "LITS の難易度推定に対応しました。", "en": "LITS now gets a difficulty estimate."},
  "news_lits": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "news_shakashaka_title": {"ja": "シャカシャカの難易度推定に対応しました。", "en": "Shakashaka now gets a difficulty estimate."},
  "news_shakashaka": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "nurimisaki": {"ja": "ぬりみさき", "en": "Nurimisaki"},
  "nurimisaki_calibration": {"ja": "970 問", "en": "970 puzzles"},
  "nurimisaki_circle_count": {"ja": "丸の数", "en": "Circles"},
  "nurimisaki_tier": {"ja": "段階", "en": "Tier"},
  "nurimisaki_remaining": {"ja": "手筋だけでは解ききれませんでした（残り {n} マス）。", "en": "The technique solver could not finish it ({n} cells left)."},
  "nurimisaki_step_start": {"ja": "問題。黒マスと白の点はまだ入っていません。", "en": "Problem. No black cells or white dots have been placed yet."},
  "nurimisaki_fix_both": {"ja": "黒を {black} マス、白を {white} マス決める。", "en": "Fixes {black} black and {white} white cells."},
  "nurimisaki_fix_black": {"ja": "黒を {black} マス決める。", "en": "Fixes {black} black cells."},
  "nurimisaki_fix_white": {"ja": "白を {white} マス決める。", "en": "Fixes {white} white cells."},
  "nurimisaki_fix_one_black": {"ja": "黒を 1 マス決める。", "en": "Fixes 1 black cell."},
  "nurimisaki_fix_one_white": {"ja": "白を 1 マス決める。", "en": "Fixes 1 white cell."},
  "nurimisaki_assume": {"ja": "破線のマスを黒・白の両方で試すと、どちらでも同じ色になるマスがあります。", "en": "Trying the dashed cell as both black and white leaves some cells the same colour either way."},
  "nurimisaki_trial_end": {"ja": "{what}して手を進めていくと、{end}できます。", "en": "If {what}, the moves that follow create {end}."},
  "nurimisaki_nested_end": {"ja": "{what}して手を進め、止まったところでさらに読みや仮置きを使うと、矛盾します。", "en": "If {what}, following the moves and then reading or assuming once more leads to a contradiction."},
  "nurimisaki_case_split": {"ja": "{what}して手を進め、止まるたびに別のマスを黒・白の場合に分けていくと、{cases} 通りの場合がすべて矛盾します（仮定の重なりは最大 {depth} 段）。", "en": "If {what}, following the moves and splitting another cell into black and white whenever they stall ends in a contradiction in all {cases} cases (up to {depth} nested assumptions)."},
  "nurimisaki_read_black": {"ja": "破線のマスを黒に", "en": "the dashed cell is black"},
  "nurimisaki_read_white": {"ja": "破線のマスを白に", "en": "the dashed cell is white"},
  "nurimisaki_read_pair": {"ja": "破線の 2 マスを両方黒に", "en": "both dashed cells are black"},
  "nurimisaki_read_now": {"ja": "{what}すると、{end}できます。", "en": "If {what}, {end} appears."},
  "nurimisaki_read_next": {"ja": "{what}すると、続く簡単な手で{end}できます。", "en": "If {what}, the simple moves that follow create {end}."},
  "nurimisaki_read_rounds": {"ja": "{what}して簡単な手を {n} 回進めると、{end}できます。", "en": "If {what}, {n} rounds of simple moves create {end}."},
  "nurimisaki_end_black_square": {"ja": "黒の 2×2 が", "en": "a black 2×2"},
  "nurimisaki_end_white_square": {"ja": "白の 2×2 が", "en": "a white 2×2"},
  "nurimisaki_end_dead_end": {"ja": "行き止まりの白マスが", "en": "a dead-end white cell"},
  "nurimisaki_end_cape": {"ja": "岬にならない丸が", "en": "a circle that cannot be a cape"},
  "nurimisaki_end_split": {"ja": "丸を通らずにはほかの白マスとつながれない白マスが", "en": "white cells that cannot reach the rest without passing through a circle"},
  "nurimisaki_end_no_black": {"ja": "黒マスが 1 つもない盤面が", "en": "a board without any black cell"},
  "nurimisaki_step_chain": {"ja": "仮に置くと決まるマス", "en": "Forced by the assumption"},
  "nurimisaki_step_assume": {"ja": "仮に置いたマス", "en": "Assumed cells"},
  "news_nurimisaki_steps_title": {"ja": "ぬりみさきの難しい問題でも、解く手順を最後まで見られるようになりました。", "en": "Hard Nurimisaki puzzles now get full solving steps."},
  "news_nurimisaki_steps": {"ja": "手順の計算に時間がかかる問題では、難易度を先に表示し、手順はあとから表示します。", "en": " When the steps take a while to work out, the difficulty rating appears first and the steps follow."},
  "news_nurimisaki_title": {"ja": "ぬりみさきの難易度推定に対応しました。", "en": "Nurimisaki now gets a difficulty estimate."},
  "news_nurimisaki": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "star_battle": {"ja": "スターバトル", "en": "Star Battle"},
  "sb_calibration": {"ja": "270 問", "en": "270 puzzles"},
  "news_sb_title": {"ja": "スターバトルの難易度推定に対応しました。", "en": "Star Battle now gets a difficulty estimate."},
  "news_sb": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。解く手順を 1 手ずつ見ることもできます。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. You can also step through the solution one move at a time."},
  "hashi_tech_1101": {"ja": "残り1・引けるのは1方向", "en": "1 remaining: only one direction"},
  "hashi_tech_1121": {"ja": "残り1・2方向が行き止まり", "en": "1 remaining: two dead ends"},
  "hashi_tech_1122": {"ja": "残り1・3方向が行き止まり", "en": "1 remaining: three dead ends"},
  "hashi_tech_1123": {"ja": "残り1・行き止まりを避ける", "en": "1 remaining: avoid dead ends"},
  "hashi_tech_1124": {"ja": "残り1・未接続の側へ", "en": "1 remaining: connect to an unlinked side"},
  "hashi_tech_1211": {"ja": "残り2・2本引ける側へ", "en": "2 remaining: toward a double-bridge option"},
  "hashi_tech_12111": {"ja": "残り2・2本引ける側へ", "en": "2 remaining: toward a double-bridge option"},
  "hashi_tech_12112": {"ja": "残り2・2本引ける側へ", "en": "2 remaining: toward a double-bridge option"},
  "hashi_tech_1221": {"ja": "残り2・2方向が行き止まり", "en": "2 remaining: two dead ends"},
  "hashi_tech_1222": {"ja": "残り2・2本で孤立するのを回避", "en": "2 remaining: avoid an isolating double bridge"},
  "hashi_tech_1223": {"ja": "残り2・両側に1本ずつ", "en": "2 remaining: one bridge on each side"},
  "hashi_tech_1224": {"ja": "残り2・未接続の側へ", "en": "2 remaining: connect to an unlinked side"},
  "hashi_tech_1225": {"ja": "残り2・未接続の2方向へ", "en": "2 remaining: two unlinked directions"},
  "hashi_tech_1226": {"ja": "残り2・3方向が行き止まり", "en": "2 remaining: three dead ends"},
  "hashi_tech_1231": {"ja": "残り2・孤立を避けて両側へ", "en": "2 remaining: connect both sides to avoid isolation"},
  "hashi_tech_1301": {"ja": "残り3・2方向に1本ずつ", "en": "3 remaining: one bridge in each of two directions"},
  "hashi_tech_1311": {"ja": "残り3・2本引ける側へ", "en": "3 remaining: toward a double-bridge option"},
  "hashi_tech_13111": {"ja": "残り3・2本引ける側へ", "en": "3 remaining: toward a double-bridge option"},
  "hashi_tech_13112": {"ja": "残り3・2本引ける側へ", "en": "3 remaining: toward a double-bridge option"},
  "hashi_tech_1321": {"ja": "残り3・行き止まりを避ける", "en": "3 remaining: avoid dead ends"},
  "hashi_tech_1322": {"ja": "残り3・2本引ける両側へ", "en": "3 remaining: both double-bridge options"},
  "hashi_tech_1323": {"ja": "残り3・3方向が行き止まり", "en": "3 remaining: three dead ends"},
  "hashi_tech_1324": {"ja": "残り3・未接続の側へ", "en": "3 remaining: connect to an unlinked side"},
  "hashi_tech_1325": {"ja": "残り3・未接続の各方向へ", "en": "3 remaining: each unlinked direction"},
  "hashi_tech_1331": {"ja": "残り3・孤立を避けて2方向へ", "en": "3 remaining: two directions to avoid isolation"},
  "hashi_tech_1332": {"ja": "残り3・3方向に1本ずつ", "en": "3 remaining: one bridge in each of three directions"},
  "hashi_tech_1411": {"ja": "残り4・2本引ける両側へ", "en": "4 remaining: both double-bridge options"},
  "hashi_tech_1412": {"ja": "残り4・上限から必須の橋を引く", "en": "4 remaining: forced bridges from capacity"},
  "hashi_tech_1421": {"ja": "残り4・行き止まりを避ける", "en": "4 remaining: avoid dead ends"},
  "hashi_tech_1422": {"ja": "残り4・3方向に1本ずつ", "en": "4 remaining: one bridge in each of three directions"},
  "hashi_tech_1423": {"ja": "残り4・出口を確保", "en": "4 remaining: keep an exit open"},
  "hashi_tech_1424": {"ja": "残り4・2本引ける両側へ", "en": "4 remaining: both double-bridge options"},
  "hashi_tech_1431": {"ja": "残り4・孤立を避けて3方向へ", "en": "4 remaining: three directions to avoid isolation"},
  "hashi_tech_1432": {"ja": "残り4・孤立を避けて接続", "en": "4 remaining: connect to avoid isolation"},
  "hashi_tech_1501": {"ja": "残り5・3方向に1本ずつ", "en": "5 remaining: one bridge in each of three directions"},
  "hashi_tech_1511": {"ja": "残り5・2本引ける両側へ", "en": "5 remaining: both double-bridge options"},
  "hashi_tech_15111": {"ja": "残り5・2本引ける両側へ", "en": "5 remaining: both double-bridge options"},
  "hashi_tech_15112": {"ja": "残り5・2本引ける両側へ", "en": "5 remaining: both double-bridge options"},
  "hashi_tech_1521": {"ja": "残り5・出口を確保", "en": "5 remaining: keep an exit open"},
  "hashi_tech_1522": {"ja": "残り5・孤立を避けて3方向へ", "en": "5 remaining: three directions to avoid isolation"},
  "hashi_tech_1531": {"ja": "残り5・本数と孤立から確定", "en": "5 remaining: forced by count and connectivity"},
  "hashi_tech_1532": {"ja": "残り5・行き止まりから確定", "en": "5 remaining: forced by dead ends"},
  "hashi_tech_1611": {"ja": "残り6・2本引ける3方向へ", "en": "6 remaining: three double-bridge options"},
  "hashi_tech_1621": {"ja": "残り6・3方向が行き止まり", "en": "6 remaining: three dead ends"},
  "hashi_tech_1622": {"ja": "残り6・全方向に1本ずつ", "en": "6 remaining: one bridge in every direction"},
  "hashi_tech_1631": {"ja": "残り6・孤立を避けて全方向へ", "en": "6 remaining: all directions to avoid isolation"},
  "hashi_tech_1701": {"ja": "残り7・全方向に1本ずつ", "en": "7 remaining: one bridge in every direction"},
  "hashi_tech_1H00": {"ja": "数字の残り本数から確定", "en": "Forced by the remaining count"},
  "hashi_tech_1H01": {"ja": "交差する橋を禁止", "en": "Forbid crossing bridges"},
  "hashi_tech_1H02": {"ja": "全体をつなぐ唯一の経路", "en": "The only route that connects everything"},
  "hashi_tech_1H03": {"ja": "候補を比較して共通する本数を確定", "en": "Bridges common to every candidate"},
  "hashi_tech_1H04": {"ja": "孤立する白丸間の橋を禁止", "en": "Forbid an isolating bridge between unnumbered islands"},
  "hashi_tech_1H05": {"ja": "残り本数から上限を1本に限定", "en": "Remaining count: at most one bridge"},
  "hashi_tech_1H06": {"ja": "先読みで2本目を禁止", "en": "Lookahead forbids a second bridge"},
  "hashi_tech_1V01": {"ja": "ループ禁止で新しい経路を除外", "en": "No-loop rule excludes a new route"},
  "hashi_tech_1X01": {"ja": "使い切り", "en": "All bridges placed"},
  "hashi_tech_1B00": {"ja": "本数の下限から確定", "en": "Forced by minimum bridge count"},
  "hashi_tech_1G00": {"ja": "基本切断辺", "en": "Basic cut edge"},
  "hashi_tech_1G01": {"ja": "拡張切断辺", "en": "Extended cut edge"},
  "hashi_tech_1G02": {"ja": "入口の使い切りで行き止まり", "en": "Dead end after exhausting entry bridges"},
  "hashi_tech_1G03": {"ja": "2辺カットの偶奇で橋を追加", "en": "Two-edge cut parity: add a bridge"},
  "hashi_tech_1G04": {"ja": "全域木の本数制限", "en": "Spanning-tree bridge count"},
  "hashi_tech_1G05": {"ja": "1辺カットの偶奇で1本に確定", "en": "One-edge cut parity: single bridge"},
  "hashi_tech_1G06": {"ja": "1辺カットの偶奇で2本に確定", "en": "One-edge cut parity: double bridge"},
  "hashi_tech_1G07": {"ja": "複数の出口を使い切る橋を禁止", "en": "Forbid a bridge that uses up several exits"},
  "hashi_tech_1G08": {"ja": "交差による全域木の辺数制限", "en": "Spanning-tree edge limit from crossings"},
  "hashi_tech_1G09": {"ja": "交差と閉路による全域木の辺数制限", "en": "Spanning-tree edge limit from crossings and cycles"},
  "hashi_tech_1G10": {"ja": "接続経路の本数制限で橋を追加", "en": "Route capacity: add a bridge"},
  "hashi_tech_1G11": {"ja": "接続経路の本数制限で追加を禁止", "en": "Route capacity: forbid additions"},
  "hashi_tech_1G12": {"ja": "単一出口領域の内部切断辺を確定", "en": "Single-exit area: fix the inner cut edge"},
  "hashi_tech_1G13": {"ja": "単一出口領域で腕の使い切りを禁止", "en": "Single-exit area: keep an arm open"},
  "hashi_tech_1G14": {"ja": "迂回経路の本数制限で橋を追加", "en": "Detour capacity: add a bridge"},
  "hashi_tech_1G15": {"ja": "2辺カットの偶奇と出口の使い切り禁止", "en": "Two-edge cut parity with an exit kept open"},
  "hashi_tech_1G16": {"ja": "単一ループの接続経路の本数制限", "en": "Single-loop route capacity"},
  "hashi_tech_1G17": {"ja": "島内消費を差し引く全域木の本数制限", "en": "Spanning-tree bridge count less bridges used inside groups"},
  "hashi_tech_1G18": {"ja": "3辺カットの領域の出口本数制限", "en": "Three-edge cut: exit bridge limit"},
  "hashi_tech_1C00": {"ja": "市松塗りで橋を追加", "en": "Checkerboard coloring: add a bridge"},
  "hashi_tech_1C01": {"ja": "市松塗りで追加を禁止", "en": "Checkerboard coloring: forbid additions"},
  "hashi_tech_1C02": {"ja": "市松塗りで上限を1本に限定", "en": "Checkerboard coloring: at most one bridge"},
  "hashi_tech_1C10": {"ja": "島の塗り分けで橋を追加", "en": "Island coloring: add a bridge"},
  "hashi_tech_1C11": {"ja": "島の塗り分けで追加を禁止", "en": "Island coloring: forbid additions"},
  "hashi_tech_1C12": {"ja": "島の塗り分けで上限を1本に限定", "en": "Island coloring: at most one bridge"},
  "hashi_tech_1C20": {"ja": "基本AB原理で橋を追加", "en": "Basic AB principle: add a bridge"},
  "hashi_tech_1C21": {"ja": "基本AB原理で追加を禁止", "en": "Basic AB principle: forbid additions"},
  "hashi_tech_1C22": {"ja": "基本AB原理で上限を1本に限定", "en": "Basic AB principle: at most one bridge"},
  "hashi_tech_1C30": {"ja": "拡張AB原理で橋を追加", "en": "Extended AB principle: add a bridge"},
  "hashi_tech_1C31": {"ja": "拡張AB原理で追加を禁止", "en": "Extended AB principle: forbid additions"},
  "hashi_tech_1C32": {"ja": "拡張AB原理で上限を1本に限定", "en": "Extended AB principle: at most one bridge"},
  "hashi_tech_1C40": {"ja": "局所AB原理で橋を追加", "en": "Local AB principle: add a bridge"},
  "hashi_tech_1C41": {"ja": "局所AB原理で追加を禁止", "en": "Local AB principle: forbid additions"},
  "hashi_tech_1C42": {"ja": "局所AB原理で上限を1本に限定", "en": "Local AB principle: at most one bridge"},
  "hashi_tech_1C50": {"ja": "広域AB原理で橋を追加", "en": "Global AB principle: add a bridge"},
  "hashi_tech_1C51": {"ja": "広域AB原理で追加を禁止", "en": "Global AB principle: forbid additions"},
  "hashi_tech_1C52": {"ja": "広域AB原理で上限を1本に限定", "en": "Global AB principle: at most one bridge"},
  "hashi_tech_1C60": {"ja": "AB原理の交差連鎖で橋を追加", "en": "Crossing chain of AB constraints: add a bridge"},
  "hashi_tech_1C61": {"ja": "AB原理の交差連鎖で追加を禁止", "en": "Crossing chain of AB constraints: forbid additions"},
  "hashi_tech_1C62": {"ja": "AB原理の交差連鎖で上限を1本に限定", "en": "Crossing chain of AB constraints: at most one bridge"},
  "hashi_tech_1W00": {"ja": "壁際はさみうち", "en": "Wall-side pincer"},
  "hashi_tech_1M00": {"ja": "最低本数の連鎖", "en": "Minimum bridge count chain"},
  "hashi_tech_1M00_ab": {"ja": "AB原理から最低本数の連鎖", "en": "Minimum bridge count chain from the AB principle"},
  "hashi_tech_1I00": {"ja": "島の出口を限定", "en": "Restrict island exits"},
  "hashi_tech_1I11": {"ja": "島の出口が1つ", "en": "Only one island exit"},
  "hashi_tech_1I12": {"ja": "島の行き止まりを隣に反映", "en": "Propagate island dead end to neighbor"},
  "hashi_tech_1I31": {"ja": "奇数連鎖の行き止まり", "en": "Odd chain dead end"},
  "hashi_tech_1I32": {"ja": "偶数連鎖の孤立回避", "en": "Even chain isolation avoidance"},
  "hashi_tech_1I21": {"ja": "島の2つの出口で孤立を回避", "en": "Two island exits prevent isolation"},
  "hashi_tech_1T01": {"ja": "引かないと仮定", "en": "Assume no bridge"},
  "hashi_tech_1T02": {"ja": "橋を引くと仮定", "en": "Assume a bridge"},
  "hashi_tech_1T031": {"ja": "行き止まりから1方向に限定", "en": "Dead end forces one direction"},
  "hashi_tech_1T032": {"ja": "引き切ると行き止まり", "en": "Exhausting bridges causes a dead end"},
  "hashi_tech_1T1S": {"ja": "追加しないと仮定", "en": "Assume no additional bridge"},
  "hashi_tech_1T2S": {"ja": "1本引くと仮定", "en": "Assume one bridge"},
  "hashi_tech_1T4S": {"ja": "追加する方向を限定して仮定", "en": "Assume restricted bridge directions"},
  "hashi_tech_1T19": {"ja": "仮定で1本追加", "en": "Assumption forces an extra bridge"},
  "hashi_tech_1T29": {"ja": "仮定で橋を禁止", "en": "Assumption forbids a bridge"},
  "hashi_tech_1T39": {"ja": "多段仮定で1本追加", "en": "Nested assumptions force an extra bridge"},
  "hashi_tech_1T41": {"ja": "仮定で行き止まりを確定", "en": "Assumption confirms a dead end"},
  "hashi_tech_1T49": {"ja": "行き止まりの仮定で1本追加", "en": "Dead-end assumption forces an extra bridge"},
  "hashi_tech_901": {"ja": "矛盾・本数が合わない", "en": "Contradiction: wrong bridge count"},
  "hashi_tech_902": {"ja": "矛盾・島が孤立", "en": "Contradiction: isolated island"},
  "hashi_tech_903": {"ja": "矛盾・全島がつながらない", "en": "Contradiction: disconnected islands"},
  "hashi_tech_912": {"ja": "矛盾・残り1で孤立", "en": "Contradiction: isolation with 1 remaining"},
  "hashi_tech_9121": {"ja": "矛盾・残り1で孤立", "en": "Contradiction: isolation with 1 remaining"},
  "hashi_tech_9123": {"ja": "矛盾・残り1で孤立", "en": "Contradiction: isolation with 1 remaining"},
  "hashi_tech_9124": {"ja": "矛盾・残り1で孤立", "en": "Contradiction: isolation with 1 remaining"},
  "hashi_tech_922": {"ja": "矛盾・残り2で孤立", "en": "Contradiction: isolation with 2 remaining"},
  "hashi_tech_9221": {"ja": "矛盾・残り2で孤立", "en": "Contradiction: isolation with 2 remaining"},
  "hashi_tech_9222": {"ja": "矛盾・残り2で孤立", "en": "Contradiction: isolation with 2 remaining"},
  "hashi_tech_9321": {"ja": "矛盾・残り3で孤立", "en": "Contradiction: isolation with 3 remaining"},
  "hashi_tech_990": {"ja": "矛盾・合計本数が不正", "en": "Contradiction: invalid total bridge count"},
  "hashi_tech_9H0": {"ja": "矛盾・白ヒントを含む盤面に解がない", "en": "Contradiction: no solution with unnumbered islands"},
  "hashi_tech_9H1": {"ja": "矛盾・全体接続に必要な2辺が交差", "en": "Contradiction: two required edges cross"},
  "hashi_tech_9H2": {"ja": "矛盾・必要な橋が既にある橋と交差", "en": "Contradiction: a required bridge crosses an existing one"},
  "hashi_tech_9V0": {"ja": "矛盾・橋がループを作る", "en": "Contradiction: bridges form a loop"},
  "hashi_tech_singleExit": {"ja": "島の出口が1つ", "en": "Only one island exit"},
  "hashi_tech_010": {"ja": "完解", "en": "Solved"},
  "hashi_tech_I00": {"ja": "初期盤面", "en": "Initial board"},
  "hashi_tech_000": {"ja": "変化なし", "en": "No change"},
  "hashi_tech_001": {"ja": "チェック済み", "en": "Checked"},
  "hashi_tech_002": {"ja": "残り0本", "en": "No bridges remaining"},
  "hashi_tech_020": {"ja": "仮定成功", "en": "Successful assumption"},
  "hashi_tech_091": {"ja": "未解答（引き残り）", "en": "Unsolved (bridges remaining)"},
  "hashi_tech_092": {"ja": "未解答（孤立）", "en": "Unsolved (isolation)"},
  "hashi_tech_093": {"ja": "複数解あり", "en": "Multiple solutions"},
  "hashi_crossings": {"ja": "（交差考慮）", "en": " (with crossings)"},
  "hashi_solver_stars": {"ja": "hashi-solver の星（手筋優先）", "en": "hashi-solver stars (techniques first)"},
  "hashi_solver_lookahead_stars": {"ja": "hashi-solver の星（先読み優先）", "en": "hashi-solver stars (lookahead first)"},
  "hashi_step_start": {"ja": "問題。橋はまだ引いていません。", "en": "Problem. No bridges have been placed yet."},
  "hashi_step_draw": {"ja": "橋を {n} 本引く", "en": "Place {n} bridge(s)"},
  "hashi_step_block": {"ja": "これ以上引けない辺が {n} つ決まる", "en": "Identify {n} edge(s) where no more bridges can be added"},
  "hashi_step_mark": {"ja": "橋は引かず、行き止まりなどの印だけが進む", "en": "Update marks such as dead ends without placing bridges"},
  "hashi_step_stars": {"ja": "この手の星（hashi-solver）: ★{stars}", "en": "Stars for this step (hashi-solver): ★{stars}"},
  "hashi_step_assume_draw": {"ja": "この辺に橋を引くと仮定", "en": "Assume a bridge is placed on this edge"},
  "hashi_step_assume_block": {"ja": "この辺には（これ以上）引かないと仮定", "en": "Assume no additional bridge on this edge"},
  "hashi_step_trial": {"ja": "仮定: {flow}", "en": "Assumption: {flow}"},
  "hashi_step_current": {"ja": "今回引いた橋", "en": "Bridges placed in this step"},
  "hashi_step_seed": {"ja": "根拠の島", "en": "Islands used as evidence"},
  "news_hashi_v3_title": {"ja": "橋をかけろの難易度と手順を更新しました。", "en": "Hashiwokakero difficulty and steps have been updated."},
  "news_hashi_v3": {"ja": "mukki さんの hashi-solver の新しい版に合わせ、使える手筋が増えました。", "en": " The solver now follows the latest hashi-solver by mukki and knows more techniques."},
  "news_hashi_steps": {"ja": "橋をかけろの手順を 1 手ずつ見られるようになりました。", "en": "Hashiwokakero solutions can now be viewed one step at a time."},
  "hashi_step_count": {"ja": "判定の手数", "en": "Rating steps"},
  "hashi": {"ja": "橋をかけろ", "en": "Hashiwokakero"},
  "hashi_calibration": {"ja": "178 問", "en": "178 puzzles"},
  "hashi_port_license": {"ja": "（mukki さんの", "en": " (Rust port of "},
  "hashi_port_outro": {"ja": "を Rust に移植。MIT）", "en": " by mukki. MIT)"},
  "news_hashi_title": {"ja": "橋をかけろの難易度推定に対応しました。", "en": "Hashiwokakero now gets a difficulty estimate."},
  "news_hashi": {"ja": "唯一解のとき、難易度（★1〜5）といちばん難しい手筋を表示します。判定には、mukki さんの hashi-solver を移植したものを使っています。", "en": " For puzzles with a unique solution, the solver shows a difficulty rating (★1–5) and the hardest technique. The rating uses a port of hashi-solver by mukki."},
  "hw_top_level": {
    "ja": "Lv.{level} {name}",
    "en": "Lv.{level} {name}"
  },
  "hw_top_basic": {
    "ja": "基本",
    "en": "Basics"
  },
  "hw_top_standard": {
    "ja": "定石 {n} マス",
    "en": "Standard shape ({n} cells)"
  },
  "hw_top_residual": {
    "ja": "残りの形 {n} マス",
    "en": "Remaining shape ({n} cells)"
  },
  "hw_top_long_room": {
    "ja": "部屋と周り(長い)",
    "en": "Room and surroundings (long)"
  },
  "hw_top_room": {
    "ja": "部屋と周り",
    "en": "Room and surroundings"
  },
  "hw_top_reserved_cut": {
    "ja": "分断の予約",
    "en": "Reserved cut"
  },
  "hw_top_blocked_window": {
    "ja": "通れない窓",
    "en": "Blocked window"
  },
  "hw_top_two_way_room": {
    "ja": "2 択の形",
    "en": "Two-way room"
  },
  "hw_top_region_count": {
    "ja": "領域の勘定",
    "en": "Region count"
  },
  "hw_top_zigzag_sandwich": {
    "ja": "ジグザグサンド",
    "en": "Zigzag Sandwich"
  },
  "hw_top_three_room_zigzag": {
    "ja": "三連禁によるジグザグ",
    "en": "Zigzag by the Three-Room Rule"
  },
  "hw_top_split_packing_improvised_room": {
    "ja": "分割充填法と即興部屋の組み合わせ",
    "en": "Split Packing with an Improvised Room"
  },
  "hw_top_avoid_split_either_way": {
    "ja": "いずれにせよ分断の回避",
    "en": "Avoiding a Split Either Way"
  },
  "hw_top_three_room_whitening": {
    "ja": "三連禁によるホワイトニング",
    "en": "Whitening by the Three-Room Rule"
  },
  "hw_top_river_propagation": {
    "ja": "川の伝播",
    "en": "River Propagation"
  },
  "hw_top_corner_river_theorem": {
    "ja": "角の川定理",
    "en": "Corner River Theorem"
  },
  "hw_top_edge_creek": {
    "ja": "端の小川",
    "en": "Edge Creek"
  },
  "hw_top_region_penalty": {
    "ja": "領域のペナルティ",
    "en": "Region Penalty"
  },
  "hw_top_short_read": {
    "ja": "短い読み {n} 巡",
    "en": "Short lookahead ({n} rounds)"
  },
  "hw_top_either_way": {
    "ja": "どっちにしても {n} 巡",
    "en": "Either way ({n} rounds)"
  },
  "hw_top_cell_assumption": {
    "ja": "1 マスの仮定 {n} 巡",
    "en": "Single-cell assumption ({n} rounds)"
  },
  "hw_top_cases": {
    "ja": "場合分け",
    "en": "Case analysis"
  },
  "hw_top_whole_board": {
    "ja": "全体の読み",
    "en": "Whole-board lookahead"
  },
  "hw_top_max_packing": {
    "ja": "大部屋の最大充填",
    "en": "Maximum packing in a large room"
  },
  "hw_top_slack": {
    "ja": "余裕値の勘定",
    "en": "Slack counting"
  },
  "hw_top_borrowed": {
    "ja": "借り(手筋で進めず)",
    "en": "Solver fallback"
  },
  "hw_steps": {
    "ja": "手順",
    "en": "Solution steps"
  },
  "hw_step_position": {
    "ja": "{at} / {total} 手め",
    "en": "Step {at} / {total}"
  },
  "hw_step_start": {
    "ja": "マスの色はまだ決まっていません。",
    "en": "No cells have been decided yet."
  },
  "hw_step_first": {
    "ja": "最初へ",
    "en": "First"
  },
  "hw_step_back": {
    "ja": "1 手戻る",
    "en": "Previous"
  },
  "hw_step_next": {
    "ja": "1 手進む",
    "en": "Next"
  },
  "hw_step_last": {
    "ja": "最後へ",
    "en": "Last"
  },
  "hw_step_group": {
    "ja": "基本の手をまとめて進む",
    "en": "Group basic steps"
  },
  "hw_step_used": {
    "ja": "使った手",
    "en": "Techniques used"
  },
  "hw_step_current": {
    "ja": "今回決めたマス",
    "en": "Cells decided this step"
  },
  "hw_step_recent": {
    "ja": "直前の基本の手",
    "en": "Previous basic steps"
  },
  "hw_step_seed": {
    "ja": "手の種",
    "en": "Area used"
  },
  "hw_step_assume": {
    "ja": "仮定",
    "en": "Assumption"
  },
  "hw_explain_basic_a": {
    "ja": "部屋に必要な黒マスがそろえば残りは白マスに、残りすべてが必要なら黒マスに決まります。",
    "en": "The remaining cells are white if the room has enough black cells or black if the room needs them all."
  },
  "hw_explain_basic_b": {
    "ja": "黒マスの上下左右は白マスです。",
    "en": "Cells that share an edge with a black cell are white."
  },
  "hw_explain_basic_c": {
    "ja": "3 連続禁を守るには、3 部屋にまたがる列の残り 1 マスを黒マスにします。",
    "en": "The last undecided cell in this stretch must be black to satisfy the three-room rule."
  },
  "hw_explain_basic_d": {
    "ja": "ここを黒マスにすると白マスが分断されるので、白マスに決まります。",
    "en": "Making this cell black would disconnect the white cells, so it must be white."
  },
  "hw_explain_standard": {
    "ja": "印の形と周りの条件から、黒マスの置き方が絞れます。残った置き方に共通するマスが決まります。",
    "en": "The marked shape and its surroundings limit the possible layouts. Cells shared by those layouts are decided."
  },
  "hw_explain_residual": {
    "ja": "印の範囲には、この部屋でまだ色が決まっていないマスが残っています。残りの黒マスの置き方に共通するマスが決まります。",
    "en": "The marked area contains the room’s undecided cells. The possible layouts for the remaining black cells agree on these cells."
  },
  "hw_explain_room": {
    "ja": "部屋の黒マスの置き方を、周りのマスや分断禁で絞ります。残った置き方に共通するマスが決まります。",
    "en": "Check the room’s black-cell layouts against its surroundings and the white-cell connectivity rule. The remaining layouts agree on these cells."
  },
  "hw_explain_long_room": {
    "ja": "細長い部屋の黒マスの置き方を、周りのマスや分断禁で絞ります。残った置き方に共通するマスが決まります。",
    "en": "Check the long room’s black-cell layouts against its surroundings and the white-cell connectivity rule. The remaining layouts agree on these cells."
  },
  "hw_explain_reserved_cut": {
    "ja": "部屋や 3 連続禁の窓に黒マスを置く場合を調べます。分断禁により、どの場合でも白になるマスが決まります。",
    "en": "Try the possible black-cell placements in the room or the marked stretch across three rooms. The white-cell connectivity rule forces these cells to be white in every case."
  },
  "hw_explain_blocked_window": {
    "ja": "3 連続禁のため、印の窓には黒マスの壁ができます。さらに黒マスを置くと白マスが分断される場所は、白マスです。",
    "en": "The three-room rule forces black cells to block this stretch. A cell that would then disconnect the white cells if black must be white."
  },
  "hw_explain_two_way_room": {
    "ja": "部屋の残りの黒マスは、市松模様の 2 通りに限られます。片方が破綻するので、もう片方に決まります。",
    "en": "The remaining black cells fit only two checkerboard layouts. One leads to a contradiction, so the other is forced."
  },
  "hw_explain_region_count": {
    "ja": "3 連続禁に必要な黒マスの数と、部屋に入る黒マスの数を比べます。両方を満たす置き方に共通するマスが決まります。",
    "en": "Compare how many black cells the three-room rule needs with how many can fit in the rooms. The valid layouts agree on these cells."
  },
  "hw_explain_zigzag_sandwich": {
    "ja": "両側から挟まれた帯で黒が交互に並びます。成り立つ配置に共通する色を確定します。",
    "en": "Black cells alternate in the strip between the two flanks. Mark cells that agree in all remaining placements."
  },
  "hw_explain_three_room_zigzag": {
    "ja": "三連禁で帯の各列に黒が必要です。交互に並ぶ配置を調べ、共通する色を確定します。",
    "en": "The three-room rule requires a black cell in each slice of the strip. Check the alternating placements and mark their common cells."
  },
  "hw_explain_split_packing_improvised_room": {
    "ja": "部屋の外側に置ける黒の上限から、帯に必要な黒の数を求め、残る配置に共通する色を確定します。",
    "en": "Use the maximum number of black cells outside the strip to find how many it needs. Mark cells that agree in the remaining placements."
  },
  "hw_explain_avoid_split_either_way": {
    "ja": "白のつながりを保てる配置を調べ、どの配置でも同じ色になるマスを確定します。",
    "en": "Check the placements that keep the white cells connected. Mark cells that have the same color in every remaining placement."
  },
  "hw_explain_three_room_whitening": {
    "ja": "三連禁を守るのに必要な黒で部屋の黒を使い切るので、ほかの候補を白にします。",
    "en": "The windows that cross two borders use up the rooms’ black cells. Mark the other candidates white."
  },
  "hw_explain_river_propagation": {
    "ja": "両脇の三連禁を使い、白を分断する黒の組み合わせを除いて、川に沿って色を確定します。",
    "en": "Use the three-room rule along the flanks to rule out black cells that would split the white area and deduce colors along the river."
  },
  "hw_explain_corner_river_theorem": {
    "ja": "角の川では斜めの黒が盤端につながります。このつながりで白が分断される置き方を除きます。",
    "en": "A diagonal chain of black cells in a corner river reaches the board edge. Rule out placements where this connection would split the white area."
  },
  "hw_explain_edge_creek": {
    "ja": "端の2部屋で足りない黒を内側の部屋で補います。その数で部屋の黒を使い切れば残りは白です。",
    "en": "The inner room must supply the black cells the two edge rooms cannot. If that uses its full clue, mark the rest white."
  },
  "hw_explain_region_penalty": {
    "ja": "数字のある部屋をいくつかまとめた範囲で、黒マスを置く余裕（ペナルティ）を数えます。余裕を超える置き方はできないので、マスの色が決まります。",
    "en": "Group several numbered rooms and count the penalty budget for placing black cells. A placement that exceeds the budget is impossible, so the cell must have the other color."
  },
  "hw_explain_short_read": {
    "ja": "仮定の印の置き方は {n} 巡以内に破綻します。残った置き方でマスの色が決まります。",
    "en": "The marked assumption leads to a contradiction within {n} rounds. The remaining layout decides these cells."
  },
  "hw_explain_either_way": {
    "ja": "それぞれの置き方を {n} 巡進めます。どの場合でも同じ色になるマスが決まります。",
    "en": "Follow each possibility for {n} rounds. Any cells that agree in every case are decided."
  },
  "hw_explain_either_way_reduced": {
    "ja": "仮定の印の置き方は {n} 巡以内に破綻します。残った場合に共通するマスが決まります。",
    "en": "The marked assumption leads to a contradiction within {n} rounds. The remaining cases agree on these cells."
  },
  "hw_explain_cell_assumption": {
    "ja": "印の色を仮定すると、{n} 巡で破綻します。このマスは逆の色です。",
    "en": "The assumed color leads to a contradiction in {n} rounds. This cell must be the opposite color."
  },
  "hw_explain_cases": {
    "ja": "印の色を仮定して場合を分けると、すべて破綻します。このマスは逆の色です。",
    "en": "With the marked color assumed, every case leads to a contradiction. This cell must be the opposite color."
  },
  "hw_explain_whole_board": {
    "ja": "印の色を仮定して盤面全体を調べると破綻します。このマスは逆の色です。",
    "en": "Following the marked assumption across the whole board leads to a contradiction. This cell must be the opposite color."
  },
  "hw_explain_max_packing": {
    "ja": "部屋に入る黒マスの上限から置き方を絞ります。残った置き方に共通するマスが決まります。",
    "en": "Use the room’s maximum black-cell capacity to narrow the possible layouts. The remaining layouts agree on these cells."
  },
  "hw_explain_slack": {
    "ja": "部屋に入る黒マスの上限と、必要な黒マスの数の差を調べます。その差を超える置き方を除くと、共通するマスが決まります。",
    "en": "Count the difference between the room’s black-cell capacity and its clue. The layouts within that slack agree on these cells."
  },
  "hw_explain_borrowed": {
    "ja": "手筋では進められなかったので、答えから 1 手を借りました。",
    "en": "The available techniques could not make progress, so this step comes from the solver’s answer."
  },
  "score": {
    "ja": "スコア",
    "en": "Score"
  },
  "clues_lamps": {
    "ja": "数字と相互照射禁",
    "en": "Clues and preventing lamps from lighting each other"
  },
  "rescue": {
    "ja": "救出",
    "en": "Rescue"
  },
  "placement_contradiction": {
    "ja": "置くと破綻",
    "en": "Contradictory placements"
  },
  "clue_cases": {
    "ja": "数字まわりの場合分け",
    "en": "Case analysis around clues"
  },
  "lighting_cases": {
    "ja": "照らし手の場合分け",
    "en": "Case analysis for lighting cells"
  },
  "around_clues": {
    "ja": "数字のまわり",
    "en": "Around clues"
  },
  "counting": {
    "ja": "数え上げ",
    "en": "Counting"
  },
  "connectivity": {
    "ja": "連結性",
    "en": "Connectivity"
  },
  "shapes_or_lattice": {
    "ja": "形の列挙・格子点やかべの数の勘定",
    "en": "Shape enumeration / lattice-point or wall counting"
  },
  "numlin_failed": {
    "ja": "ナンバーリンクの解析に失敗しました: {error}",
    "en": "Numberlink solving failed: {error}"
  },
  "search_incomplete": {
    "ja": "{n} (探索未完了)",
    "en": "{n} (search incomplete)"
  },
  "sudoku_remaining": {
    "ja": "手筋で残り {n} マス(紫=仮置きで確定)",
    "en": "{n} cells left by techniques (purple = resolved by assumptions)"
  },
  "sudoku_board": {
    "ja": "{n}×{n}(ブロック {w}×{h})",
    "en": "{n}×{n} ({w}×{h} blocks)"
  },
  "cells": {
    "ja": "{n} マス",
    "en": "{n} cells"
  },
  "remaining_cells": {
    "ja": "手筋では {n} マス残る(表示は途中まで)",
    "en": "{n} cells unresolved by techniques (partial solution shown)"
  },
  "remaining_edges": {
    "ja": "手筋では辺が {n} 本残る(表示は途中まで)",
    "en": "{n} edges unresolved by techniques (partial solution shown)"
  },
  "partial_solution_filled": {
    "ja": "手筋では完解できず(盤面は cspuz の解答)",
    "en": "Techniques could not finish (board shows the cspuz answer)"
  },
  "remaining_cells_filled": {
    "ja": "手筋では {n} マス残る(盤面は cspuz の解答)",
    "en": "{n} cells unresolved by techniques (board shows the cspuz answer)"
  },
  "remaining_edges_filled": {
    "ja": "手筋では辺が {n} 本残る(盤面は cspuz の解答)",
    "en": "{n} edges unresolved by techniques (board shows the cspuz answer)"
  },
  "progress_dfs": {
    "ja": "解析中… 方向レース {done}/{total} · {threads} ワーカー · {seconds} s",
    "en": "Solving… Racing directions {done}/{total} · {threads} workers · {seconds} s"
  },
  "progress_dfs_continuation": {
    "ja": "解析中… 方向 {direction} を探索中{estimate} · {seconds} s",
    "en": "Solving… Searching direction {direction}{estimate} · {seconds} s"
  },
  "progress_sat": {
    "ja": "解析中… {done}/{total}{estimate} · {threads} ワーカー · {seconds} s",
    "en": "Solving… {done}/{total}{estimate} · {threads} workers · {seconds} s"
  },
  "progress_estimate": {
    "ja": " · 推定 {n}%",
    "en": " · estimated {n}%"
  },
  "error_engine": {
    "ja": "ナンバーリンクのエンジンが不明です。",
    "en": "Unknown Numberlink engine."
  },
  "error_workers": {
    "ja": "ワーカー数は1〜64で指定してください。",
    "en": "Workers must be 1..64."
  },
  "error_url": {
    "ja": "puzz.link のナンバーリンクURLを入力してください。",
    "en": "Enter a puzz.link Numberlink URL (or p?numlin/… path)."
  },
  "error_hints": {
    "ja": "問題データが不正です。サイズ・符号・数字のペアを確認してください。",
    "en": "Invalid puzzle hints. Check dimensions, encoding and clue pairs."
  },
  "error_dimensions": {
    "ja": "盤面サイズがこのエンジンの上限を超えています。",
    "en": "Board dimensions exceed this engine’s limits."
  },
  "error_pairs": {
    "ja": "このエンジンの数字ペアは254組までです。",
    "en": "This engine supports at most 254 clue pairs."
  },
  "error_memory": {
    "ja": "メモリが不足しています。ワーカー数を減らしてください。",
    "en": "Insufficient memory. Reduce workers."
  },
  "error_load": {
    "ja": "ソルバーを読み込めませんでした。ページを再読み込みしてください。",
    "en": "Could not load the solver. Reload the page and try again."
  }
};

const validLang = lang => lang === "ja" || lang === "en";
let language = new URLSearchParams(location.search).get("lang");
if (!validLang(language)) {
  try { language = localStorage.getItem("solver-lang"); } catch {}
}
if (!validLang(language)) language = navigator.language?.startsWith("ja") ? "ja" : "en";

export function currentLang() { return language; }

export function t(key, vars = {}) {
  return I18N[key][language].replace(/\{(\w+)\}/g, (match, name) => vars[name] ?? (name === "n" ? CSPUZ_KINDS.length : name === "total" ? CSPUZ_KINDS.length + 1 : match));
}

export function setLang(lang) {
  if (!validLang(lang)) return;
  language = lang;
  try { localStorage.setItem("solver-lang", lang); } catch {}
  applyStatic();
}

export function applyStatic() {
  document.documentElement.lang = language;
  document.title = t("title");
  document.querySelector('meta[name="description"]').content = t("description");
  for (const property of ["og:title", "og:description"]) {
    document.querySelector(`meta[property="${property}"]`).content = t(property.replace(":", "_"));
  }
  for (const node of document.querySelectorAll("[data-i18n]")) node.textContent = t(node.dataset.i18n);
  for (const attr of ["placeholder", "title", "aria-label"]) {
    for (const node of document.querySelectorAll(`[data-i18n-${attr}]`)) {
      node.setAttribute(attr, t(node.getAttribute(`data-i18n-${attr}`)));
    }
  }
  for (const input of document.querySelectorAll('[name="language"]')) input.checked = input.value === language;
}
