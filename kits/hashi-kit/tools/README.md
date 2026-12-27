# 移植元との照合

移植元は mukki-kimukki/hashi-solver のコミット `585770f398cf63dbcfc2ccff436d1cbde8fe5d6b`。

照合器を再生成する場合は、移植元のツリーから esbuild で束ね、作業用ディレクトリに出力します。

```sh
upstream=/path/to/hashi-solver
oracle_dir=$(mktemp -d)
esbuild "$upstream/src/solver/RatingSummary.ts" --bundle --format=esm --platform=node --outfile="$oracle_dir/rating-summary.mjs"
```

`rating-summary.mjs` が書き出す `ratingSummary(url, 深度, {}, モード)` を各盤面について呼び、`{id, data}`（例外時は `{id, error}`）を1行ずつ JSONL に出力します。一覧は「番号 TAB 申告難易度 TAB URL」の3列です。複数解の盤面では判定が長引くことがあるため、照合器では1問ごとに別の Worker を使って時間で打ち切ります。

新しい版の照合器 `pdump.mjs` がある場合の出力例です（並列数6、1問の上限20秒）。

```sh
node "$oracle_dir/pdump.mjs" kits/hashi-kit/testdata/own.tsv "$oracle_dir/own-technique-d4.jsonl" 4 6 20 technique
```

リポジトリのルートで実行します。

```sh
cargo build --release --offline --manifest-path kits/hashi-kit/rust/Cargo.toml
for mode in technique lookahead; do
  for depth in 0 1 4; do
    if [ "$mode" = lookahead ] && [ "$depth" = 0 ]; then continue; fi
    kits/hashi-kit/rust/target/release/hashi trace kits/hashi-kit/testdata/corpus.tsv --depth "$depth" --mode "$mode" > "/tmp/hashi-$mode-d$depth.jsonl"
    python3 kits/hashi-kit/tools/parity.py "/tmp/hashi-$mode-d$depth.jsonl" "kits/hashi-kit/testdata/corpus-upstream-$mode-d$depth.jsonl.gz"
  done
  for group in own own-dots own-multi; do
    kits/hashi-kit/rust/target/release/hashi trace "kits/hashi-kit/testdata/$group.tsv" --depth 4 --mode "$mode" > "/tmp/hashi-$group-$mode.jsonl"
    python3 kits/hashi-kit/tools/parity.py "/tmp/hashi-$group-$mode.jsonl" "kits/hashi-kit/testdata/$group-upstream-$mode-d4.jsonl"
  done
done
```

比較は問題IDごとに `data` 全体を再帰的に行います。項目の有無、型、配列の長さ・順序、真偽値、文字列は完全一致とし、数値は絶対誤差 1e-9 で照合します。両方がエラーを返した場合も一致とします。不一致があれば最初の異なるパスと双方の値を表示し、終了コード1を返します。

- `--skip reasons,details` を指定すると、その名の項目を全階層で除外します。最終的な一致確認では指定を省きます。
- `--allow-timeout` は移植元の `error: "timeout"` の行を対象外にします。
- `hashi trace --timing` は通常の JSONL に加え、1問ごとの計算秒数と状態の JSONL を標準エラー出力に書き出します。

コーパスは非公開の照合用データです。公開テスト用データは自作盤面です。

## 健全性の検査

`hashi_kit::rate_checked_mode(board, depth, solution, mode)` は独立した `count_solutions` の解を使い、各確定手の後に全方向の橋の下限・上限と解を照合します。完解時の橋の一覧と、唯一解がある場合に矛盾を出していないことも確認します。

```sh
cargo test --release --offline --manifest-path kits/hashi-kit/rust/Cargo.toml
cargo run --release --offline --example check --manifest-path kits/hashi-kit/rust/Cargo.toml -- kits/hashi-kit/testdata/own.tsv 4 technique
cargo run --release --offline --example check --manifest-path kits/hashi-kit/rust/Cargo.toml -- kits/hashi-kit/testdata/own-dots.tsv 4 lookahead
```

自作の3組について深さ4・両モードで移植元の履歴・採点と照合します。唯一解の自作盤面は解の数、完解の答え、各手の健全性も検査します。コーパスのファイルが存在しない環境では対応する検査をスキップします。

一覧をまとめて検査する `examples/check` では、複数解の盤面は探索で見つけた1つ目の解と突き合わせます。


## 難易度をパズルスクエアの申告に合わせる（puzsq_rating）

`hashi_kit::puzsq_rating(&technique, &lookahead)` は、手筋優先・先読み優先の 2 つの判定の記録から、パズルスクエアの申告難易度（★1〜★5）に合わせた難易度を返します。定数は次の手順で当てはめました。

```sh
hashi=kits/hashi-kit/rust/target/release/hashi
$hashi trace kits/hashi-kit/testdata/corpus.tsv --depth 4 --mode technique > /tmp/hashi-technique.jsonl
$hashi trace kits/hashi-kit/testdata/corpus.tsv --depth 4 --mode lookahead > /tmp/hashi-lookahead.jsonl
python3 kits/hashi-kit/tools/fit_puzsq.py kits/hashi-kit/testdata/corpus.tsv /tmp/hashi-technique.jsonl /tmp/hashi-lookahead.jsonl
cargo run --release --example puzsq --manifest-path kits/hashi-kit/rust/Cargo.toml -- kits/hashi-kit/testdata/corpus.tsv   # Rust の値を一覧で出す
```

### 式

★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持ち、下の区切りから順に見て、最初に通らなかった区切りの手前の星にします。小数は、通った区切りと通らなかった区切りの点数の比で決めます（★1 と ★5 は区切りの点数そのものから）。

| 区切り | 使う量 |
|---|---|
| ★1\|2、★2\|3、★3\|4 | 盤面の星（手筋優先と先読み優先の低いほう）、ln(手数)、ln(手筋の種類の数) |
| ★4\|5 | 仮定の手を除いた盤面の星、ln(1 + 仮定を除いた手の「星 − 3」の合計) |

- 手数・手筋の種類・仮定を除いた量は、手筋優先の記録から取ります。
- 盤面の星に 2 つの判定の低いほうを使うのは、解き手は楽なほうの解き方を選べるためです。手筋優先は難しい手筋（AB 原理・全域木など）で進み、先読み優先はそれらを省いて先読みで進みます。178 問のうち 39 問で 2 つの星が違います（先読み優先で仮定を使うのが 39 問、手筋優先では 1 問）。
- いちばん上の区切りだけ仮定の手を数えないのは、仮定（先読み）で進む盤面は hashi-solver の星が高く出るのに、申告は ★3 前後が多いためです。
- 端の区切り（★1\|2 と ★4\|5）は、数の少ない側を重く見て当てはめています（`END_BALANCE`）。重くしないと、数の多い ★2・★4 側に寄って、★1 と ★5 がほとんど出なくなります。
- どの量を増やしても難易度は下がりません（係数はすべて正）。

### 結果

唯一解で、両方の判定が完解した 178 問（申告は ★1 が 33、★2 が 72、★3 が 51、★4 が 13、★5 が 9 問）。「1 問ずつ抜く」は、その問題を除いて当てはめた式でその問題を測ったものです。

| | 問題 | hashi-solver の星そのまま（手筋優先） | 当てはめ（全問） | 当てはめ（1 問ずつ抜く） |
|---|---:|---:|---:|---:|
| 全部 | 178 | 51.1% | 62.9% | 61.2% |
| 数字だけ | 124 | 54.0% | 64.5% | 62.1% |
| 数字なしの島つき | 54 | 44.4% | 59.3% | 59.3% |

申告の ★ ごとの一致（1 問ずつ抜く）:

| 申告 | 問題 | 手筋優先の星そのまま | 先読み優先の星そのまま | 当てはめ |
|---|---:|---:|---:|---:|
| ★1 | 33 | 73% | 73% | 67% |
| ★2 | 72 | 44% | 44% | 57% |
| ★3 | 51 | 39% | 49% | 71% |
| ★4 | 13 | 46% | 62% | 23% |
| ★5 | 9 | 100% | 22% | 78% |
| 全部 | 178 | 51.1% | 51.1% | 61.2% |

- ±1 以内は 95.5%（手筋優先の星そのまま）→ 97.8%、2 段以上のずれは 8 問 → 4 問、順位相関は 0.76 → 0.81。
- ★4 は 13 問しかなく、★3 と ★5 に分かれて当たりにくいままです。
- 移植元の前の版（コミット 8c9d3f4）の記録から当てはめた前の式は、1 問ずつ抜いた一致が 61.2%、±1 以内 96.1%、2 段以上のずれ 7 問、順位相関 0.79 でした。新しい版では、一致は同じで、大きなずれが減っています。
- 比べた別の形（1 問ずつ抜いた一致）: 手筋優先の星だけを使う 60.1%、先読み優先の星だけを使う 60.1%、2 つの星を別々の材料にする 60.7%。
- 1 手ごとの星は hashi-solver の値のままです。読み替えるのは盤面全体の難易度だけです。
