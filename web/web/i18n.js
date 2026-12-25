import { CSPUZ_KINDS } from "./sdk/cspuz-kinds.js";

export const I18N = {
  "other_cspuz_puzzles": {"ja": "その他（対応パズル一覧を参照）", "en": "Others (see supported puzzles)"},
  "supported_puzzles": {"ja": "対応パズル（日英名）", "en": "Supported puzzles (Japanese / English)"},
  "cspuz_support": {"ja": "ナンバーリンクと、cspuz が対応する{n}種を解けます。うち数独・スリザーリンク・ヤジリン・ぬりかべ・美術館・ましゅ・へやわけは難易度も推定します。", "en": "Numberlink and the {n} types supported by cspuz. Difficulty is also estimated for Sudoku, Slitherlink, Yajilin, Nurikabe, Akari, Masyu and Heyawake."},
  "common_cells": {"ja": "確定しているマスのみ", "en": "Cells determined in all solutions"},
  "example_solution": {"ja": "解の一例", "en": "One example solution"},
  "undetermined": {"ja": "判定できず", "en": "Could not determine uniqueness"},
  "unsupported_puzzle": {"ja": "対応していないパズルです。", "en": "Unsupported puzzle type."},

  "lead": {
    "ja": "puzz.link の URL を貼ると、パズルを解いて唯一解かどうかと解答を示します。対応は{total}種です。数独・スリザーリンク・ヤジリン・ぬりかべ・美術館・ましゅ・へやわけは難易度も推定します。すべてブラウザ内(WebAssembly)で動きます。",
    "en": "Paste a puzz.link URL to solve the puzzle, check whether its solution is unique and view the answer. {total} puzzle types are supported. For Sudoku, Slitherlink, Yajilin, Nurikabe, Akari, Masyu and Heyawake, difficulty is also estimated. Everything runs in your browser (WebAssembly)."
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
    "ja": "の人手評価との較正に基づく推定です。スリザーリンクとヤジリンは盤面の大きさで補正しますが、数独は 9×9 の較正をそのまま使うため、それ以外の大きさでは★がずれることがあります。",
    "en": ". Slitherlink and Yajilin ratings account for board size. Sudoku uses 9×9 calibration, so ratings for other sizes may be less accurate."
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
    "ja": "8,822 問",
    "en": "8,822 puzzles"
  },
  "masyu_calibration": {
    "ja": "2,712 問",
    "en": "2,712 puzzles"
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
    "ja": "puzz.link の URL から{total}種のパズルを解き、唯一解かどうかと解答を示すソルバー。数独など7種は難易度も推定。ブラウザ内で動作。",
    "en": "Solve {total} puzzle types from a puzz.link URL, check uniqueness and view the answer. Difficulty is also estimated for seven types including Sudoku. Runs in your browser."
  },
  "og_title": {
    "ja": "LogicPuzzle Solver — {total}種のパズルに対応",
    "en": "LogicPuzzle Solver — {total} puzzle types"
  },
  "og_description": {
    "ja": "puzz.link の URL から{total}種のパズルを解き、唯一解かどうかと解答を示します。数独など7種は難易度も推定。",
    "en": "Solve {total} puzzle types from a puzz.link URL and check uniqueness. Difficulty is also estimated for seven types including Sudoku."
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
  "hardest_technique": {
    "ja": "最高手筋: {name}",
    "en": "Hardest technique: {name}"
  },
  "hardest_technique_label": {
    "ja": "最高手筋",
    "en": "Hardest technique"
  },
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
  "shape_enumeration": {
    "ja": "形の列挙",
    "en": "Shape enumeration"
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
