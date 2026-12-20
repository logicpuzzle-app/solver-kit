#!/usr/bin/env python3
"""oracle.py <盤面.tsv> <出力.tsv> [--jobs n] [--old <旧キットの場所>] [--mode notrial|full] [--cspuz-timeout s]
新しいキット(と旧キット)で解き、cspuz の「全解で共通のマス」と突き合わせる。
  SOUND 違反: 解があるのに BROKEN / cspuz が決めていないマスを確定 / cspuz と逆の色 / 解なしを COMPLETED
  DIFF: 旧キットと status・level・stall・盤面のどれかが違う(健全でも出る。難易度に効く)"""
import os, subprocess, sys, time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

A = sys.argv[1:]
def opt(name, default):
    return A[A.index(name) + 1] if name in A else default
SRC, DST = A[0], A[1]
JOBS = int(opt("--jobs", 12))
OLD = opt("--old", "")
MODE = opt("--mode", "notrial")
CT = int(opt("--cspuz-timeout", 60))
KT = int(opt("--kit-timeout", 120))
# キット(新・旧)と cspuz-facts を置いた場所。既定は、このスクリプトを実行した場所の 1 つ上。
ROOT = Path(os.environ.get("HW_VERIFY_ROOT", Path.cwd().parent))
NEW_BIN = str(ROOT / opt("--new", "heyawake-kit") / "rust/target/release/heyawake")
OLD_BIN = str(ROOT / OLD / "rust/target/release/heyawake") if OLD else ""
FACTS = os.environ.get("HW_VERIFY_FACTS", str(ROOT / "cspuz-uniq/target/release/facts"))
ARGS = ["--no-trial", "--no-count"] if MODE == "notrial" else []

def kit(binary, code):
    t = time.time()
    try:
        p = subprocess.run([binary, "solve", code] + ARGS, capture_output=True, text=True, timeout=KT)
    except subprocess.TimeoutExpired:
        return dict(status="TIMEOUT", sec=KT)
    r = dict(status="ERROR", level="-", stall="", solutions="-", grid=[], sec=time.time() - t)
    for line in p.stdout.split("\n"):
        f = line.split()
        if not f: continue
        if f[0] == "STATUS": r["status"] = f[1]
        elif f[0] == "LEVEL": r["level"] = f[1]
        elif f[0] == "SOLUTIONS": r["solutions"] = f[1]
        elif f[0] == "STALL": r["stall"] = " ".join(f[1:])
    rows = [l for l in p.stdout.split("\n") if l[:1] in "| " and l.rstrip().endswith("|") and len(l) > 2 and not l.startswith("  ")]
    grid = []
    for l in rows:
        body = l[:-1] if l.endswith("|") else l
        cells = []
        for i in range(0, len(body), 5):
            tok = body[i + 1:i + 5].strip()
            cells.append(tok[:1])
        grid.append("".join(cells))
    r["grid"] = grid
    if p.returncode not in (0, 1, 2): r["status"] = "ERROR"
    return r

def facts(code):
    try:
        p = subprocess.run([FACTS, code], capture_output=True, text=True, timeout=CT)
    except subprocess.TimeoutExpired:
        return "TIMEOUT", []
    lines = p.stdout.strip().split("\n")
    return (lines[0] if lines and lines[0] else "ERROR"), lines[1:]

def one(row):
    name, code = row
    new = kit(NEW_BIN, code)
    old = kit(OLD_BIN, code) if OLD_BIN else None
    verdict, fact = facts(code)
    sound = []
    extra = missed = 0
    slow = new["status"] in ("TIMEOUT", "ERROR")
    if slow:
        pass
    elif verdict == "NOSOL":
        if new["status"] == "COMPLETED": sound.append("completed-nosol")
        if MODE == "full" and new["solutions"] not in ("0", "?"): sound.append("count-%s-nosol" % new["solutions"])
    elif verdict.startswith(("UNIQUE", "MULTI")):
        if new["status"] == "BROKEN": sound.append("broken-solvable")
        else:
            g = new["grid"]
            if len(g) != len(fact) or any(len(a) != len(b) for a, b in zip(g, fact)):
                sound.append("shape")
            else:
                for a, b in zip(g, fact):
                    for x, y in zip(a, b):
                        if x != "." and y == ".": extra += 1
                        elif x != "." and x != y: extra += 1
                        elif x == "." and y != ".": missed += 1
                if extra: sound.append("unsound-cells-%d" % extra)
            if new["status"] == "COMPLETED" and not verdict.startswith("UNIQUE"): sound.append("completed-multi")
            if MODE == "full":
                want = "1" if verdict.startswith("UNIQUE") else "2+"
                if new["solutions"] not in (want, "?"): sound.append("count-%s-want-%s" % (new["solutions"], want))
    diff = []
    if old is not None:
        if old["status"] in ("TIMEOUT", "ERROR") or new["status"] in ("TIMEOUT", "ERROR"):
            if old["status"] != new["status"]: diff.append("status")
        else:
            for k in ("status", "level", "stall", "grid") + (("solutions",) if MODE == "full" else ()):
                if old[k] != new[k]: diff.append(k)
    unknown = sum(r.count(".") for r in new.get("grid", []))
    return [name, new["status"], new.get("level", "-"), str(unknown), verdict.replace(" ", ":"),
            new.get("solutions", "-"), ",".join(sound) or ("slow" if slow else "ok"), ",".join(diff) or ("same" if old is not None else "-"),
            str(missed), "%.2f" % new["sec"], ("%.2f" % old["sec"]) if old else "-", code]

rows = [l.rstrip("\n").split("\t") for l in open(SRC, encoding="utf-8") if l.strip()]
rows = [(r[0], r[-1]) for r in rows]
t0 = time.time()
with ThreadPoolExecutor(JOBS) as pool:
    res = list(pool.map(one, rows))
with open(DST, "w", encoding="utf-8") as f:
    f.write("\t".join(["name", "status", "level", "unknown", "cspuz", "solutions", "sound", "diff", "missed", "new_sec", "old_sec", "code"]) + "\n")
    for r in res: f.write("\t".join(r) + "\n")
print("%d 盤面  %.0f 秒" % (len(res), time.time() - t0))
print("キット:", dict(Counter(r[1] for r in res)))
print("cspuz:", dict(Counter(r[4].split(":")[0] for r in res)))
print("段階:", dict(sorted(Counter(r[2] for r in res).items(), key=lambda kv: (len(kv[0]), kv[0]))))
print("キットの時間切れ・エラー:", sum(r[6] == "slow" for r in res))
checked = [r for r in res if r[4].split(":")[0] in ("UNIQUE", "MULTI", "NOSOL") and r[6] != "slow"]
print("cspuz と突き合わせた盤面:", len(checked), " 健全性の違反:", sum(r[6] != "ok" for r in checked))
for r in res:
    if r[6] not in ("ok", "slow"): print("  SOUND", r[0], r[1], r[4], r[6], r[-1])
if OLD_BIN:
    d = [r for r in res if r[7] != "same"]
    print("旧キットとの違い:", len(d), dict(Counter(r[7] for r in d)))
    for r in d[:30]: print("  DIFF", r[0], r[1], r[4], r[7], r[-1])
    print("時間 新 %.0f 秒 / 旧 %.0f 秒" % (sum(float(r[9]) for r in res), sum(float(r[10]) for r in res)))
solvable = [r for r in checked if r[4].split(":")[0] != "NOSOL" and r[1] != "BROKEN"]
print("cspuz が決めてキットが決めなかったマス: %d (盤面 %d 枚)" % (sum(int(r[8]) for r in solvable), sum(int(r[8]) > 0 for r in solvable)))
nos = [r for r in checked if r[4] == "NOSOL"]
print("解なしの盤面 %d 枚のうち BROKEN と見抜いたもの %d" % (len(nos), sum(r[1] == "BROKEN" for r in nos)))
