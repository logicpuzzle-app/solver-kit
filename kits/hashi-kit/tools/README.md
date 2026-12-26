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

比較は問題 ID ごとに行い、最初に異なる項目、総件数を表示します。数値の許容誤差は絶対値で 1e-9 です。不一致がある場合の終了コードは 1 です。

コーパスは非公開の照合用データです。公開テストは自作盤面のみを使用します。


## 数字なしの島の健全性

`hashi_kit::rate_checked(board, depth, solution)` は、独立した `count_solutions` で得られた解を使い、各確定手の後に全方向の橋の下限・上限が解と両立するかを検査します。完解時の橋の一覧も照合し、唯一解がある盤面で矛盾を出した場合もエラーにします。

```sh
cargo test --release --manifest-path kits/hashi-kit/rust/Cargo.toml
```

自作の `own-dots.tsv` は全問、`corpus.tsv` は数字なしの島を含む唯一解の問題を対象に、深度 0・1・4 の各手を検査します。コーパスが存在しない環境では対応するテストをスキップします。
