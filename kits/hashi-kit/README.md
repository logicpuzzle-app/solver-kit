# hashi-kit

橋をかけろの難易度の判定と、解の数の探索を行う Rust のキット。

hashi-solver（https://github.com/mukki-kimukki/hashi-solver 、MIT License、Copyright (c) 2021-2026 mukki）のコミット 585770f を Rust に移植したもの。移植元のライセンスは [LICENSE-hashi-solver](LICENSE-hashi-solver) に収録している。

## 使い方

- `hashi_kit::rate(url, max_trial_depth)`: 手筋優先で解き、1手ごとの手筋・根拠・点数・星と、盤面全体の星を返す。仮定の深さの既定は 4（移植元の画面と同じ）。
- `hashi_kit::rate_mode(url, max_trial_depth, mode)` と `rate_checked_mode(board, max_trial_depth, solution, mode)` はモードを指定する。
- `hashi_kit::puzsq_rating(&technique, &lookahead)`: 手筋優先・先読み優先の 2 つの `rate_mode` の結果から、パズルスクエアの申告難易度（★1〜★5）に合わせた 1.00〜5.99 の値を返す（★n が n.00〜n.99）。使う量は、hashi-solver の盤面の星（2 つの判定の低いほう）・手数・手筋の種類の数と、仮定の手を除いた難しい手の量。当てはめの手順と結果は [tools/README.md](tools/README.md)。
- `Board::parse(url)` と `count_solutions(&board, limit, node_budget)`: 手筋とは独立に解を数える。
- コマンド: `hashi rate <URL> [--depth N] [--mode technique|lookahead]`、`hashi trace <一覧.tsv> [--depth N] [--mode technique|lookahead]`、`hashi count <URL>`。
- `cargo run --release --example check -- <一覧.tsv> [深さ] [technique|lookahead]`: 唯一解の盤面について、判定の各手が解と両立するかを確かめる。

URL は `hashi`・`hashikake`・`bridges` のどの名前でも読める。末尾の `/` と、URL のあとに空白をはさんで続く文章は無視する。旗（`v:` など）つきは読まない。

## 移植元との関係

数字だけの盤面と数字なしの島（URL の `.`）を含む盤面を扱う。すべての白丸を1本以上の橋でつなぐ移植元の既定のルールに従い、数字だけの盤面と白丸つきの盤面の両方で移植元の判定・採点を再現する。

難易度判定のモードは、手筋優先（`Mode::Technique`）と先読み優先（`Mode::Lookahead`）の2つ。後者ではカットの偶奇、接続経路の本数制限、市松塗り、島の塗り分け、AB原理、交差連鎖、全域木の判定などを省く。

`noLoop`、`allowZeroWhite`、手筋ごとの有効・無効、探索順や難易度段階の個別変更は移植の対象外。照合の手順は [tools/README.md](tools/README.md) を参照。

## 複数解の盤面での判定

自作の複数解データを深さ4・手筋優先で判定した結果。移植元が時間内に結果を返した全問で、履歴・採点・表示の全項目が一致した。

| 盤面 | 照合対象 | 未完 | 矛盾 | 完解 |
|---|---:|---:|---:|---:|
| 数字だけ | 6,046 | 6,039 | 7 | 0 |
| 白丸つき | 1,507 | 1,507 | 0 | 0 |

数字だけの組の18問は移植元が20秒の上限でタイムアウトしたため、照合対象から外した。

## 先に解を数えること

難易度判定は複数解の盤面にも適用できる。**呼ぶ側は先に `count_solutions` で解を数え、唯一解のときだけ `rate` の結果を使う**。`rate` の答えが探索の解と違ったら、難易度は出さない（`web/wasm` はそうしている）。

## テスト用の盤面

`testdata/own*.tsv` は自作の盤面（公開してよい）。`testdata/corpus.tsv` と `corpus-upstream-*.jsonl.gz` は Puzsq の問題とその判定結果で、他の方のものなので公開リポジトリには入れない。
