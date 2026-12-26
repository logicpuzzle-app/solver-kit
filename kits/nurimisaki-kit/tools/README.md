# 計測と手詰まりの確認

Rust の CLI を release でビルドしてから、Python 3 で実行する。Python の追加パッケージは不要。

```sh
cd kits/nurimisaki-kit
cargo build --release --offline --manifest-path rust/Cargo.toml
python3 tools/measure.py testdata/own.tsv --jobs 6
python3 tools/measure.py testdata/corpus.tsv --jobs 6 --output <保存先.jsonl>
python3 tools/measure.py testdata/corpus.tsv --jobs 6 --tier 5
python3 tools/stuck.py testdata/corpus.tsv --tier 5 --declared 3 --count 3
python3 tools/stuck.py testdata/corpus.tsv --tier 7 --results <保存先.jsonl>
```

`measure.py` は各行を独立に `trace --count` に渡す。 `--jobs` は1〜6。解の数の内訳、唯一解について健全性、完解数、段階別の問題数、申告難易度別の最高段階と完解率、時間、探索量、手詰まりの面積別内訳を集計する。時間は `trace` の手筋ソルバー部分の値を使う。解を数える時間とプロセス起動の時間は全体の実行時間に含まれる。

`--output` で1問1行の JSONL を保存する。`--steps` を指定すると手の一覧も含める。 `--tier`、`--no-trial`、`--trial-work`、`--total-work`、`--nodes` は CLI に渡す。 `--nodes` の既定値は500万（900マス超は10万）。

`stuck.py` は指定段階で手詰まりになった盤面と独立探索の答えを横に並べる。左が手詰まり盤、右が答え。 `#` は黒、`.` は白、`?` は未定、`o` は数字のない丸。 `--results` を指定するとその JSONL で唯一解かつ手詰まりだった問題を対象にする。

投稿問題を使った JSONL などの中間結果は、リポジトリの外に保存する（他の方の盤面の番号と結果が入るので、公開側に入れない）。

## 難易度の当てはめ（`fit_puzsq.py`）

`puzsq_rating`（`rust/src/puzsq.rs`）の定数を、申告難易度つきの一覧から当てはめ直す。numpy と scipy が要る。

```sh
rust/target/release/nurimisaki trace testdata/corpus.tsv > trace.jsonl
python3 tools/fit_puzsq.py testdata/corpus.tsv trace.jsonl --loo --vectors
```

`--loo` は 1 問ずつ抜いた当てはめの結果、`--vectors` は `puzsq.rs` のテストに使う値を出す。一覧には唯一解の盤面だけを並べる。

### 式

材料は 6 つ: 手筋で解ききれなかったか（0／1）、ln(マス数)、ln(1 + 段階 4 の手数)、ln(1 + 段階 5 の手数)、ln(1 + 段階 6 の手数)、ln(1 + 段階 7 の手数)。★n と ★n+1 の区切りごとにロジスティック回帰で当てはめる。係数は 0 以上に制限する。数の少ない側を重く見る区切りがある（`BALANCE`）。

### 結果（モデル v1、唯一解の 970 問）

| | 一致 | ±1 以内 | 2 以上のずれ | 順位相関 | ★1 | ★2 | ★3 | ★4 | ★5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 全問で当てはめ | 61.2% | 97.5% | 24 | 0.778 | 81% | 55% | 63% | 51% | 89% |
| 1 問ずつ抜いて当てはめ | 60.3% | 97.5% | 24 | 0.773 | 79% | 55% | 62% | 51% | 86% |

1 問ずつ抜いた結果の内訳: 手筋で完解した 911 問は一致 59.7%、解ききれなかった 59 問は一致 69.5%（★5 の 29 問中 28 問を ★5 と判定）。

### 採らなかった材料（10 分割の交差検証の一致。分け方を変えて 3 回の平均）

| 材料 | 一致 |
|---|---:|
| 解ききれず + ln(マス数) + 段階 5〜7 の手数 | 57.1% |
| **上に段階 4 の手数を足す（採用）** | **60.3%** |
| 段階 4・5 の代わりに、読みの回数（1・2・3 回）ごとの手数と `local_cases` の手数 | 60.4% |
| 採用の形で、段階 5 を「2 回の読み」と「3 回の読み + `local_cases`」に分ける | 60.7% |
| 採用の形に、岬のペアを仮定にした手数を足す | 60.0% |
| 段階 6・7 を 1 つにまとめる | 59.1% |

段階 4（1 回の読み）の手数を入れると 3 ポイント上がる。読みの回数ごとに細かく分けても 0.4 ポイント以内しか変わらないので、段階ごとの手数の形にした。係数を制限しない当てはめは、仮置きの手数や解ききれずの係数が負になる区切りが出るので採らなかった。
