#!/usr/bin/env python3
"""難易度スコアの重みを puzsq の人手評価に当てはめる(へやわけ)。

usage: python3 fit_weights.py [--jobs N] [--refresh]

difficulty.rs のスコアは

    DP = BASE + Σ STALL_WEIGHTS[n-1] × L(段階 n が止まった時点の未確定マス数)
              + CELLS_WEIGHT × L(マス数) + CLUE_SUM_WEIGHT × L(数字の合計)
              − ROOMS_WEIGHT × L(部屋の数) − CLUED_WEIGHT × L(数字のある部屋の数)
    L(n) = log2(1 + n) × 256 (2 のべきの間は直線。整数)

ここでは申告の ★(1〜5)を目的変数にして、重みを**非負の最小二乗**で求める。
非負にするのは、「残りマスが多いほど難しい」「盤面が広いほど難しい」「手がかりが
多いほどやさしい」という向きを式の形で固定するため。符号を自由にすると、隣り合う段階の
残りマス数がよく似ているせいで、片方が負になって打ち消し合う(説明がつかなくなる)。
固定しても当てはまりは落ちなかった。

評価は 5-fold 交差検証で、**重みも ★ の境界も fold ごとに当てはめ直す**。

difficulty.rs はこのあとに「最大充填の型」の割り引きをかける(数字のある部屋が 1 つで
格子点の勘定が出る 15 問)。当てはめには入れていない。根拠は `time_check.py`。

やってみて分かったこと(2026-12-20、6,931 問):

- 到達した段階を主軸にする式(以前の `段階 × 1,000,000 + 手間`)は順位相関 0.572・
  一致 59.8%。段階の中の順序をこの式の値に替えても 0.615・62.4% で、段階を主軸に
  するかぎり届かない
- 残りマス数は対数で入れる。そのままだと 0.706・62.7%、平方根で 0.734・64.4%、
  対数で 0.735・65.0%
- 盤面の 4 つの数を外すと 0.699・62.6%。マス数だけ入れると 0.696・62.7%
- 手筋ごとの確定マス数・呼び出し回数を全部足すと 0.766・66.0%(CV 65.5%)まで上がるが、
  項が 37 増える。1 つずつ足しても CV は 0.4 ポイントずつしか動かないので入れていない
- 手筋ごとの所要時間まで入れた勾配ブースティングで 0.780・67.4%。この特徴で出せる
  上限はこのあたり
"""

import random
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate import (
    band,
    check_binary_did_not_change,
    check_binary_is_fresh,
    fit_cuts,
    spearman,
)

HERE = Path(__file__).parent
BIN = HERE / "rust/target/release/heyawake"
CORPUS = HERE / "testdata/corpus.tsv"
CACHE = HERE / "testdata/features.tsv"

TIERS = 12
# 当てはめに使う段階。段階 12 で止まる問題はコーパスにないので外す。
FITTED_TIERS = 11
STAR = 1_000_000


def log_units(n):
    """difficulty.rs の `log_units` と同じ値。"""
    value = max(0, n) + 1
    power = value.bit_length() - 1
    return power * 256 + (((value - (1 << power)) << 8) >> power)


def collect(jobs, timeout=120):
    rows = [line.split("\t") for line in CORPUS.read_text().strip().split("\n")]

    def one(row):
        pid, declared, code = row
        try:
            out = subprocess.run(
                [str(BIN), "solve", code, "--no-count"],
                capture_output=True,
                text=True,
                timeout=timeout,
            ).stdout
        except subprocess.TimeoutExpired:
            return None
        found = {}
        for line in out.splitlines():
            parts = line.split()
            if parts and parts[0] in ("STATUS", "LEVEL", "BOARD", "STALL"):
                found[parts[0]] = parts[1:]
        if len(found) < 4:
            return None
        cols, rows_, rooms, clued, clue_sum = (int(x) for x in found["BOARD"])
        return (
            [pid, int(declared), found["STATUS"][0], int(found["LEVEL"][0])]
            + [cols * rows_, clue_sum, rooms, clued]
            + [int(x) for x in found["STALL"]]
        )

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        return [r for r in pool.map(one, rows) if r is not None]


HEAD = ["id", "declared", "status", "level", "cells", "clue_sum", "rooms", "clued"] + [
    f"stall{n}" for n in range(1, TIERS + 1)
]


def save(features):
    CACHE.write_text(
        "\t".join(HEAD) + "\n" + "".join("\t".join(map(str, r)) + "\n" for r in features)
    )


def load():
    features = []
    for line in CACHE.read_text().strip().split("\n")[1:]:
        c = line.split("\t")
        features.append([c[0], int(c[1]), c[2], int(c[3])] + [int(x) for x in c[4:]])
    return features


def design(row):
    """1 問の説明変数。引く項(部屋の数・数字のある部屋の数)は符号を反転しておく。"""
    cells, clue_sum, rooms, clued = row[4:8]
    stall = row[8 : 8 + FITTED_TIERS]
    return [log_units(n) for n in stall] + [
        log_units(cells),
        log_units(clue_sum),
        -log_units(rooms),
        -log_units(clued),
    ]


NAMES = [f"stall{n}" for n in range(1, FITTED_TIERS + 1)] + [
    "cells",
    "clue_sum",
    "-rooms",
    "-clued",
]


def fit(rows):
    """非負の最小二乗。切片は自由。座標降下で解く(変数は 15 個)。"""
    xs = [design(r) for r in rows]
    ys = [float(r[1]) for r in rows]
    n, k = len(xs), len(xs[0])
    mean_x = [sum(x[j] for x in xs) / n for j in range(k)]
    mean_y = sum(ys) / n
    gram = [[0.0] * k for _ in range(k)]
    moment = [0.0] * k
    for x, y in zip(xs, ys):
        centred = [x[j] - mean_x[j] for j in range(k)]
        dy = y - mean_y
        for a in range(k):
            ca = centred[a]
            if ca == 0.0:
                continue
            moment[a] += ca * dy
            row = gram[a]
            for b in range(a, k):
                row[b] += ca * centred[b]
    for a in range(k):
        for b in range(a):
            gram[a][b] = gram[b][a]
    w = [0.0] * k
    for _ in range(20_000):
        moved = 0.0
        for j in range(k):
            if gram[j][j] <= 0.0:
                continue
            rest = moment[j] - sum(gram[j][i] * w[i] for i in range(k) if i != j)
            new = max(0.0, rest / gram[j][j])
            moved = max(moved, abs(new - w[j]))
            w[j] = new
        if moved < 1e-13:
            break
    base = mean_y - sum(w[j] * mean_x[j] for j in range(k))
    weights = [round(v * STAR) for v in w]
    return weights, round(base * STAR)


def score(row, weights, base):
    return max(0, base + sum(wj * xj for wj, xj in zip(weights, design(row))))


def report(rows, weights, base, label):
    pairs = [(score(r, weights, base), r[1]) for r in rows]
    cuts, agree = fit_cuts(pairs)
    near = sum(1 for p, d in pairs if abs(band(p, cuts) - d) <= 1)
    rho = spearman([p for p, _ in pairs], [d for _, d in pairs])
    print(
        f"{label}: Spearman {rho:.4f}  完全一致 {agree / len(rows):.1%}"
        f"  ±1 以内 {near / len(rows):.1%}"
    )
    return cuts, pairs


def cross_validate(rows):
    shuffled = rows[:]
    random.Random(1).shuffle(shuffled)
    hits, rhos = [], []
    for fold in range(5):
        test = shuffled[fold::5]
        train = [r for i, r in enumerate(shuffled) if i % 5 != fold]
        weights, base = fit(train)
        cuts, _ = fit_cuts([(score(r, weights, base), r[1]) for r in train])
        scores = [score(r, weights, base) for r in test]
        hits.append(sum(1 for s, r in zip(scores, test) if band(s, cuts) == r[1]) / len(test))
        rhos.append(spearman(scores, [r[1] for r in test]))
    print(
        f"5-fold CV(重みも境界も当てはめ直す): 一致 {sum(hits) / 5:.1%}"
        f"  Spearman {sum(rhos) / 5:.4f}"
    )


def main():
    jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 8
    if "--refresh" in sys.argv or not CACHE.exists():
        built = check_binary_is_fresh()
        features = collect(jobs)
        check_binary_did_not_change(built)
        save(features)
        print(f"{len(features)} 問を集めて {CACHE.name} に保存")
    rows = load()
    print(f"{len(rows)} 問")

    weights, base = fit(rows)
    cuts, pairs = report(rows, weights, base, "全問で当てはめ")
    cross_validate(rows)

    stall = weights[:FITTED_TIERS] + [weights[FITTED_TIERS - 1]] * (TIERS - FITTED_TIERS)
    cells, clue_sum, rooms, clued = weights[FITTED_TIERS:]
    print("\ndifficulty.rs に写す値")
    print(f"  STALL_WEIGHTS = {stall}")
    print(f"  CELLS_WEIGHT = {cells}  CLUE_SUM_WEIGHT = {clue_sum}")
    print(f"  ROOMS_WEIGHT = {rooms}  CLUED_WEIGHT = {clued}")
    print(f"  BASE = {base}")
    print(f"  境界(1.5 / 2.5 / 3.5 / 4.5) = {cuts}")
    print(f"  スコアの最大 = {max(p for p, _ in pairs)}")

    print("\n申告(行)と推定(列)")
    table = [[0] * 5 for _ in range(5)]
    for p, d in pairs:
        table[d - 1][band(p, cuts) - 1] += 1
    for d, line in enumerate(table, 1):
        print(f"  ★{d}: " + "".join(f"{v:6d}" for v in line))


if __name__ == "__main__":
    main()
