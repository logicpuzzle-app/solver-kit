# 移植元との照合

移植元は mukki-kimukki/hashi-solver のコミット `8c9d3f4e591ef648c344564faf9150d3104b4859`。既存の照合器を再生成する場合は、移植元の読み取り専用ツリーから esbuild で束ね、作業用ディレクトリに出力します。以下は依頼時のローカル環境での実行例です。

```sh
upstream=/path/to/hashi-solver            # 移植元の checkout（上のコミット）
oracle_dir=$(mktemp -d)
npx esbuild "$upstream/src/solver/RatingSummary.ts" --bundle --format=esm --platform=node --outfile="$oracle_dir/rating-summary.mjs"
```

`rating-summary.mjs` が書き出す `ratingSummary(url, 仮定の深さ)` を 1 問ずつ呼び、`{id, data}`（例外のときは `{id, error}`）を 1 行ずつ書き出す小さな node のスクリプト（以下 `dump.mjs`）を同じフォルダに置く。複数解の盤面では判定が長引くことがあるので、1 問ごとに別の Worker で動かして時間で打ち切る。

dump.mjs は4列（ID、申告難易度、変種、URL）の TSV を受け取ります。3列の照合用 TSV から変換し、深度4の結果を生成する例です。既存の上流 JSONL を使用するときはこの作業は不要です。

```sh
awk -F '\t' -v OFS='\t' '{print $1,$2,"",$3}' kits/hashi-kit/testdata/corpus.tsv > "$oracle_dir/input.tsv"
node "$oracle_dir/dump.mjs" "$oracle_dir/input.tsv" "$oracle_dir/upstream-d4.jsonl" 4 60
```

リポジトリのルートで実行します。

```sh
cargo build --release --manifest-path kits/hashi-kit/rust/Cargo.toml
for depth in 0 1 4; do
  kits/hashi-kit/rust/target/release/hashi trace kits/hashi-kit/testdata/corpus.tsv --depth "$depth" > "/tmp/hashi-d$depth.jsonl"
  python3 kits/hashi-kit/tools/parity.py "/tmp/hashi-d$depth.jsonl" "kits/hashi-kit/testdata/corpus-upstream-d$depth.jsonl.gz" --numbered-from kits/hashi-kit/testdata/corpus.tsv
done
kits/hashi-kit/rust/target/release/hashi trace kits/hashi-kit/testdata/own.tsv --depth 4 > /tmp/hashi-own.jsonl
python3 kits/hashi-kit/tools/parity.py /tmp/hashi-own.jsonl kits/hashi-kit/testdata/own-upstream-d4.jsonl
```

数字なしの島を含む盤面は Rust 版のみ判定に対応しているため、コーパスの移植元との照合では `--numbered-from` で数字だけの問題を選びます。

このキットは、閉じる範囲が盤面全体になる場合を孤立としないように移植元から変えています（[キットの README](../README.md) の「移植元と変えたところ」）。`corpus.tsv` の数字だけの問題と `own.tsv` では、この変更のあとも移植元と全問一致します。複数解の盤面（`own-multi.tsv`）は移植元と違う結果になるので、照合には使いません。

比較は問題 ID ごとに行い、最初に異なる項目、総件数を表示します。数値の許容誤差は絶対値で 1e-9 です。不一致がある場合の終了コードは 1 です。

コーパスは非公開の照合用データです。公開テストは自作盤面のみを使用します。


## 数字なしの島の健全性

`hashi_kit::rate_checked(board, depth, solution)` は、独立した `count_solutions` で得られた解を使い、各確定手の後に全方向の橋の下限・上限が解と両立するかを検査します。完解時の橋の一覧も照合し、唯一解がある盤面で矛盾を出した場合もエラーにします。

```sh
cargo test --release --manifest-path kits/hashi-kit/rust/Cargo.toml
```

自作の `own-dots.tsv` は全問、`corpus.tsv` は数字なしの島を含む唯一解の問題を対象に、深度 0・1・4 の各手を検査します。コーパスが存在しない環境では対応するテストをスキップします。

一覧をまとめて確かめるときは `examples/check` を使います。複数解の盤面は、探索で見つけた 1 つめの解と突き合わせます（途中の手がその解と両立しなければ `check_failed`）。

```sh
cargo run --release --example check --manifest-path kits/hashi-kit/rust/Cargo.toml -- kits/hashi-kit/testdata/own-multi.tsv 4
```


## 難易度をパズルスクエアの申告に合わせる（puzsq_rating）

`hashi_kit::puzsq_rating(&rating)` は、判定の記録から、パズルスクエアの申告難易度（★1〜★5）に合わせた難易度を返します。定数は次の手順で当てはめました。

```sh
kits/hashi-kit/rust/target/release/hashi trace kits/hashi-kit/testdata/corpus.tsv --depth 4 > /tmp/hashi-d4.jsonl
python3 kits/hashi-kit/tools/fit_puzsq.py kits/hashi-kit/testdata/corpus.tsv /tmp/hashi-d4.jsonl
cargo run --release --example puzsq --manifest-path kits/hashi-kit/rust/Cargo.toml -- kits/hashi-kit/testdata/corpus.tsv   # Rust の値を一覧で出す
```

### 式

★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持ち、下の区切りから順に見て、最初に通らなかった区切りの手前の星にします。小数は、通った区切りと通らなかった区切りの点数の比で決めます。

| 区切り | 使う量 |
|---|---|
| ★1\|2、★2\|3、★3\|4 | hashi-solver の盤面の星、ln(手数)、ln(手筋の種類の数) |
| ★4\|5 | 仮定の手を除いた盤面の星、ln(1 + 仮定を除いた手の「星 − 3」の合計) |

- いちばん上の区切りだけ仮定の手を数えないのは、仮定（先読み）で進む盤面は hashi-solver の星が高く出るのに、申告は ★3 前後が多いためです。hashi-solver が ★5 とする 20 問のうち、申告 ★5 の 9 問は 8 問が仮定なしで、申告 ★2・★3 の 5 問は 4 問が仮定を 4 回以上使っていました。
- 端の区切り（★1\|2 と ★4\|5）は、数の少ない側を重く見て当てはめています（`END_BALANCE`）。重くしないと、数の多い ★2・★4 側に寄って、★1 と ★5 がほとんど出なくなります。
- どの量を増やしても難易度は下がりません（係数はすべて正）。

### 結果

唯一解で完解した 178 問。「1 問ずつ抜く」は、その問題を除いて当てはめた式でその問題を測ったものです。

| | 問題 | hashi-solver の星そのまま | 当てはめ（全問） | 当てはめ（1 問ずつ抜く） |
|---|---:|---:|---:|---:|
| 全部 | 178 | 46.6% | 63.5% | 61.2% |
| 数字だけ | 124 | 50.8% | 62.9% | 59.7% |
| 数字なしの島つき | 54 | 37.0% | 64.8% | 64.8% |

申告の ★ ごとの一致（1 問ずつ抜く）:

| 申告 | 問題 | hashi-solver の星そのまま | 当てはめ |
|---|---:|---:|---:|
| ★1 | 33 | 76% | 64% |
| ★2 | 72 | 38% | 57% |
| ★3 | 51 | 37% | 71% |
| ★4 | 13 | 23% | 23% |
| ★5 | 9 | 100% | 89% |

- ±1 以内は 95.5% → 96.1%、2 段以上のずれは 8 問 → 7 問、順位相関は 0.76 → 0.79。
- ★4 は 13 問しかなく、★3 と ★5 に分かれて当たりにくいままです。
- 比べた別の形: 区切りを 1 本の式（星と ln(手数)）で決める順序ロジットは、全体 55.1%・2 段以上のずれ 1 問でしたが、★1 が 36%、★5 が 33% まで下がりました。`END_BALANCE` の ★1\|2 側を 0.6 に上げても ★1 は 64% のままで、★2 が 53% に下がりました。
- 1 手ごとの星は hashi-solver の値のままです。読み替えるのは盤面全体の難易度だけです。
