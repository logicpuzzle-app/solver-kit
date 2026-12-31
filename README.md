# solver-kit

パズルのソルバーと難易度判定。

| ディレクトリ | 中身 |
|---|---|
| [`packages/solver-kit/`](packages/solver-kit/) | 制約伝播＋バックトラックの抽象ソルバー(TypeScript、npm パッケージ `@logicpuzzle-app/solver-kit`) |
| [`kits/`](kits/) | パズル種ごとの**手筋ソルバー + 難易度判定**(Rust / TypeScript / Python) |
| [`web/`](web/) | [solver.logicpuzzle.app](https://solver.logicpuzzle.app) — puzz.link の URL を解いて難易度を推定するブラウザツール |
| [`vendor/npgenerator/`](https://github.com/logicpuzzle-app/npgenerator) | submodule。数独エンジン(GPL-3.0) |
| [`REJECTED_JA.md`](REJECTED_JA.md) | **試して効かなかった案の記録** |

```sh
git clone --recursive git@github.com:logicpuzzle-app/solver-kit.git
```

submodule を忘れたら `git submodule update --init`。

## ソルバーが2種類ある理由

**`packages/solver-kit` は「解けるか」を、`kits/` は「どの手筋で解けるか」を担当する。**
目的が違うので実装も分けてある。

| | 手筋ソルバー(`kits/`) | 制約エンジン(`packages/solver-kit`) |
|---|---|---|
| 用途 | 難易度の評価・解法の説明 | 一意性の証明・生成 |
| 出力 | どの手筋が何回発火したか | 解が何通りあるか |

状態は共有しない。解の検証も独立に実装してあり、片方のバグがもう片方に伝染しない。

## kits の現状

puzsq(パズルスクエア)の人手評価つきコーパスで較正している。

| | 言語 | 較正 | 完解率 | 人手評価との完全一致 | モデル |
|---|---|---:|---:|---:|---|
| [ヤジリン](kits/yajilin-kit/README_JA.md) | Rust / TS / Python | 8,822 問 | — | **59.9%** | v5 |
| [スリザーリンク](kits/slitherlink-kit/README_JA.md) | Rust | 1,585 問 | — | — | v1 |
| [ぬりかべ](kits/nurikabe-kit/README_JA.md) | Rust | 1,234 問 | **86.1%** | 58.0% | v1 |
| [美術館](kits/akari-kit/README_JA.md) | Rust | 2,591 問 | **99.8%** | **62.8%** | v1 |
| [へやわけ](kits/heyawake-kit/README_JA.md) | Rust | 7,357 問 | **99.99%** | **64.8%** | v4 |
| [橋をかけろ](kits/hashi-kit/README.md) | Rust | 178 問 | **100%** | 61.2% | v3 |
| [スターバトル](kits/starbattle-kit/README.md) | Rust | 270 問 | **99.6%** | 55.9% | v1 |
| [四角に切れ](kits/shikaku-kit/README.md) | Rust | 418 問 | **100%** | 61.2% | v1 |
| [ダブルチョコ](kits/dbchoco-kit/README.md) | Rust | 1,825 問 | **100%** | 59.8% | v1 |
| [LITS](kits/lits-kit/README.md) | Rust | 3,713 問 | **99.5%** | 69.8% | v1 |
| [シャカシャカ](kits/shakashaka-kit/README.md) | Rust | 1,976 問 | **99.6%** | 63.3% | v2 |
| [ぬりみさき](kits/nurimisaki-kit/README.md) | Rust | 970 問 | **98.6%** | 58.8% | v3 |

ヤジリンは3ポートが**同じ入力に対してバイト単位で同じ出力**を返す。整数演算だけで
書いてあり、ゴールデン(`kits/yajilin-kit/typescript/testdata/expected/`)が正典。

橋をかけろは、mukki さんの [hashi-solver](https://github.com/mukki-kimukki/hashi-solver)（MIT）を Rust に移植したもの。
手筋と星の基準は hashi-solver のもの（手筋優先・先読み優先の 2 通りの判定）で、盤面全体の難易度だけを申告難易度に合わせて読み替えている
(一致率は 1 問ずつ抜いて確かめた値。[記録](kits/hashi-kit/tools/README.md))。

スターバトルは、Puzsq Lite のヒント用に作った手筋探索を移したもの。手筋はやさしい順に 14 種類で、最後が仮置き。

ぬりみさきは、手筋を 8 つの段階（基本・数字の向き・つながり・形の手筋・短い読み・仮置き・入れ子の仮置き・場合分け）に分けている。難易度は速い既定の上限で解いた記録から出し（解ききれないことも材料にする）、解ききれなかった盤面の手順は長い上限で求め直す（963 問、99.3% で手順が最後まで出る）。サイトでは、mukki さんが足した局所の手筋 15 種（幅 2 の穴、数字と壁の距離、③の正方形、角の岬の配置など）を入れた手順で解き、難易度もその手順に当てはめた式（v3）で出す。表の値はこの形のもの。局所の手筋を入れない標準の `solve` と式（v2。完解率 98.0%、一致 60.2%）もキットに残している。白地のつながりは、岬である丸を通り道にしないで数える。形の手筋（禁止形・くぼみ・封鎖・岬のペアなど）の名前と考え方は、解き手の方々の解説に合わせた。

## 難易度の考え方

**主軸は「その問題を解くのに要った読みの段階」。**手間の合計(手筋の発火数や
仮置きの回数)は、同じ段階の中で順序をつけるためだけに使う。

人間は「基本手筋だけ」「数え上げまで要る」「仮置きが要る」という言い方で難しさを表す。
手筋ソルバーは安い段階から始めて止まったら 1 段ずつ上げるので、**到達した最大の段階が
そのまま「その問題を解くのに最低限必要な手筋の集合」**になる。

較正して確かめてある。ヤジリンの 5-fold CV 一致率:

| モデル | 一致率 |
|---|---:|
| 手間だけ | 57.4% |
| 段階を主軸に | 58.7% |
| ＋「手筋だけでどこまで進めたか」 | **59.7%** |

へやわけだけは形が違う。手筋の段階が 12 まであり、到達した段階では問題が分かれなく
なったので(全体の 73% が段階 5〜7 に入る)、**各段階が止まった時点でどれだけ残っていたか**を
足し合わせてスコアにしている。「手筋だけでどこまで進めたか」を段階ごとに取ったもので、
一致率は 59.8% → 65.0%(6,931 問のとき。[記録](kits/heyawake-kit/README_JA.md#難易度較正2026-12-20puzsq-6931-問))。

手筋の発火数そのものは難易度をほとんど説明しない。10×10 の完解問題で申告★1/★2/★3 の
発火数の中央値を並べると、どの手筋も ±10% 以内で重なる — **発火数は難易度ではなく
盤面の広さで決まっている。**

## 開発のきまり

- **規則の採否は好みでなく計測で決める。** 効かなかったものは残さず、理由と数字を
  [REJECTED_JA.md](REJECTED_JA.md) に書く。やることの追跡は
  [Issues](https://github.com/logicpuzzle-app/solver-kit/issues)
- **指標は4つ見る。** 完解率は階段関数なので手筋1つの効果が見えにくい。
  確定率・仮置きなし完解率・段階の分布を併せて見る
- **3言語ポートはバイト単位で一致させる。** 整数演算のみ。ゴールデンは
  `make-golden.sh` で再生成し、各言語の `verify.sh` を通す
- **手筋を足したら `trace` で1問追う。** 盤面を書き換えながら判定して古い連結情報を
  使うバグを、これで見つけた

## テスト

```sh
cargo test --release --manifest-path kits/nurikabe-kit/rust/Cargo.toml   # 各 kit
cd kits/yajilin-kit/typescript && sh verify.sh                            # 3ポートの一致
cd packages/solver-kit && npm run test:run                                # TS ライブラリ
```

CI([`.github/workflows/ci.yml`](.github/workflows/ci.yml))が同じものを回す。

## 移植元について

各キットの設計書に出てくる `PuzzleTools/sdvx`、`PuzzleTools/gridkit`、
`PuzzleTools/semiexp`、`PuzzleTools/pzprjs` は**このリポジトリの外にある参照実装**。
手筋の移植元や puzz.link URL 仕様の正典として参照しているだけで、ビルドには要らない。

## ライセンス

MIT（[`LICENSE`](LICENSE)）。ただし `vendor/npgenerator` は GPL-3.0-or-later（元の NPGenerator 2007 由来）で、
それを含む `solver_wasm`（`web/wasm`）は GPL-3.0-or-later で配布する。
移植元・同梱物のクレジット（cspuz_core、Glucose / MiniSat、rowscan_dfs、cspuz-solver2、myamya 氏の sdvx、mukki 氏の hashi-solver）は
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) を参照。

## 公開リポジトリについて

難易度の較正に使った投稿問題のコーパス（`kits/*/testdata/corpus.tsv` など）は、問題の権利が各作者にあるため含めていない。
`fetch_corpus.py` などの取得・較正スクリプトはそのまま置いてあるが、コーパスが無いと動かない。
