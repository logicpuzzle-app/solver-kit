# starbattle-kit

スターバトルを手筋で 1 手ずつ解き、難易度を出す Rust のキット。手筋とは独立に解を数える探索も入っている。

もとは Puzsq Lite のヒント（電球）用に書いた手筋探索で、**このキットが正本**。solver.logicpuzzle.app は `web/wasm` に組み込んで使い、Puzsq Lite・LogicPuzzle Gym のヒントは、機能 `wasm` を付けて組んだ Wasm（`star_hint`）を使う。

マス番号は左上を 0 とする行優先。印は ★ が 1、× が 0、未定が -1。

## 使い方

- `puzzlink::parse(text)`: puzz.link の URL（`starbattle/横/縦/★の数/境界`）を読む。URL 全体でも `starbattle/…` からでもよい。境界のあとに続く `/` や文章は無視する。旗（`v:` など）つきは読まない。逆向きは `puzzlink::to_puzzlink(&puzzle)`。
- `next_hint(&puzzle, &shade, answer, budget, explain)`: いまの盤面から、次の 1 手を返す（ヒントの入口）。`budget` は仮置きに使ってよい時間（ミリ秒。0 は仮置きなし）。
- `next_hint_with(…, limit, explain)`: 上限を `Limit::Millis(ミリ秒)` か `Limit::Work(探索の量)` で渡す。`Work` は仮置きの中の手数を数えて打ち切るので、端末の速さで結果が変わらない。返り値に、その手で使った量が入る。
- `solve(&puzzle, limit)`: 空の盤から最後まで解き、手の一覧・★ のマス・状態（`Solved`／`Stuck`）を返す。答えは渡さないので、手が出なくなった時点で、行・列・部屋の ★ の数と隣接を数えて完解かどうかを決める。
- `solve_within(&puzzle, per_hint, total)`: 仮置きの量を、1 手ごとと盤面全体の両方で抑えて解く。
- `summary(&solved)` と `puzsq_rating(&summary)`: 手数・手筋ごとの回数・点の合計などをまとめ、パズルスクエアの申告難易度（★1〜★5）に合わせた 1.00〜5.99 の値を返す（★n が n.00〜n.99）。
- `count_solutions(&puzzle, max, node_limit)`: 手筋のコードを使わない探索で解を数える。`node_limit` に達したら「決まらない」を返す。
- コマンド: `starbattle rate <URL> [--work N | --budget-ms X]`、`starbattle trace <一覧.tsv> [--work N | --budget-ms X] [--explain]`、`starbattle count <URL>`。
- `cargo run --release --example check -- <一覧.tsv>`: 唯一解の盤面について、各手が解と両立するかを確かめる。

## 手筋

やさしい順に探し、最初に見つかった手を返す。難しい手（囲んで考える・数の幅を持ち回る・仮置きなど）の前に、やさしい手筋で決まる印を先に出す。

| ID | 名前 | 点 |
|---|---|---:|
| `around` | 星のまわり | 0 |
| `full` | 数がそろった列 | 0 |
| `last` | 残りのマス | 0 |
| `placements` | 置き方を並べる | 150 |
| `band` | 行と部屋の数え合わせ | 200（2 本以上は 400） |
| `block` | 部屋をふさぐ | 300 |
| `tiling` | 2×2 に分ける | 400 |
| `reserve` | 予約 | 400 |
| `count` | 数え合わせ（一般） | 1500 |
| `remainder` | 数え合わせの余り | 800 |
| `enclose` | 囲んで考える | 1000 |
| `bounds` | 数の幅を持ち回る | 2000 |
| `overlap` | 行と列の帯を重ねる | 2000 |
| `trial` | 仮置き | 2000 |

点は Puzsq Lite がスターバトルの経験値に使っているものと同じで、難易度の材料に使う（`puzsq::step_points`）。

## 難易度

`puzsq_rating` は、手数と点の合計の 2 つから、★n と ★n+1 の区切りを 1 つずつ決める。定数は、パズルスクエアのスターバトルのうち puzz.link 形式で唯一解、手筋で完解した 270 問の申告難易度に当てはめた。1 問ずつ抜いて当てはめたときの ★ の一致は 55.9%、±1 以内は 98.1%。手順と結果は [tools/README.md](tools/README.md)。

仮置きの上限を時間で決めると、端末の速さで手順が変わる。難易度を出すときは `Limit::Work`（`solve_within`）を使う。

## 先に解を数えること

手筋の検算（各手が解と食い違わないこと）は、唯一解の盤面でだけ行っている。解が複数ある盤面では途中で止まる。solver.logicpuzzle.app では、先に `count_solutions` で解の数を決め、唯一解のときだけ手順と難易度を出す。

## Wasm（ヒント用）

```sh
wasm-pack build kits/starbattle-kit/rust --release --target web --out-name star_hint --out-dir <出力先> -- --features wasm
```

機能 `wasm` を付けると、`star_hint(input_json)` を公開し、時刻に `Date.now()` を使う。付けない `wasm32`（solver の Wasm に組み込むとき）は時刻を読まないので、`Limit::Work` を使う。

## テスト用の盤面

- `testdata/own.tsv`: 自前の 200 問（7×7・8×8 の ★1 個、9×9・10×10 の ★2 個）。`own-trace.jsonl.gz` は、キットにする前の版で解いた手順の控えで、`starbattle trace` の出力と 1 手ずつ一致することを [tools/parity.py](tools/parity.py) で確かめる。
- パズルスクエアの投稿問題を使う照合とテスト（`testdata/corpus*`）は、他の方の盤面なので公開していない。ファイルが無いときは、それを使うテストを飛ばす。

```sh
cd kits/starbattle-kit/rust
cargo test --release
./target/release/starbattle trace ../testdata/own.tsv > /tmp/own.jsonl
python3 ../tools/parity.py /tmp/own.jsonl ../testdata/own-trace.jsonl.gz
```
