#!/usr/bin/env python3
"""難易度の推定を、puzsq のコメントに書かれた解答時間と見比べる(へやわけ)。

usage: python3 time_check.py [--jobs N]

`testdata/times.tsv` は問題ごとの「標準的な解き手の時間」(秒)。puzsq のコメントのうち
「0:56」のように時間で始まるものを集め、`time_model.py` で解き手の速さをならしたもの
(2026-12-20 時点で 18,441 件・138 人、コーパスの 6,373 問)。コメントそのものは置かない。

時間はあくまで目安。書くのは解く人の一部(上位 3 人で観測の 6 割)で、速く解ける人に
偏っている。式の当てはめ先にはしない。

分かったこと(2026-12-20):

- 解答時間は申告の ★ と別のものを測っている。順位相関は 申告と時間 0.46、マス数と時間 0.62。
  式の重みを時間に当てはめ直すと、時間との相関は 0.47 → 0.76 に上がるが、申告との ★ の
  一致は 65.9% → 56.1% に落ちる(広い盤面ほど ★ が上がる式になる)。当てはめ先は申告のままにした
- 時間に当てはめた式の残差を段階ごとに見ると、どの段階も ±0.03(log)に収まるのに、段階 8
  (格子点の勘定で解ける問題)だけ −0.97 で、実測は予測の 0.38 倍。申告に当てはめたいまの式でも
  同じ問題が上位に並ぶ。ここだけを `difficulty.rs` の「最大充填の型」で割り引いた
- 全盤の列挙の状態数(`HW_BAND_TRACE=1` の peak)と詰め込みの余裕(slack)では、速く解かれる
  問題を分けられなかった(REJECTED_JA.md)
"""

import math
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate import spearman

HERE = Path(__file__).parent
BIN = HERE / "rust/target/release/heyawake"
CORPUS = HERE / "testdata/corpus.tsv"
TIMES = HERE / "testdata/times.tsv"


def solve(row):
    pid, declared, code = row
    out = subprocess.run(
        [str(BIN), "solve", code, "--no-count", "--breakdown"],
        capture_output=True,
        text=True,
        timeout=300,
    ).stdout
    found = {"PATTERN": "最大充填の型" in out}
    for line in out.splitlines():
        parts = line.split()
        if parts and parts[0] in ("LEVEL", "BOARD", "DP", "RATING"):
            found[parts[0]] = parts[1:]
    cols, rows = int(found["BOARD"][0]), int(found["BOARD"][1])
    return {
        "id": pid,
        "declared": int(declared),
        "level": int(found["LEVEL"][0]),
        "cells": cols * rows,
        "clued": int(found["BOARD"][3]),
        "dp": int(found["DP"][0]),
        "rating": float(found["RATING"][0]),
        "pattern": found["PATTERN"],
    }


def line(label, rows):
    if not rows:
        return
    per_cell = statistics.median(r["seconds"] / r["cells"] for r in rows)
    print(
        f"  {label:<14} {len(rows):5d} 問  時間の中央 {statistics.median(r['seconds'] for r in rows):6.0f} 秒"
        f"  {per_cell:.2f} 秒/マス  申告の平均 {statistics.mean(r['declared'] for r in rows):.2f}"
        f"  推定の平均 {statistics.mean(r['rating'] for r in rows):.2f}"
    )


def main():
    jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 8
    times = {}
    for text in TIMES.read_text().strip().split("\n")[1:]:
        pid, count, seconds = text.split("\t")
        times[pid] = (int(count), float(seconds))
    corpus = [text.split("\t") for text in CORPUS.read_text().strip().split("\n")]
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        solved = list(pool.map(solve, corpus))
    rows = [dict(r, seconds=times[r["id"]][1]) for r in solved if r["id"] in times]
    print(f"{len(solved)} 問のうち時間があるのは {len(rows)} 問")

    logs = [math.log(r["seconds"]) for r in rows]
    print(f"順位相関  申告と時間 {spearman([r['declared'] for r in rows], logs):.3f}")
    print(f"          推定(DP)と時間 {spearman([r['dp'] for r in rows], logs):.3f}")
    print(f"          マス数と時間 {spearman([r['cells'] for r in rows], logs):.3f}")
    print(f"          推定(DP)と申告 {spearman([r['dp'] for r in rows], [r['declared'] for r in rows]):.3f}")

    print("申告ごと")
    for star in range(1, 6):
        line(f"★{star}", [r for r in rows if r["declared"] == star])
    print("最後に使った段階ごと")
    for level in range(1, 13):
        line(f"段階 {level}", [r for r in rows if r["level"] == level])
    print("最大充填の型")
    line("型", [r for r in rows if r["pattern"]])
    line(
        "数字 1 つ・型でない",
        [r for r in rows if not r["pattern"] and r["clued"] == 1 and r["level"] >= 8],
    )
    for r in sorted((r for r in solved if r["pattern"]), key=lambda r: -r["dp"]):
        seen = f"{times[r['id']][1]:5.0f} 秒({times[r['id']][0]} 件)" if r["id"] in times else "時間なし"
        print(
            f"    {r['id']:>7}  {r['cells']:4d} マス  段階 {r['level']:2d}  申告 ★{r['declared']}"
            f"  推定 {r['rating']:.2f}  {seen}"
        )


if __name__ == "__main__":
    main()
