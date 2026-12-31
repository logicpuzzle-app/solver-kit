#!/usr/bin/env python3
"""DP → 推定レーティングの補間アンカーを、0.1 刻みで隙間なく作る。

usage: python3 rating_anchors.py [--jobs N]

## なぜ必要か

難易度の主軸を「要った読みの段階」にしたので、DP は段階ごとに 100 万ずつ飛ぶ。
アンカーを ★の分類境界(x.5)だけに置くと、段階の中では推定がほとんど動かない
(段階 2 の問題がどれも ★1.75 になる、など)。同じ段階の中の細かい差が見えず、
0.1 刻みで見ると値の入らない範囲ができてしまう。

## どう作るか

1. 区間 DP で ★の分類境界(1.5 / 2.5 / 3.5)を当てはめる。4.5 は「手筋も仮置きも尽きた段階」の
   開始点に固定する(自由に当てはめると★5 がほとんど拾えなくなる。difficulty.rs の説明を参照)。
   **境界は動かさない**ので、四捨五入すれば分類が再現される性質は保たれる
2. 各バンドの中を、そのバンドに入るコーパスの DP の分位点で 10 等分し、
   0.1 刻みのアンカーを置く

これで各 0.1 の刻みにコーパスのおよそ 1/10 が入り、隙間ができない。
"""

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate import band, fit_cuts

BIN = Path(__file__).parent / "rust/target/release/nurikabe"
CORPUS = Path(__file__).parent / "testdata/corpus.tsv"
TOP_RATING = 549  # 5.49。四捨五入して 5 になる上限
# 4.5 の境界。手筋も仮置きも尽きた段階(既定の深さ 2 なら段階 8)の開始点。
FIXED_TOP = 7_000_000
JOBS = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 8


def collect():
    rows = [l.split("\t") for l in CORPUS.read_text().strip().split("\n")]

    def one(r):
        try:
            out = subprocess.run(
                [str(BIN), "solve", r[2]], capture_output=True, text=True, timeout=120
            ).stdout
        except subprocess.TimeoutExpired:
            return None
        # 一意解でないと分かった問題は DP が "-" になる。当てはめから外す
        dp = next((l.split()[1] for l in out.splitlines() if l.startswith("DP ")), None)
        return None if dp in (None, "-") else (int(r[1]), int(dp))

    with ThreadPoolExecutor(max_workers=JOBS) as pool:
        return [x for x in pool.map(one, rows) if x]


def fit(pairs):
    """★の境界 4 つと、四捨五入で申告と一致する数。pairs は (申告, DP)。"""
    low = [(p, d) for d, p in pairs if p < FIXED_TOP]
    cuts, agree = fit_cuts(low, classes=4)
    agree += sum(1 for d, p in pairs if p >= FIXED_TOP and d == 5)
    return cuts + [FIXED_TOP], agree


def anchors(pairs, cuts):
    """(DP, レーティング×100) のアンカー列。単調増加になるよう間引く。"""
    dps = sorted(p for _, p in pairs)
    bounds = [dps[0]] + list(cuts) + [dps[-1] + 1]
    out = [(0, 50)]
    for k in range(5):  # ★1〜★5 のバンド
        lo_rating = 50 if k == 0 else k * 100 + 50
        hi_rating = TOP_RATING if k == 4 else (k + 1) * 100 + 50
        inside = sorted(p for p in dps if bounds[k] <= p < bounds[k + 1])
        if not inside:
            continue
        # バンドの下端は境界そのもの(そこで四捨五入が切り替わる)
        out.append((bounds[k] if k else inside[0], lo_rating))
        for j in range(1, 10):
            q = inside[min(len(inside) - 1, (len(inside) * j) // 10)]
            out.append((q, lo_rating + (hi_rating - lo_rating) * j // 10))
    out.append((dps[-1], TOP_RATING))
    # DP が同じアンカーは後勝ちで潰し、単調増加にする
    merged = {}
    for dp, r in out:
        merged[dp] = r
    seq = []
    last = -1
    for dp in sorted(merged):
        r = max(merged[dp], last)
        if seq and seq[-1][1] == r:
            continue
        seq.append((dp, r))
        last = r
    return seq


def main():
    pairs = collect()
    cuts, agree = fit(pairs)
    print(f"n={len(pairs)}  境界 {cuts}  完全一致 {agree / len(pairs):.1%}", file=sys.stderr)
    table = anchors(pairs, cuts)
    print(f"アンカー {len(table)} 点", file=sys.stderr)
    for dp, r in table:
        print(f"    ({dp:_}, {r}),")


if __name__ == "__main__":
    main()
