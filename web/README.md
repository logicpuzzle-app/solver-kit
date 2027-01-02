# solver-web — LogicPuzzle Solver

puzz.link の URL を貼ると、ブラウザ内(Rust → WebAssembly)で解くツール。数独・スリザーリンク・ヤジリン・ぬりかべ・美術館・ましゅ・へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ は難易度も推定する。cspuz の141種は唯一性判定と解答に対応（上記14種を含む）。ナンバーリンクも解の有無・唯一性判定と解答図に対応。

- 本番: https://solver.logicpuzzle.app
  (App Hosting URL: https://solver--puzzle-square.asia-east1.hosted.app)
- 数独: `vendor/npgenerator`(NPGenerator V2.0.2 Rust リライト、GPL-3.0)
- ヤジリン: `kits/yajilin-kit`(難易度 v6)
- スリザーリンク: `kits/slitherlink-kit`
- ぬりかべ: `kits/nurikabe-kit`
- 美術館: `kits/akari-kit`
- ましゅ: `kits/masyu-kit`
- へやわけ: `kits/heyawake-kit`(難易度 v7)
- 橋をかけろ: `kits/hashi-kit`(難易度 v3、[hashi-solver](https://github.com/mukki-kimukki/hashi-solver) by mukki の Rust 移植、MIT)
- スターバトル: `kits/starbattle-kit`（難易度 v1）
- 四角に切れ: `kits/shikaku-kit`（難易度 v1）
- ダブルチョコ: `kits/dbchoco-kit`（難易度 v1）
- LITS: `kits/lits-kit`（難易度 v1）
- シャカシャカ: `kits/shakashaka-kit`（難易度 v2）
- ぬりみさき: `kits/nurimisaki-kit`（難易度 v3。局所の手筋を入れた手順）
- ナンバーリンク: cspuz_core fork の SAT cube-and-conquer / rowscan_dfs の Row-scan DFS(ともに MIT、難易度判定なし)
- 一般パズル: cspuz_core（MIT、プリビルド済み wasm を共有）
- 生成機能は初期スコープ外(エンジン側には存在する)

## 構成

```
wasm/         Rust クレート(npgen と kits/* を path 依存でラップ)
web/          静的フロントエンド(素の HTML/JS/CSS + web/pkg の wasm)
web/worker.js wasm 実行用 Web Worker(重い盤面でも UI が固まらない。
              実行中の再送信は worker を作り直して前の処理を打ち切る)
server.js     App Hosting 用の express 静的サーバー
scripts/parity.mjs  ネイティブ CLI と wasm の出力一致検証

**wasm を作り直したら parity を取ること。** 同じソースから作っていても、
ビルド直後の書き込み途中のバイナリを掴むとずれた結果が出る
(実際に一度、古いバイナリを見て「DP が食い違う」と誤診した)。
```

## 難易度判定

- 難易度を推定する種類は共通の目盛りで小数レーティングを出す。キットの内部の値(`rating_hundredths`)は、
  ★の切り替わる境界(バンド閾値)を x.5 に置いた線形補間で、0.50〜5.49。四捨五入すると★に一致する。
- **画面と SDK の表記は、内部の値に 0.5 を足したもの**(1.00〜5.99。例: 内部 3.78 → ★4(4.28))。
  ★n が n.00〜n.99 になり、整数部分が★の数になる(`web/sdk/rating.js`)。キットの CLI が出す
  `RATING` と `raw.rating_hundredths` は内部の値のまま。
- **数独**: npgen の DP(手筋のみ・仮置きなし)+ 手詰まりペナルティ
  `DP_eff = DP + 700 × 未確定マス数`。★バンド閾値 887 / 10,404 / 23,257 / 42,401。
  較正記録は `../tmp/npgen-puzsq-sudoku-fit.md`(puzsq 211 問、Spearman 0.79)。
  npgen の answer_kind は生成用の手筋ベース判定なので使わず、解の個数は
  wasm 側のバックトラックで厳密に数える(上限 500 万ノード)。
- **ヤジリン**: 答えと解の数は yajilin-kit の既定の解き方で出し、難易度は人間の手筋の段階(`human`)で
  解き直して測る(難易度モデル v6 = 手筋ごとの重み×進んだ回数、puzsq 8,631 問、目標は補正申告)。
  唯一解で解答図ができていれば答えを先に返す。既定の解き方で解ききれなかった盤面は、測り終えた図に差し替える。
  1,300 マスを超える盤面は難易度を測らない(`rating_skipped`)。詳細欄にモデル版を表示。
  手筋で解ききれた盤面は、解く手順を `raw.steps` に入れる。1 手は
  `{ kind, level, basic, blacks, whites, hlines, vlines, hbars, vbars, reasons }`。`kind` は手筋の種類(1〜28。24 以降は、ほかの手筋が止まったあとの最後の手段)、
  `level` はその段階、`basic` は基本手筋の手かどうか。マスは `[x, y]`、線(`hlines`・`vlines`)と線なし(`hbars`・`vbars`)は
  左または上のマスで表す。`reasons` はキットが記録した理由の名前(日本語)。基本手筋は理由ごとに 1 手に分ける。
- **スリザーリンク**: slitherlink-kit の正規化スコア DPN とバンド(1,585 問、Spearman 0.74)。
  バンド→★対応: intro/easy=★1, medium=★2, hard=★3, expert=★4, fiendish=★5。
  手詰まり時のみ探索で唯一解判定(CLI と同じ 200,000 ノード上限)。
- **へやわけ**: 難易度モデル v10 は通常ソルバーの集計、人間の順で使った手筋、部屋の充填から難易度を推定する（puzsq 7,357 問）。
  推定難易度と最高手筋を表示し、一意で人間の順でも完解した盤面は手順を表示する。解答と解の数は採点より先に返す。
  不定形へやわけ（長方形でない部屋や、部屋を仕切らない太線を含む盤面、puzz.link の `heyawacky/`）も同じ規則で扱う。
  白マスの並びは太線を 2 本またげない。変種の印（`v:`）がある URL は対象外。
  手筋だけで解き切れなかった場合は探索で解の数を数える（100 マスまで 2,000,000 ノード、広い盤面ではマス数に反比例）。
  複数解の盤面や、探索上限内で解の個数が決まらなかった盤面には cspuz も使う。
  手筋と採点の詳細は [へやわけキットの README](../kits/heyawake-kit/README_JA.md#人間の順と難易度-v10) を参照。

- **橋をかけろ**: hashi-kit の難易度モデル v3 は、hashi-solver の 2 通りの判定（手筋優先・先読み優先）の記録（盤面の星の低いほう・手数・手筋の種類の数と、仮定の手を除いた難しい手の量）を、パズルスクエアの申告難易度に合わせて読み替える（`hashi_kit::puzsq_rating`。当てはめの記録は `kits/hashi-kit/tools/README.md`）。1 手ごとの星は hashi-solver の値。
  解の数と唯一解の解答図を先に返し、手筋で解き直して難易度、最難手筋、判定の手数を返す。
  手筋で解き切れない盤面でも唯一解の解答図は表示できる。複数解・探索上限・URL の読み取り失敗では cspuz による再判定を行う。

## ビルド

wasm は**ローカルでプリビルドしてコミットする**(App Hosting のビルド環境は Node のみ)。

```
cd wasm
ROOT=$(git rev-parse --show-toplevel)
RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup --remap-path-prefix=$ROOT=/solver-kit" \
  wasm-pack build --release --target web --out-dir ../web/pkg
```

`--remap-path-prefix` は、組んだ wasm に手元のフォルダーの絶対パスが文字列として残らないようにするための指定
（`strings web/pkg/solver_wasm_bg.wasm | grep -c "$HOME"` が 0 になることを確かめる）。
wasm-pack が `web/pkg` に作る `.gitignore` と `*.d.ts` は消す。

ローカル確認:

```
npm install && npm start   # http://localhost:8964
```

パリティ検証(数独はpuzsq較正コーパス全211問、ヤジリンなど各キットはコーパスから40問サンプル。
各キットのネイティブ CLI を `cargo build --release` で作っておく):

```
node scripts/parity.mjs <sudoku-raw.json> <results.tsv> 40
```

## ナンバーリンク

Numberlink URL を入力すると、解くボタンの隣に設定アイコン(⚙)が出る。既定ではエンジンも
ワーカー数も**自動**で、設定パネルはアイコンを押したときだけ開く(`?engine=` / `?threads=` が
URL にあるときは開いた状態で表示)。
既定のエンジンは**ハイブリッド**（値は `auto`）で、Row-scan DFS と協調 SAT を並走させ、
先に結論を出した方を採る。協調 SAT は、フロー制約つきの SAT を複数のワーカーで動かし、短い学習節を
交換しながら、探索範囲(キューブ)を動的に割り直す。400 セル以下(20×20 まで)では DFS を先に始め、
0.5 秒で終わらなければ SAT を加える。それより大きい盤面は両方を同時に始める。
2026-12-14 に 20×20〜36×20 の難しい 11 盤面を合計 8 ワーカーで測った。それまでの版(400 セル以下は
DFS のみ、フロー制約なし)は 4 盤面が 300 秒で打ち切りだった。協調 SAT を入れる前のハイブリッド
(単体 SAT + cube + DFS)と比べると、10 盤面で速くなり、11 盤面の合計は 866 秒から 330 秒になった。
残る 1 盤面は新旧とも DFS が解き、差は 1 割ほど。盤面ごとの値は `web/numlin/README.md` にある。
易しい盤面は DFS が 0.2 秒前後で解く。
自動のワーカー数は `min(navigator.hardwareConcurrency || 4, 8)`
を 1/2/4/8 に丸めた値。パネルのトグルは「ハイブリッド / 並列SAT / 行走査DFS」「自動 / 1 / 2 / 4 / 8」で、
パネルには自動が選ぶ組み合わせも表示する。`?engine=dfs&threads=4` で事前選択でき(`threads` は
必ず 1/2/4/8 に丸める)、`url` も指定できる。最後の選択は localStorage の `numlin-engine` /
`numlin-threads` に保存する("auto" も保存値になる)。

両エンジンとも自明な迂回(2×2 に線が 3 本以上入る形)を禁じて、経路の形が異なる解だけを数える。
そのため経路の形で唯一でも、空きマスを通って線を迂回させた別解がありうる。SDK の `solve` は
そのような唯一解の後に cspuz-solver2 と同じ検査(`web/numlin/detour.js`、`find_another_answer` の移植)を
行い、別経路があれば `solutions: "2+"`・`answerKind: "example"` とし、`raw.detour`(迂回経路のセル番号)・
`raw.canonical_answers: 1` を付ける。解答図には迂回経路を赤の破線で描く。

`web/numlin.js` がページ内の Scheduler を駆動し、module Web Worker で探索する。
ハイブリッドでは DFS に1個、協調 SAT に(選択したワーカー数 − 1)個を使う。DFS は8方向を1ワーカーで
順に比較してから、有望な方向の探索を続ける。協調 SAT はワーカー 0 が探索と調整役(節の置き場と
キューブの割り当て)を兼ね、ワーカー間のやり取りは postMessage で行う(SharedArrayBuffer は使わない)。
ワーカー数が 1 のときは、400 セル以下なら DFS を 0.5 秒動かしてから SAT に引き継ぎ、それより大きい
盤面は最初から SAT を使う。結果のワーカー数は同時に動く上限で、SAT を始める前に DFS が解いたときは
DFS の分だけになる。
「並列SAT」を選ぶと、選択したワーカー数で cube を探索する。400セル以下(20×20まで)では
単体 SAT Worker を1個追加し、即時に競争させる(layout C)。それより大きい盤面は
cube のみ(layout A)。結果のワーカー数は追加分を含む実際の作成数を表示する。
DFS は8方向を比較して有望な方向の探索を継続する。選択したワーカー数は並列に
方向を開始する上限で、比較済みの状態を保持するため、全方向の比較では累計8個を作成する。
結果にはこの実際の作成数を表示する。メモ化は24ビット(1ワーカーあたり128 MiB)。
探索継続中は推定進捗率を表示する。DFS の推定値は探索木を二進分数で粗く評価したもので、
大きく外れることがあり、残り時間の推定ではない。
中断・問題の切り替え・ページ離脱で両エンジンの Worker を終了する。

解答図には最初の解を表示する。SAT は解数を上限2まで数え、DFS は全解を数えるため
表示を「2 以上」に抑える。**難易度判定は未対応**。
SAT は既定の shortcut 正規化・strong cube rules・wedge SAT rules に基づく判定であり、
正規化前の幾何学的に異なる全経路を数えるものではない。
既存の `web/pkg` のRustエンジンとは独立しており、SharedArrayBufferやCOOP/COEPは不要。

- SAT: **cspuz_core fork · SAT cube-and-conquer (MIT)**。2026-11-07 から cube の釣り合い検証は
  2 分割ではなく 32 子の分割推定と DFS 進捗率推定で行う(隠れた大きな cube を実行前に割る)。
  2026-12-14 から 225 セル以上の盤面で冗長なフロー制約を加える(`--flow auto`)。
  `web/numlin/LICENSE-cspuz_core.txt` に上流およびSATバックエンドのライセンスを同梱。
- DFS: **rowscan_dfs · Row-scan DFS (MIT, wand125)**。2026-12-14 から方向比較中の断片カットと
  外周の予約(`race-cut`・`rim-owners`)が既定で有効。
  `rowscan_dfs/LICENSE` を `web/numlin/LICENSE-rowscan_dfs.txt` に同梱する。

エンジンのファイルは公開リポジトリ https://github.com/wand125/numlin-solver の `web/` から取る。
ソースの版は `web/README.md` の表にある(現在は cspuz_core `8513845`、rowscan_dfs `ffceba7`)。
`web/build.sh` で2つの wasm をプリビルドし、`web/www/` から `scheduler.js`、`worker.js`、
`cspuz_solver_backend.js`、`cspuz_solver_backend.wasm`、`dfs_solver.js`、`dfs_solver.wasm`、
`dfs_worker.js`、`dfs_scheduler.js` をまとめて `web/numlin/` にコピーし、`cmp` で一致を確認する。
`answer.js` は SDK 用の描画オプションを足してあるので上書きしない。

ビルドは `nice -n 15`、Cargo 4 jobs。コピーしたエンジンファイルを直接編集しない。
ライセンスも再確認し、ローカルサーバーでmodule Worker・解答図・中断を検証する。
SAT の既存の実装・検証記録は `NUMLIN-INTEGRATION.md` を参照。

`npm start` の起動後、Node 22以降とChromeがあれば `node scripts/numlin-check.mjs` で
専用headlessブラウザの統合検証を実行できる。`BASE` で接続先、`CHROME` で実行ファイルを
指定する。`SKIP_LARGE=1` は20×20の完走のみ省略し、中断・切り替えは検証する。

## デプロイ(Firebase App Hosting)

プロジェクト `puzzle-square`、バックエンド `solver`(asia-east1、ローカルソースデプロイ)。

```
firebase deploy --only apphosting --project puzzle-square
```

カスタムドメイン `solver.logicpuzzle.app` は Firebase コンソール
(App Hosting → solver → ドメインを追加)+ Cloud DNS(logicpuzzle.app ゾーン)にレコード追加。

## 外部サイトから使う（SDK v1）

Puzsq などの別オリジンから、ビルドなしで ES module を読み込める。解析は呼び出し元の
ブラウザ内で実行し、Worker・wasm は solver の配信元から取得する。

```js
const sdk = await import(/* webpackIgnore: true */
  "https://solver.logicpuzzle.app/sdk/v1/index.js");

if (sdk.supportedKind(url)) {
  const controller = new AbortController();
  const result = await sdk.solve(url, {
    signal: controller.signal,
    onProgress: progress => console.log(progress),
    engine: "auto",
    threads: "auto",
  });
  console.log(result);
  const svg = sdk.renderAnswer(result, { labels: { answer: "解答", problem: "問題" } });
  container.replaceChildren(...(svg ? [svg] : []));
  // controller.abort() で中止できる。
}
```

- `VERSION`: SDK のバージョン文字列（現在 `"1.43.0"`）。
  1.43.0 でぬりかべに余裕の割り振り（かべの数の余裕をどのシマが使うかの場合分け）が加わり、難易度がモデル v6 になった（`rating`・`stars`・`raw.dp` の値が一部の問題で変わる。`difficultyVersion` は 6）。入れ子の仮置きでも進まなかった、かべの少ない問題の一部が解ける。結果の `raw` に `split_branches`（調べた場合の数。回らなかった問題では 0）が加わった。
  1.42.0 でぬりかべの外周の並べ方の数え方を締め（弧を取るシマの広がりを、シマが入りきる長方形で数える）、難易度がモデル v5 になった（`rating`・`stars`・`raw.level`・`raw.dp` の値が変わる。`difficultyVersion` は 5）。浅い仮置きや入れ子の仮置きで解ける問題が少し増える。結果の形は変わらない。
  1.41.0 で宮城県仙台市（cspuz）のマス単位のモデルが速くなった。市の形の検査を、前回の検査からあとに線が決まった・戻ったところの市だけ調べ直す形にした。探索の中身（答え・矛盾の回数）は変わらず、検査の時間だけが減る（82 問のうち解ける盤面の合計で約 1.5 倍、大きい盤面で約 2 倍）。結果の形は変わらない。
  1.40.0 でぬりかべのかべの数の勘定が、外周の並べ方（外周を 1 周したときの、シマとかべの並び）も数えるようになり、難易度がモデル v4 になった（`rating`・`stars`・`raw.level`・`raw.dp` の値が変わる。`difficultyVersion` は 4）。数字が外周から離れている盤面で、手筋や浅い仮置きで解ける問題が増えた。結果の形は変わらない。
  1.39.0 で宮城県仙台市（cspuz）が速くなり、解ける盤面が増えた。cspuz_core の fork に冗長な制約のモデルを 2 つ（マス単位・市単位）入れ、2 つのワーカーで同時に走らせて先に終わったほうを採る。答えはどちらも同じ。結果の `raw.variant`（0 = マス単位、1 = 市単位）に勝ったほうが入る。ほかの種類の結果は変わらない。
  1.38.0 でぬりみさきの手順に局所の手筋 15 種（幅 2 の穴、白の伸び先、数字と壁の距離、③の正方形、角の岬の配置など。mukki さん作）が加わり、難易度がモデル v3 になった（`rating`・`stars`・`raw.rating_hundredths`・`raw.top_technique`・`raw.tier`・`raw.steps` の値が変わる。`difficultyVersion` は 3）。`raw.techniques` は 37 手筋になり、`rank` は段階順に並べたときの順位に変わった（1.37.0 まではキットの 22 手筋の一覧の順位）。既定の上限で手筋だけで解ける盤面が増えた。
  1.37.0 でぬりかべの手筋にかべの数の勘定（かべが足りない盤面で、シマが四角く詰まる・外周に寄る読み）が加わり、難易度がモデル v3 になった（`rating`・`stars`・`raw.level`・`raw.dp` の値が変わる。`difficultyVersion` は 3）。`raw` に `wall_count_slack`（かべの数の余裕。数えられない盤面では `null`）と `wall_count_cells`（かべの数の勘定で確定したマスの数）が加わった。`raw.level` の 4 は形の列挙・格子点やかべの数の勘定。引数と結果の形は同じ。
  1.36.0 でぬりかべの手筋に格子点の勘定（格子点理論）が加わり、難易度がモデル v2 になった（`rating`・`stars`・`raw.level`・`raw.dp` の値が変わる。`difficultyVersion` は 2）。`raw` に `lattice_slack`（格子点の余裕。数えられない盤面では `null`）と `lattice_cells`（格子点の勘定で確定したマスの数）が加わった。`raw.level` は 1〜8（4 は形の列挙・格子点の勘定、7 は 2 段の入れ子の仮置き、8 は手筋では未完）。引数と結果の形は同じ。
  1.35.0 で四角に切れが65,536マス（256×256相当）まで対応した。上限を超える盤面は `status: "invalid"`、`errorKey: "error_dimensions"` を返す。
  1.34.0 で四角に切れが難易度・手順つきの `kit` になった。
  1.33.0 で LITS・シャカシャカ・ダブルチョコは、独自ソルバーだけで判定できる盤面が増えた。LITS とシャカシャカは、手筋で盤面が埋まれば唯一解と判定する（ダブルチョコと同じ）。この 2 種は、難易度と手順を出す大きさの上限が 2,500 マスから 20,000 マスになった（ダブルチョコは 2,500 マスのまま）。LITS とダブルチョコは 900 マスを超える盤面も手筋で解く。このため、大きい盤面では `unlimited` を付けなくても結果が出るまでの時間が延びることがある（2,500 マスのダブルチョコで 1 分ほど）。LITS は、幅が 2 マスの盤面で手筋ソルバーが正しい置き方（行末をまたぐ S 字形）を候補から落としていた誤りを直した。複数解の盤面を唯一解としていた判定が正しくなり、幅 2 の唯一解の盤面では、答えは同じまま手順と難易度が変わることがある。`solve` に `unlimited` が加わり、手筋が既定の上限で止まった盤面を上限なしで解き続けられる（下の `solve` の説明。solver.logicpuzzle.app のページはこれを付けて呼ぶ）。この 3 種の `raw` に `more_pending` が加わった（`solve` の結果では常に `false`）。上限なしで解き直すのは既定の上限で解ききれなかった盤面だけなので、既定の上限で解けていた盤面の結果は変わらない（上の幅 2 の LITS を除く）。
  1.32.0 でダブルチョコは、解の数の探索が打ち切られても手筋で盤面が埋まれば唯一解と判定し、cspuz を呼ばなくなった。
  1.31.0 でダブルチョコが難易度・手順つきの `kit` になった。
  1.30.0 でヤジリンの判定が速くなり、最後の手段の読み方と上限の数え方が変わった（止まるまでの手順と難易度は同じ。最後の手段を使う盤面では `raw.steps` と `rating` が変わることがあり、`kind` 26 は出なくなった。引数と結果の形は同じ）。1.29.0 でシャカシャカの手順が形の定石の名前（0 の斜め・壁から 1 マスの黒マス・黒マス挟み など 25 手筋）で出るようになり、難易度が v2 になった。1.28.0 でヤジリンに、手筋が止まったあとの最後の手段（広い場合分けと、矢印の組の勘定・禁止形・場合分けを使う長い読み）が加わり、`raw.steps` の `kind` が 24〜28 まで増えた。1.27.0 で LITS が難易度・手順つきの `kit` になった。1.26.0 でシャカシャカが難易度・手順つきの `kit` になった。1.25.0 でましゅの仮置きが線の端と丸の通り方の場合分けになり、難易度がモデル v5 になった（`rating`・`stars`・`raw.level` の値が変わる。`difficultyVersion` は 5。引数と結果の形は同じ）。1.24.0 でヤジリンの難易度がモデル v6 になった（`rating`・`stars` の値が変わる。`difficultyVersion` は 6。`raw.level` は 1〜10 の手筋の段階、`raw.dp` は v6 の点数になり、`raw` に `rating_pending`・`rating_skipped`・`steps` が加わった）。ヤジリンでも `onPartial` が呼ばれる。1.23.0 で橋をかけろが hashi-solver の新しい版に合わせた判定になり、難易度がモデル v3 になった（`rating`・`stars`・手順の値が変わる。`difficultyVersion` は 3。`raw` に `hashi_solver_lookahead_stars` が加わった。引数と結果の形は同じ）。1.22.0 でぬりみさきの難易度がモデル v2 になり（`rating`・`stars` の値が変わる。`difficultyVersion` は 2）、`solve` に `steps` オプション、結果に `stepsPending` が加わった（下記）。1.21.0 でましゅの手筋が増え（通路・内と外・くびれ）、難易度がモデル v4 になった（`rating`・`stars`・`raw.level` の値が変わる。`difficultyVersion` は 4。引数と結果の形は同じ）。1.20.0 でぬりみさきが難易度・手順つきの `kit` になった。1.19.0 でましゅの難易度がモデル v3 になった（`rating`・`stars` の値が変わる。`difficultyVersion` は 3。引数と結果の形は同じ）。1.18.0 でスターバトルが難易度・手順つきの `kit` になった。
  1.17.1 で橋をかけろの判定が、全体がつながる場合を孤立としないようになった（引数と結果の形は同じ）。1.17.0 で橋をかけろの難易度が v2 になり、手順表示に対応した。1.16.0 で橋をかけろが難易度つきの `kit` になり、答えと解の数を先に渡すようになった。1.15.0 でへやわけの難易度が v10 になり、最高手筋と手順に「領域のペナルティ」（`region_penalty`）が加わった。1.14.0 でへやわけの難易度が v9 になり、最高手筋と手順に8つの手筋が加わった（結果の形は同じ）。1.13.0 でへやわけの難易度が v8 になった（結果の形は同じ）。1.12.0 でへやわけの難易度付き結果に `raw.steps` が加わった。1.11.0 でへやわけの難易度が v7 になり、最高手筋に「通れない窓」と「2 択の形」が加わった（結果の形は同じ）。1.10.0 でへやわけの難易度が v6 になり、最高手筋に「分断の予約」と「領域の勘定」が加わった（結果の形は同じ）。1.9.0 で `solve` に `onPartial` を足した（へやわけは答えと解の数を先に渡し、難易度はあとから。`onPartial` を渡さなければ結果は 1.8.0 と同じ）。1.8.0 でへやわけの難易度が v5 になった（結果の形は同じ）。1.7.0 で `supportedKind` が puzz.link の `heyawacky`(不定形へやわけ)にも `heyawake` を返すようになった（結果の形は同じ）。1.6.0 で `rating` を 0.5 大きい表記(★n = n.00〜n.99)に変えた。1.5.0 でへやわけが難易度つきの `kit` に
  なった（それまでは `cspuz`。引数と結果の形は同じ）。1.4.0 でナンバーリンクの `engine: "auto"` が
  全サイズでハイブリッドになった（引数と結果の形は 1.3.0 と同じ。協調 SAT が解いたときは
  `raw.winner` が `"coop"` になる）。
- `supportedKind(url)`: `sudoku` / `slitherlink` / `yajilin` / `nurikabe` / `akari` /
  `masyu` / `heyawake` / `hashi` / `star_battle` / `nurimisaki` / `shakashaka` / `lits` / `dbchoco` / `shikaku` / `numlin`、または生成一覧の `key`、未対応なら `null`。
  `key` は元ソースのモジュール名（例: `star_battle`、URL は `starbattle`）。
  種別の検出だけを行い、盤面のパース・解析は行わない。
  puzz.link URL と `p?kind/...`・クエリ部分を受け付ける。
  スリザーリンクの URL は `slither`、ましゅは `mashu` / `masyu` / `pearl`、橋をかけろは `hashi` / `hashikake` / `bridges` に対応する。
- `solve(url, { signal, onProgress, onPartial, engine = "auto", threads = "auto", steps = false, unlimited = false } = {})`:
  `Promise<SolveResult>`。`engine` は `auto` / `sat` / `dfs`、`threads` は `auto` または
  1〜64 の整数（DFS は同時実行最大8）。両オプションはナンバーリンクだけに適用する。
  自動選択は上記「ナンバーリンク」節と同じ。`onProgress` もナンバーリンクのみで、
  `{status, engine, done, total, percent, threads, wall_ms}`、DFS はさらに `stage, direction` を受け取る。
  `percent` は推定不能な間 `null`。コールバックの例外は解析に影響しない。
  `onPartial` は、難易度の測定に時間がかかる種類（ヤジリン・へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ）で、答えと解の数が決まった時点に
  1 回だけ呼ばれる。引数は `SolveResult` と同じ形で、`ratingPending` が `true`、`rating`・`stars` は `null`。
  唯一解で解答図が完成しているときだけ呼ばれる（複数解・解なし・cspuz での解き直しが要る盤面では呼ばれない。`unlimited` を付けたときの例外は下）。
  このあと `solve` の Promise が難易度の入った結果で解決する。中止したときは `aborted` で解決する。
  `steps`（既定は `false`）を `true` にすると、ぬりみさきで、既定の上限では手筋で解ききれなかった唯一解の盤面について、
  難易度を出したあとに長い上限で手順（`raw.steps`）を求め直す（数秒〜数十秒かかることがある）。このとき `onPartial` が
  もう 1 回、`stepsPending` が `true`・`rating` 入りの結果で呼ばれ、そのあと Promise が解決する。求め直しても
  解ききれなかった場合は `raw.steps` が `null` のまま、`raw.steps_failed` が `true` になる。難易度（`rating`）は
  求め直しの前後で変わらない。`steps` を付けなければこの段は動かず、結果の出る速さは今までどおり。
  `unlimited`（既定は `false`）を `true` にすると、シャカシャカ・LITS・ダブルチョコ・四角に切れで、手筋ソルバーが既定の上限で止まった盤面を、
  作業量の合計に上限を置かずに解き続ける。LITS・シャカシャカ・四角に切れの深い仮置きと、ダブルチョコの長い読みは、1 手あたりの作業量の枠も外れる。
  短い読みなど、手筋の定義にあたる個別の上限は残り、その範囲で使える手がなくなれば手詰まりで終わる。いつ終わるかは決まらないので、待てないときは `signal` で止める。
  解の数がまだ決まっていない盤面では cspuz を並行して走らせ、先に決まったほうを採る。手筋が先に解ききれば cspuz を止めて
  その結果を返す。cspuz が先に複数解・解なしと判定すれば手筋を止める。cspuz が先に唯一解と判定したときは、`onPartial` が
  `ratingPending` が `true`・解答図入りの結果で呼ばれ、手筋が終わってから Promise が解決する（解ききれば難易度と手順が入り、
  解ききれなければ、既定の上限で止まったときの `raw`（手順なし）に cspuz の解答図を合わせた結果になる）。
  シャカシャカで `raw.blank_fits` が `true` の盤面（下のシャカシャカの説明）は、cspuz とキットで解の数え方が違うので、
  cspuz が先に終わっても手筋の結果を待ち、手筋が解ききれなかったときだけ cspuz の判定を使う。
  付けなければ、既定の上限で止まった盤面は今までどおり cspuz だけで判定する。
- `renderAnswer(result, { doc = document, labels = {}, step } = {})`: `SVGSVGElement | null`。
  `solve()` の結果から解答盤面を生成する。解が表示できない場合は本体ページと同じ問題盤面・
  途中盤面を返す。`status !== "ok"`・`raw` がない・描画できない場合は `null`。
  `labels.answer` / `labels.problem` は `aria-label`（既定値は `"Answer"` / `"Problem"`）。
  `doc` には生成先の Document を指定できる。SVG は白背景と描画属性を持ち、solver の CSS や
  i18n の読み込みは不要。`viewBox` と既存の上限幅を持つため、呼び出し側の CSS で
  `svg { max-width: 100%; height: auto; }` を指定して縮小できる。
  へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ の `raw.steps` がある場合、`step` に 0 から `raw.steps.length` までの整数を指定すると、
  その手までに確定した盤面を返す。0 は問題盤面で、最後の手では解答と同じマスの色・橋の本数・★・三角形・ブロックの境界線がそろう（スターバトルの手順図では ×、ぬりみさき・シャカシャカ・LITSでは白の点、ダブルチョコでは線なしの辺に × も表示）。
  手順図の `aria-label` は `labels.step` で指定できる（既定値は `"Solution steps"`）。
  `step` を省略した場合や有効な手順がない場合は通常の解答図を返す。

へやわけの `raw.steps` は、唯一解で人間の順の手順が最後まで得られた場合に、難易度と一緒に返る。
`onPartial` の結果には含まれない。各手の `key`、`level`、`extent` は `raw.top_technique` と同じ規則で決まる。
`cells` と `assume` は `[x, y, 色]` の配列で、左上が `[0, 0]`、黒は 1、白は 0。
`seed` は `{ room: [[x, y], …] }`、`{ window: [[x, y], …] }`、`{ cell: [x, y] }`、または `null`。
基本の手では `rule`（`"a"` から `"d"`）、破綻した巡が記録されている読みでは `rounds`、
答えから借りた手では `borrowed: true` も返る。
領域のペナルティでは、`region_penalty` に範囲の座標 `cells`、部屋数 `room_count`、格子点数 `P`、
数字の合計 `N`、余り `rest`、決め手の種類 `reasons`（`lines`・`dead`・`floating`）を返す。

橋をかけろのキットの `raw` は以下の形で返る。座標の原点は左上の `[0, 0]`。

| 項目 | 内容 |
|---|---|
| `kind` | `"hashi"` |
| `cols`, `rows` | 盤面の列数・行数 |
| `islands` | `[[x, y, 数字], …]`。数字なしの島は `-1` |
| `bridges` | `[[x1, y1, x2, y2, 本数], …]`。唯一解のときだけ入り、本数は 1 または 2 |
| `status` | `"COMPLETED"` または `"STOPPED"`（解数探索を打ち切った場合） |
| `solutions` | `"0"` / `"1"` / `"2+"` / `"?"` |
| `unknown` | 解答が決まっていれば 0、それ以外は 1 |
| `rating_hundredths` | 難易度の内部値（整数）、未評価なら `null` |
| `rating_pending` | `onPartial` の唯一解結果では `true`、最終結果は `false` |
| `top_technique` | `{ code, label, rating_hundredths, depth }` または `null`。`code` は手筋コード、`label` は日本語名、`depth` は仮定の深さ（通常手筋は 0） |
| `step_count` | 難易度を判定した手数（整数）、未評価なら `null` |
| `hashi_solver_stars` | hashi-solver の表示の星（手筋優先の判定。小数 1 桁）、未評価なら `null` |
| `hashi_solver_lookahead_stars` | hashi-solver の表示の星（先読み優先の判定。小数 1 桁）、未評価なら `null` |
| `steps` | 手順の配列。各手は `{ code, label, stars_hundredths, basic, bridges, blocked, checked, targets, trial }`。未評価なら `null` |
| `difficulty_version` | `3` |

各手の `bridges` は増えた橋、`blocked` は上限が下がった辺で、いずれも解答の橋と同じ座標形式。本数は変化分。
`checked` と `targets` は島の座標の配列。手の星は hashi-solver の目盛り（盤面の難易度と同じ数値形式）で、星のない手は `null`。
`trial` は仮定がある場合に `{ depth, rows, terminal }` を返す。行には `code, label, kind, depth, bridges, blocked` が入り、入れ子の仮定は深さを増やして並ぶ。それ以外は `null`。

唯一解でも手筋で解き切れない場合は `rating_hundredths`、`top_technique`、`step_count`、`hashi_solver_stars`、`hashi_solver_lookahead_stars`、`steps` が `null` になる。
手順（`steps`）と `top_technique` は手筋優先の判定のもの。数字なしの島を含む盤面も、解の数・解答・難易度に対応する。

スターバトル（`starbattle`）のキットの `raw` は以下の形で返る。マス番号は左上から行優先で 0 始まり。

| 項目 | 内容 |
|---|---|
| `kind` | `"star_battle"` |
| `cols`, `rows` | 盤面の列数・行数 |
| `star_count` | 1 行・1 列・1 部屋あたりの ★ の数 |
| `rooms` | マスごとの部屋番号の配列 |
| `stars` | 答えの ★ のマス番号の配列。唯一解以外は空 |
| `status` | `"COMPLETED"` または `"STOPPED"`（解数探索を打ち切った場合） |
| `solutions` | `"0"` / `"1"` / `"2+"` / `"?"` |
| `unknown` | 答えが決まっていれば 0、それ以外は 1 |
| `rating_hundredths` | 難易度の内部値（整数）、未評価なら `null` |
| `rating_pending` | `onPartial` の唯一解結果では `true`、最終結果は `false` |
| `top_technique` | `{ id, rank }`（手筋 ID、0 始まりの順位）、未評価なら `null` |
| `step_count` | 判定の手数（整数）、未評価なら `null` |
| `unsolved` | 手筋で残った未定マス数。完解なら 0、手筋探索をしていない場合は `null` |
| `difficulty_version` | `1` |
| `steps` | `[{ technique, rank, basic, stars, crosses, focus, assumed }, …]`、未評価なら `null` |

各手の `technique` はキットの手筋 ID、`rank` は `around` の 0 から `trial` の 13 まで。
`basic` は rank が 2 以下のとき真。 `stars`・`crosses` はその手で確定したマス番号、`focus` は根拠のマス番号。
`assumed` は仮置きの手で `{ cell, star }`（仮置きしたマス番号と ★ なら真）を返し、その他は `null`。
手筋で行き詰まっても唯一解の答えは表示できる。900 マスを超える場合は難易度測定を省く。
キットが ★ の配置を完了した時点で未記入のマスがあれば、最後の手順図で × を補う。

ぬりみさき（`nurimisaki`）のキットの `raw` は以下の形で返る。マス番号は左上から行優先で 0 始まり。

| 項目 | 内容 |
|---|---|
| `kind` | `"nurimisaki"` |
| `cols`, `rows` | 盤面の列数・行数 |
| `clues` | マスごとの丸の配列（-1 は丸なし、0 は数字なしの丸、正の整数は数字つきの丸） |
| `black` | 答えの黒マス番号の配列。答えが未確定なら空 |
| `status` | `"COMPLETED"` または `"STOPPED"`（解数探索の上限） |
| `solutions` | `"0"` / `"1"` / `"2+"` / `"?"` |
| `unknown` | 答えが決まっていれば 0、それ以外は 1 |
| `rating_hundredths` | 難易度の内部値（整数）、未評価なら `null` |
| `rating_pending` | 2 段めの難易度測定が予定されていれば `true` |
| `top_technique` | `{ id, tier, rank }`（手筋で行き詰まった場合は `name_ja, name_en` も含む）、未評価なら `null` |
| `tier`, `step_count` | 使った最高段階、手数。未評価なら `null` |
| `unsolved` | 残った未定マス数。完解なら 0、未評価なら `null` |
| `difficulty_version` | `3` |
| `techniques` | `[{ id, tier, rank, name_ja, name_en, text_ja, text_en }, …]`、手筋で完解した場合のみ |
| `steps` | `[{ technique, tier, rank, basic, black, white, focus, assumed, end, pivot, rounds, chain, depth, cases }, …]`、手筋で完解した場合のみ |
| `steps_pending` | `solve` に `steps: true` を付けたときの途中結果（`onPartial`）でだけ `true`。長い上限で手順を求めている |
| `steps_failed` | 長い上限でも手順が最後まで求められなかったときだけ `true` |

`rank` は、37 手筋（標準の 22 と局所の手筋 15）を段階の低い順（同じ段階の中ではキットの一覧の順）に並べたときの 0 始まりの順位。結果の中でいちばん大きい `rank` の手筋が `top_technique`。 `basic` は段階 1 の基本の手（`cape_exit`・`square`・`not_cape`・`sight`・`black_exists`）で真。局所の手筋（`hole_two` など）は段階 1 でも偽。
`black`・`white` はその手で確定したマス番号、`focus` は根拠のマス番号。
`assumed` は仮に置いたマスと色の配列 `[{ cell, black }, …]`。仮置きと1マスの読みは1つ、岬のペアは2つ、その他は空。
読みの手（仮に置いて簡単な手を進めると矛盾する手）では、`rounds` が進めた回数（1〜3）、
`end` が行き着く矛盾（`"black_square"` / `"white_square"` / `"dead_end"` / `"cape"`）、
`chain` が矛盾までに決まるマスと色の配列 `[{ cell, black }, …]`、`pivot` が岬のペアに使った丸のマス番号（岬のペア以外は `null`）。
読み以外の手では `rounds` が `null`。手順図では、仮に置いたマスを破線、`chain` を薄い印で示す。
読みで進める「簡単な手」は、基本の手に加えて、段階 1 の局所の手筋（穴埋め、白の伸び先）から決まる色を含む。`basic` が真の 5 手筋だけで進めたものとは限らない。
仮置き（`trial`・`nested_trial`）と場合分け（`case_split`）の手では、`depth` が仮定の重なり（仮置きは 1、入れ子の仮置きは 2〜3、
場合分けは木の深さ）。片方の色の矛盾で決まった仮置きでは、`assumed` が矛盾した色、`end` が行き着く矛盾（読みの 4 種に加えて、
白地が分かれる `"split"`、黒マスがなくなる `"no_black"`）、`chain` が矛盾までに決まるマス。場合分けでは `cases` が
矛盾に行き着いた場合の数、`focus` が仮定したマスと場合を分けたマス（12 マスまで）。それ以外の手では `depth`・`cases` が `null`。
難易度は既定の上限で解いた記録から出す。既定の上限で行き詰まった場合も難易度を推定し、`steps` は `null`、`unsolved` が残りのマス数になる
（`solve` に `steps: true` を付けると、長い上限で求め直した手順が入り、`unsolved` は 0 になる）。2500 マスを超える場合は難易度測定を省く。
手順は局所の手筋を入れて求める。長い上限では、局所の手筋を入れて解ききれなければ、局所の手筋なしでもう一度解く（局所の手筋を入れると読みの順番が変わり、入れなければ解ける盤面が上限に届くことがある）。

```ts
type SolveResult = {
  kind: string | null; // キット・ナンバーリンクの名前、または CSPUZ_KINDS の key
  status: "ok" | "unsupported" | "invalid" | "aborted" | "error";
  solutions: "0" | "1" | "2+" | "?" | null;
  rating: number | null;
  stars: 1 | 2 | 3 | 4 | 5 | null;
  ratingPending: boolean; // onPartial に渡る結果だけ true。solve の戻り値では常に false
  stepsPending: boolean; // steps: true のときの onPartial の結果だけ true。難易度は出ていて、手順を求めている
  difficultyVersion: number | null;
  elapsedMs: number;
  engine: "kit" | "numlin" | "cspuz" | "cspuz-fallback";
  answerKind: "full" | "example" | "common" | null;
  displayName: { ja: string; en: string } | null;
  error?: string;
  errorKey?: string;
  raw: object;
};
```

`ok` は解析が正常に終了したことを表し、唯一解や解の存在を保証しない。解数は `solutions` を
見る。`?` は解数探索の上限到達または判定不能、`null` は解析結果がない場合。`rating` は
`(raw.rating_hundredths + 50) / 100`(1.00〜5.99)、`stars` はその整数部分(1〜5)。1.5.0 までは
`rating` が `raw.rating_hundredths / 100`(0.50〜5.49)で、`stars` はその四捨五入だった(★の数は同じ)。
唯一解が確認できない場合（0解・複数解・探索打ち切り）、難易度が得られない唯一解、およびナンバーリンクでは両方 `null`。
`difficultyVersion` はパズルごとの難易度モデル版（ナンバーリンクや結果なしは `null`）。
`elapsedMs` は呼び出しから終了までの経過時間（Worker の初期ロードを含む）。
`raw` はエンジンの詳細結果で、種別ごとに形式が異なる。
種別を検出できなかった入力では `kind` は `null`。

非対応種別は `unsupported`、パース失敗・不正なオプションは `invalid`、signal の中止は
`aborted`、Worker・wasm のロード失敗などは `error` で返し、通常は Promise を reject しない。
同じ SDK モジュールで再び `solve` を呼ぶと前の呼び出しは `aborted` になる。
一般パズルは中止時に Worker を終了し、次の解析で作り直す。ナンバーリンクも全 Worker を解放する。

### SDK 1.2.0 の cspuz 対応

既存7種を維持し、一般パズルを追加した。現在の生成一覧は141種（うち列挙対応4種）、
既存6種との重複を除く追加は135種。ナンバーリンクを含む対応種別は計142種。
日英名の一覧は本体の「対応パズル」と `web/sdk/cspuz-kinds.js` を参照する。

- `engine`: 既存6種は `kit`、ナンバーリンクは `numlin`、一般パズルは `cspuz`。
  既存6種の独自探索が `solutions: "?"` になった場合だけ cspuz で再判定し、
  `solutions` を置き換えて `cspuz-fallback` を返す。この場合も難易度は `null`。
SDK 1.5.0 でへやわけもこの「既存」の側（`kit`）に入り、独自ソルバーを持つのは7種になった。SDK 1.16.0 で橋をかけろが加わり8種になった。SDK 1.18.0 でスターバトルが加わり9種になった。SDK 1.20.0 でぬりみさきが加わり10種になった。SDK 1.26.0 でシャカシャカが加わり11種になった。SDK 1.27.0 で LITS が加わり12種になった。SDK 1.31.0 でダブルチョコが加わり13種になった。SDK 1.34.0 で四角に切れが加わり14種になった。

### SDK 1.3.0 の cspuz 再判定

既存6種で独自ソルバーが解ききれないとき、cspuz で解き直す。判定は `fallbackReason`（`sdk/solver.js`）。

| 独自ソルバーの結果 | 処理 | 返す結果 |
|---|---|---|
| `invalid` / `error`（読めない・動かない） | cspuz で解く | cspuz が `ok` なら `engine: "cspuz-fallback"` の cspuz 結果。失敗なら独自ソルバーの結果のまま |
| `solutions: "?"`（唯一性探索が上限） | cspuz で再判定 | 1.2.0 と同じ（`cspuz-fallback`、難易度 `null`） |
| 唯一解だが手筋で盤面が埋まらない（`unknown` / `unsolved` / `STOPPED`。数独・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ は唯一解の答えが得られていれば対象外） | cspuz で解答盤面を得る | `engine: "kit"` と推定難易度はそのまま。`raw.fallback = { engine: "cspuz", board }`、`answerKind: "full"`、`renderAnswer` は cspuz の盤面を描く |

へやわけ・橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ は、独自ソルバーが `solutions: "2+"` を返したときも cspuz を呼ぶ
（`multipleReason`、`engine: "cspuz-fallback"`）。へやわけは解の一例（`answerKind: "example"`）、
橋をかけろ・スターバトル・ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ はすべての解で共通する部分（`answerKind: "common"`）を表示する。

ぬりみさき・シャカシャカ・LITS・ダブルチョコ・四角に切れ の `solutions: "?"` では、cspuz が唯一解と確認できれば `engine: "kit"` として難易度・手順を保持し、
cspuz の完全解で `black`（シャカシャカは `cells`、ダブルチョコ・四角に切れは `walls`）を確認または補完する。複数解・解なし・失敗の場合は難易度を返さない。

cspuz を呼ぶときは、cspuz が知らない種類名（`pearl` など）を cspuz の key に置き換える。

- `answerKind`: 描画される盤面が完全解なら `full`、複数の解から1つを表示すれば `example`、
  共通確定マス・途中盤面だけなら `common`、解なし・結果なしなら `null`。
- `displayName`: 種別の日英名。名前を持たない結果では `null`。
- cspuz の解数は `isUnique: true` → `"1"`、`false` → `"2+"`、
  `hasAnswer: false` → `"0"`、その他 → `"?"`。`rating` / `stars` / `difficultyVersion` は `null`。
- cspuz の `raw` は `{ engine: "cspuz", board, example? }`。
  `board` は共通確定マスの Board、列挙できれば `example` に解の一例を格納する。
  列挙の `example` は差分だけなので、`renderAnswer` はその上に `board` の共通マス・手掛かりを重ねる。
  `example` がなければ `board` だけを描画する。
  fallback の `raw` には独自エンジンの詳細も保持する。

一覧はリポジトリルートから再生成する。**wasm 更新時は必ず実行すること。**
Rust・wasm のビルドや依存の追加は不要。

```sh
node web/scripts/gen-cspuz-kinds.mjs
# ソースの配置が異なる場合
node web/scripts/gen-cspuz-kinds.mjs /path/to/cspuz_core/cspuz_solver_backend/src/puzzle/mod.rs
```

`puzzle_list!(puzz_link, ...)` から種類・別名・日英名・列挙フラグを読み取り、配信する
`web/numlin/cspuz_solver_backend.wasm` を Node で呼び出して検証する。kudamono・penpa-edit は対象外。
バックエンドは種別の dispatch 後に URL をデコードするため、数値でない盤面寸法を渡し、
既知種の `invalid url` と未知種の `unknown puzzle type` を区別する。
solve/enumerate の両方に既知・未知の対照を置き、曖昧な応答は生成エラーにする。
列挙フラグもソースだけを信用せず実 wasm の dispatch で判定する。
生成物の先頭に生成日時と wasm の SHA-256 を記録する。

### クレジット

一般パズルのソルバーは [cspuz_core](https://github.com/semiexp/cspuz_core)（MIT）。
配信 wasm に含まれる依存ライセンスは `web/numlin/LICENSE-cspuz_core.txt` を参照。
`web/cspuz-board.js` は
[puzzle-webapp の puzzle-board](https://github.com/semiexp/puzzle-webapp/tree/main/packages/puzzle-board)
の `renderBoardItems` / item 描画を DOM API に移植した。
**MIT License, Copyright (c) 2025 semiexp**。
旧移植の [cspuz-solver2 の puzzle-board](https://github.com/semiexp/cspuz-solver2/tree/main/packages/puzzle-board)
由来の部分（MIT, Copyright (c) 2022 semiexp）も含む。両方のクレジットと許諾文の全文は移植ファイル先頭に保持する。
全 item と `grid` / `outer_grid` / `dots` / `empty` を扱い、React・外部 CSS は不要。

CORS は次を完全一致で許可する:

- `https://puzsq.logicpuzzle.app`
- `https://puzsq-v3.logicpuzzle.app`
- `https://puzsq-dev-lhbvc.logicpuzzle.app`
- `https://puzsq-v3-dev-q32zfgk.logicpuzzle.app`
- `http://localhost:任意ポート` / `http://127.0.0.1:任意ポート`

追加する場合は solver サーバーの環境変数に
`SOLVER_CORS_ORIGINS=https://preview.example.com,https://another.example.com` を設定する。
GET / HEAD を許可し、OPTIONS は204を返す。資格情報付きリクエストは不要。
呼び出し側で CSP を設定している場合は `worker-src` に `blob:`、スクリプト・wasm の取得先に
solver オリジンを許可する必要がある（wasm 実行に必要な CSP も含む）。
Blob の module Worker は絶対 URL の `import` で起動する。
Worker のモジュール読み込みは非同期なので、Blob URL は生成直後に破棄せず、最初の応答・
エラー・terminate の時点で revoke する。別オリジン起動とこの解放経路は `sdk-check.mjs` で確認する。

SDK v1 の公開 API と正規化フィールドは後方互換を壊さない方針。破壊的変更は `/sdk/v2/` に追加する。
`raw` はエンジン固有の診断・描画用であり、安定した連携には正規化フィールドを使う。

ライセンス: **solver_wasm は GPL-3.0-or-later**（数独側の依存を含む）。
**numlin・cspuz は MIT**（同梱の各 LICENSE と SAT バックエンドのライセンスも参照）。
SDK 経由の利用でも依存エンジンのライセンス条件を確認すること。

ローカルで別オリジンの手動確認:

```sh
# リポジトリルートから、それぞれ別ターミナルで実行
node web/server.js                # http://localhost:8964/
node web/scripts/sdk-host.mjs     # http://localhost:8965/
```

ホストページで URL を入力して解答盤面・解析結果の JSON・中止を確認できる。
`?sdk=http%3A%2F%2Flocalhost%3A8964%2Fsdk%2Fv1%2Findex.js` で読み込み先を変更できる。
自動検証は `node web/scripts/sdk-check.mjs`（Node 22以降）。両サーバーと専用 headless Chrome を
起動・終了し、独自ソルバー10種とナンバーリンクのサンプル（`scripts/fixtures/samples.json`）の SVG・CSS 非依存の描画・CORS・中止と再解析・本体画面の
SVG 構造（変更前の要素数・viewBox・width）を確認する。
SDK 1.2.0 では別オリジンでの cspuz 11種、複数解（例示/共通マス）、解なし、全 item と
全 defaultStyle、Worker の中止・上書き・読込失敗と復帰、独自探索上限から実 cspuz への
fallback、日英表示と対応一覧も検証する。テスト URL は `scripts/fixtures/cspuz-puzzles.json`
に収録し、出典は cspuz_core のテスト。
ダブルチョコでは `kits/dbchoco-kit/testdata/own.tsv`・`own-extra.tsv` の自前200問、四角に切れでは `kits/shikaku-kit/testdata/own.tsv`・`own-extra.tsv` の自前127問を検証し、cspuz と境界線・線なしの辺を照合する。Wasm の二段階それぞれの時間も表示する。
8964 / 8965 が使用中なら空きポートを使い、既存サーバーには触れない。
`SOLVER_PORT` / `SDK_HOST_PORT` で希望ポート、`CHROME` で Chrome 実行ファイルを指定できる。
成功は exit 0、失敗は exit 1、Chrome がない・起動できない場合は理由を表示して exit 2。

### 今回の実装・検証記録

[solver-kit#17](https://github.com/logicpuzzle-app/solver-kit/issues/17) 対応。
`feat/cspuz-general`（main から作成）、変更は `web/` のみ、コミットなし。
2026-11-07: `node web/scripts/sdk-check.mjs` は PASS（Node v24.22.1、Chrome 157）。
既存 wasm を使用し、Rust・wasm は再ビルドしていない。描画で省略した item はない。

シャカシャカ（`shakashaka`）の `raw` はぬりみさきと同じ二段階の難易度・手順情報を返す。
`clues` は行優先で -2（白）、-1（数字なしの黒）、0〜4（数字つきの黒）。
`cells` は確定解の行優先配列で、0 は三角形なし、1〜4 は左上・右上・右下・左下の直角。
各 `steps` は `white`、`triangles`（マス番号と向き）、`shaded`（向き未定）、
`focus`、`assumed`（cell と state）、`rounds`、`chain` を含む。
`renderAnswer` の `step: 0` は問題盤面、最終手は三角形の位置と向きが解答に一致する。
`blank_fits` は、三角形を 1 つも置かない盤面がほかの規則をすべて満たすとき `true`。pzpr は三角形が 1 つ以上あることを求めるので、キットはこの盤面を答えに数えないが、cspuz は数える（このとき cspuz の解の数はキットより 1 つ多い）。
手筋ソルバーが既定の上限で止まった盤面は、`solve` に `unlimited: true` を付けると上限なし（`Limits::unlimited()`）で解き続ける（Wasm の結果では `more_pending` が `true` になり、続きは `solve_url_more` が返す）。解の数の探索（2,000 ノード）が打ち切られても、手筋ソルバーが盤面を最後まで埋め、その盤面がルールを満たせば `solutions` は `"1"` になる。探索が決まらず、手筋も既定の上限で止まったときは、cspuz に判定を頼む（`unlimited` を付けたときは、上限なしの手筋と並べて走らせる）。20,000 マスを超える場合は難易度測定を省く。

LITS（`lits`）の `raw` は二段階で返る。 `rows`・`cols` は盤面サイズ、`rooms` は行優先の部屋番号、`black` は黒マス番号の配列。
`status`、`solutions`、`unknown`、`rating_hundredths`、`rating_pending`、`top_technique`、`tier`、`step_count`、`unsolved`、`difficulty_version`（1）、`techniques`、`steps` はぬりみさきと同様。
各手は `technique`、`tier`、`rank`、`basic`、`black`・`white`（確定マス）、`focus`（根拠のマス）、`rooms`（対象部屋）、`assumed`（cell と black）、`rounds`（読みの巡数）、`chain`（[マス番号, 色]、1 が黒）を持つ。
手筋ソルバーが既定の上限で止まった盤面は、`solve` に `unlimited: true` を付けると上限なし（`Limits::unlimited()`）で解き続ける（Wasm の結果では `more_pending` が `true` になり、続きは `solve_url_more` が返す）。解の数の探索（150 ノード）が打ち切られても、手筋ソルバーが盤面を最後まで埋め、その盤面がルールを満たせば `solutions` は `"1"` になる。探索が決まらず、手筋も既定の上限で止まったときは、cspuz に判定を頼む（`unlimited` を付けたときは、上限なしの手筋と並べて走らせる）。20,000 マスを超える場合は難易度測定を省く。

ダブルチョコ（`dbchoco`）の `raw` は、LITS と同じ二段階の難易度・手順情報を返す。
`cols`・`rows` は盤面の幅と高さ。`gray` は行優先の色（0 = 白、1 = 灰色）、`clues` は行優先のヒント（-1 = なし、-2 = ?、0 以上 = 数字）。
`walls` は確定した解の境界線の辺番号の配列。辺番号は左右に隣り合うマス間が `行 × (cols − 1) + 列`、次に上下に隣り合うマス間が `(cols − 1) × rows + 行 × cols + 列`。外枠は番号を持たない。
`status`、`solutions`、`unknown`、`rating_hundredths`、`rating_pending`、`top_technique`、`tier`、`step_count`、`unsolved`、`difficulty_version`（1）、`techniques`、`steps` は LITS と同様。`unsolved` は手筋で残った未定辺数。
解の数の探索（6 万ノード）が打ち切られても、手筋ソルバーが盤面を最後まで埋め、その盤面がルールを満たせば `solutions` は `"1"` になる（手筋はどれも、すべての解で成り立つことだけを決めるため）。探索が決まらず、手筋も既定の上限で止まったときは、cspuz に判定を頼む（`unlimited` を付けたときは、上限なしの手筋と並べて走らせる）。
手筋ソルバーが既定の上限で止まった盤面は、`solve` に `unlimited: true` を付けると上限なし（`Limits::unlimited()`）で解き続ける（Wasm の結果では `more_pending` が `true` になり、続きは `solve_url_more` が返す）。900 マスを超える盤面は、作業量の上限をマス数の 2 乗に比例させ（`unlimited` では上限なし）、長い読みを使わずに解く。2,500 マスを超える場合は難易度測定を省く。

各 `steps` は `technique`、`tier`、`rank`、`basic`、`wall`・`open`（確定した線あり・線なしの辺番号）、`focus`（マス番号）、`assumed`（edge と wall）、`rounds`（読みの巡数）、`chain`（[辺番号, 0 または 1]、1 が線あり）、`candidates`（置き方の数）、`shape_count`（形の種類数、該当しない手は null）、`shapes`（4 種類までの形。size、name_ja、name_en、cells は [列, 行] 座標）、`partial`（部分形）、`depth`（部分形の探索深さ）を持つ。長い読み（`long_read`）の手は `search_nodes`（その手で新しく調べた場合の数。調べていなければ null）、`proof_block`（ブロック 1 つの形をまとめて決めた手）、`proof_reused`（前の長い読みの結果を使った手）を持つ。
`renderAnswer` の `step: 0` は問題盤面、最終手は境界線が解答と一致し、線なしの辺には × が残る。今回と直前の基本の手を色分けし、仮定を破線で表示する。

四角に切れ（`shikaku`）の `raw` はダブルチョコと同じ二段階で返る。 `clues` は行順の数字（-1 は空白、-2 は不明の数字）、`numbers` は数字マスの番号を行順に並べた配列。
`walls` は解答の境界辺、`rects` は数字番号順の長方形 `[x, y, w, h]`。唯一解が決まっていない場合は空配列。辺の番号はダブルチョコと同じ。
`status`、`solutions`、`unknown`、`rating_hundredths`、`rating_pending`、`more_pending`、`top_technique`、`tier`、`step_count`、`difficulty_version`（1）、`techniques`、`steps` はダブルチョコと同様。 `unsolved` は未定の所属マス数。探索上限は20万ノード、解数探索・難易度測定は65,536マスまで。探索が打ち切られても、手筋で完解してルール検証を通れば唯一解になる。手筋が既定の上限で止まれば `unlimited: true` で上限なしの手筋を実行できる。
`steps` の各手は `technique`、`tier`、`rank`、`basic`、`cells`（マス番号と数字番号の組）、`rects`（確定した数字番号）、`wall`、`open`（新規確定辺）、`focus`、`assumed`（`{cell, number}`）、`rounds` を持つ。
数字マス自身と初めから確定する境界線・長方形は手に含まれない。手順図は現在までの所属と境界を表示し、未確定長方形の所属マスを淡色でつなぐ。
