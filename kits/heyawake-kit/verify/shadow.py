#!/usr/bin/env python3
"""shadow.py <盤面.tsv> <出力.tsv> [--jobs n] [--full] [--kit <場所>] : --features shadow でビルドしたキットで解き、
部屋の探索結果を使い回した回数と、探索し直した結果と食い違った回数を数える。"""
import os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
A = sys.argv[1:]
JOBS = int(A[A.index("--jobs") + 1]) if "--jobs" in A else 12
ARGS = [] if "--full" in A else ["--no-trial", "--no-count"]
KIT = A[A.index("--kit") + 1] if "--kit" in A else "heyawake-kit-shadow"
BIN = str(Path(os.environ.get("HW_VERIFY_ROOT", Path.cwd().parent)) / KIT / "rust/target/release/heyawake")
def one(row):
    name, code = row
    try:
        p = subprocess.run([BIN, "solve", code] + ARGS, capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return name, "TIMEOUT", 0, 0, code
    st, hits, mis = "ERROR", 0, 0
    for l in p.stdout.split("\n"):
        f = l.split()
        if f[:1] == ["STATUS"]: st = f[1]
        if f[:1] == ["SHADOW"]: hits, mis = int(f[1]), int(f[2])
    return name, st, hits, mis, code
rows = [l.rstrip("\n").split("\t") for l in open(A[0], encoding="utf-8") if l.strip()]
rows = [(r[0], r[-1]) for r in rows]
t = time.time()
with ThreadPoolExecutor(JOBS) as pool:
    res = list(pool.map(one, rows))
with open(A[1], "w") as f:
    for r in res: f.write("\t".join(map(str, r)) + "\n")
print("%d 盤面 %.0f 秒  使い回し %d 回(当たった盤面 %d 枚)  食い違い %d 回(盤面 %d 枚)  時間切れ・エラー %d" % (
    len(res), time.time() - t, sum(r[2] for r in res), sum(r[2] > 0 for r in res),
    sum(r[3] for r in res), sum(r[3] > 0 for r in res), sum(r[1] in ("TIMEOUT", "ERROR") for r in res)))
for r in res:
    if r[3]: print("  MISMATCH", r[0], r[1], r[2], r[3], r[4])
