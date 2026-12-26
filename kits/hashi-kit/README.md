# hashi-kit

橋をかけろの難易度の判定と、解の数の探索を行う Rust のキット。

hashi-solver（https://github.com/mukki-kimukki/hashi-solver 、MIT License、Copyright (c) 2021-2026 mukki）のコミット 8c9d3f4 を Rust に移植したもの。移植元のライセンスは [LICENSE-hashi-solver](LICENSE-hashi-solver) に収録している。

## 使い方

- `hashi_kit::rate(url, max_trial_depth)`: 手筋で解き、1 手ごとの手筋・点数・星と、盤面全体の星を返す。仮定の深さの既定は 4（移植元の画面と同じ）。
- `hashi_kit::puzsq_rating(&rating)`: `rate` の結果から、パズルスクエアの申告難易度（★1〜★5）に合わせた 1.00〜5.99 の値を返す（★n が n.00〜n.99）。使う量は、hashi-solver の盤面の星・手数・手筋の種類の数と、仮定の手を除いた難しい手の量。当てはめの手順と結果は [tools/README.md](tools/README.md)。
- `Board::parse(url)` と `count_solutions(&board, limit, node_budget)`: 手筋とは独立に解を数える。
- コマンド: `hashi rate <URL> [--depth N]`、`hashi trace <一覧.tsv> [--depth N]`、`hashi count <URL>`。
- `cargo run --release --example check -- <一覧.tsv> [深さ]`: 唯一解の盤面について、判定の各手が解と両立するかを確かめる。

URL は `hashi`・`hashikake`・`bridges` のどの名前でも読める。末尾の `/` と、URL のあとに空白をはさんで続く文章は無視する。旗（`v:` など）つきは読まない。

## 移植元との関係

- 数字だけの盤面では、移植元と手順・点数・星が一致する（[tools/README.md](tools/README.md) の照合）。
- **数字なしの島**（URL の `.`）は移植元が扱えないので、このキットで足した。ルールは「橋の本数は自由（1 本以上）、全体が 1 つにつながる」。数字の合計や偶奇を根拠にする手筋（市松塗り・島の塗り分け・AB 原理・奇数偶数連鎖・1 辺／2 辺カットの偶奇・全域木の本数制限・最低本数の連鎖・壁際はさみうち）は、数字なしの島がある盤面では使わない。足した手筋は `1U01`（数字なしの島・引けるのは 1 方向）。

## 注意: 先に解を数えること

移植元は、複数解の盤面でも「完解」と判定することがある（仮定の中で、実際には存在しない矛盾を見つける場合がある）。移植もこの動きを再現する。`testdata/own-multi.tsv` がその例で、どれも解が 2 つ以上あるのに完解になる。

そのため、**呼ぶ側は先に `count_solutions` で解を数え、唯一解のときだけ `rate` の結果を使う**。`rate` の答えが探索の解と違ったら、難易度は出さない（`web/wasm` はそうしている）。唯一解の盤面では、確かめた範囲（Puzsq の 178 問と自作の約 900 問）で、どの手も解と両立した。

## テスト用の盤面

`testdata/own*.tsv` は自作の盤面（公開してよい）。`testdata/corpus.tsv` と `corpus-upstream-*.jsonl.gz` は Puzsq の問題とその判定結果で、他の方のものなので公開リポジトリには入れない。
