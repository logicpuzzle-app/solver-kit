# 計測と難易度の較正

Rust のビルドを先に行う。計測は最大6並列。

```sh
cd kits/shakashaka-kit/rust
cargo build --release --offline
cargo test --release --offline
cargo clippy --release --offline --all-targets -- -D warnings
cargo build --release --offline --target wasm32-unknown-unknown --lib
python3 ../tools/measure.py ../testdata/own.tsv --jobs 6
python3 ../tools/measure.py ../testdata/own-extra.tsv --jobs 6
python3 ../tools/measure.py ../testdata/corpus.tsv --jobs 6 --output /tmp/shakashaka-trace.jsonl
python3 ../tools/stuck.py ../testdata/corpus.tsv --tier 7 --results /tmp/shakashaka-trace.jsonl
python3 ../tools/fit_puzsq.py ../testdata/corpus.tsv /tmp/shakashaka-trace.jsonl --loo
```

`measure.py` は解数、手順の健全性、段階、完解率、時間、探索量を集計する。`--steps` で手順付きの JSONL を保存できる。`stuck.py` は候補が残る盤面と独立探索の解を並べる。`--tier`、`--count`、`--declared`、`--max-cells`、`--results` で対象を選ぶ。

投稿問題およびそれを使う中間結果は非公開。自前111問の検算はコーパスなしでも実行できる。

## 難易度

唯一解が確認できた1,976問（途中まで解けた8問を含む）を対象に、申告難易度の各境界を係数非負のロジスティック回帰で当てはめた。5分割交差検証で盤面の大きさを起点に材料を前進選択した。重みの選択では★1と★5の一致も評価に加えた。材料を固定した上で1問ずつ抜いて係数を推定した。

- 採用材料 — ln(マス数)、ln(1+探索量)、最初の段階1で未確定の割合、ln(1+段階3の手数)、ln(1+段階1の手数)、手詰まり。マス数の係数は全境界で0になった。
- 不採用材料 — 段階2・4〜7の手数、最高段階、段階4以上の手数、1〜3巡の読みの手数、定石使用の有無。
- 境界のクラス重みの指数 — 0、0、0.25、0.5。

| 評価 | 一致 | ±1以内 | 順位相関 | ★1 | ★2 | ★3 | ★4 | ★5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 全問で当てはめ | 62.1% | 98.8% | 0.743 | 26% | 67% | 66% | 56% | 60% |
| 1問ずつ抜いて当てはめ | 61.7% | 98.8% | 0.741 | 26% | 67% | 65% | 56% | 50% |

全問の混同行列（行が申告、列が推定）。

| | ★1 | ★2 | ★3 | ★4 | ★5 |
|---|---:|---:|---:|---:|---:|---:|
| ★1 | 29 | 79 | 4 | 0 | 0 |
| ★2 | 9 | 404 | 178 | 8 | 0 |
| ★3 | 1 | 171 | 573 | 122 | 4 |
| ★4 | 0 | 7 | 139 | 216 | 22 |
| ★5 | 0 | 0 | 0 | 4 | 6 |

完解した1,968問の1問抜き一致61.7%、±1以内98.8%、順位相関0.738。手詰まり8問は一致50.0%、±1以内100%。★5の標本は10問である。

係数は `rust/src/puzsq.rs` に収録した。各境界を順に確認し、最初に通らなかった境界の手前の星を採用する。星の中では上下の境界の点数から小数を求める。推定値は1.00〜5.99。`fit_puzsq.py` の利用時のみ numpy と scipy が必要。

手筋別の集計配列は段階順の `techniques()` と同じ順序（14手筋）。難易度モデルは v1。
