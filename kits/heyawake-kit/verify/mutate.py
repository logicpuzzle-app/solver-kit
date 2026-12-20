#!/usr/bin/env python3
"""mutate.py <corpus.tsv> <出力> <1 問あたりの数> [seed] : コーパスの問題を崩して、コーパスにない盤面を作る。
d1 数字を少し消す / d2 数字を半分近く消す / b 数字を 1 つ ±1 / db 消して ±1 /
m 隣り合う 2 部屋をつなぐ / s 部屋を 1 本の線で割る / ms つないでから割る"""
import random, sys
from codec import decode, encode, rooms_of

def drop(rng, clues, p):
    idx = [i for i, c in enumerate(clues) if c is not None]
    if not idx: return clues
    gone = [i for i in idx if rng.random() < p] or [rng.choice(idx)]
    return [None if i in gone else c for i, c in enumerate(clues)]

def bump(rng, clues):
    idx = [i for i, c in enumerate(clues) if c is not None and c >= 0]
    if not idx: return clues
    i = rng.choice(idx)
    out = list(clues)
    out[i] = max(0, out[i] + rng.choice([-1, 1, 1]))
    return out

def remap(w, h, vb, hb, old_room, old_clues, how):
    """境界を変えたあとの部屋に数字を付け直す。how: 'sum' はつないだ部屋の合計(片方でも無ければ無し)、'none' は割った部屋を数字なしに。"""
    room, n = rooms_of(w, h, vb, hb)
    parts = [set() for _ in range(n)]
    for c in range(w * h):
        parts[room[c]].add(old_room[c])
    sizes_old = {}
    for c in range(w * h):
        sizes_old[old_room[c]] = sizes_old.get(old_room[c], 0) + 1
    sizes = [0] * n
    for c in range(w * h): sizes[room[c]] += 1
    clues = []
    for r in range(n):
        olds = parts[r]
        whole = sum(sizes_old[o] for o in olds) == sizes[r]
        if not whole or any(old_clues[o] is None or old_clues[o] < 0 for o in olds):
            clues.append(None)
        else:
            clues.append(sum(old_clues[o] for o in olds))
    return clues

def merge(rng, w, h, vb, hb, clues):
    room, n = rooms_of(w, h, vb, hb)
    pairs = set()
    for y in range(h):
        for x in range(w):
            c = y * w + x
            if x + 1 < w and room[c] != room[c + 1]: pairs.add((room[c], room[c + 1]))
            if y + 1 < h and room[c] != room[c + w]: pairs.add((room[c], room[c + w]))
    if not pairs: return vb, hb, clues
    a, b = rng.choice(sorted(pairs))
    vb, hb = list(vb), list(hb)
    for y in range(h):
        for x in range(w):
            c = y * w + x
            if x + 1 < w and {room[c], room[c + 1]} == {a, b}: vb[y * (w - 1) + x] = False
            if y + 1 < h and {room[c], room[c + w]} == {a, b}: hb[y * w + x] = False
    return vb, hb, remap(w, h, vb, hb, room, clues, "sum")

def split(rng, w, h, vb, hb, clues):
    room, n = rooms_of(w, h, vb, hb)
    box = {}
    for c in range(w * h):
        x, y = c % w, c // w
        b = box.setdefault(room[c], [x, y, x, y])
        b[0] = min(b[0], x); b[1] = min(b[1], y); b[2] = max(b[2], x); b[3] = max(b[3], y)
    cands = [r for r, b in box.items() if b[2] > b[0] or b[3] > b[1]]
    if not cands: return vb, hb, clues
    r = rng.choice(cands)
    x0, y0, x1, y1 = box[r]
    vb, hb = list(vb), list(hb)
    vertical = (x1 > x0) and (y1 == y0 or rng.random() < 0.5)
    if vertical:
        cut = rng.randrange(x0, x1)
        for y in range(y0, y1 + 1):
            if room[y * w + cut] == r and room[y * w + cut + 1] == r: vb[y * (w - 1) + cut] = True
    else:
        cut = rng.randrange(y0, y1)
        for x in range(x0, x1 + 1):
            if room[cut * w + x] == r and room[(cut + 1) * w + x] == r: hb[cut * w + x] = True
    return vb, hb, remap(w, h, vb, hb, room, clues, "none")

KINDS = ["d1", "d2", "b", "db", "m", "s", "ms", "d1", "d2", "m"]

def main():
    src, dst, per = sys.argv[1], sys.argv[2], int(sys.argv[3])
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 1
    out = []
    for line in open(src, encoding="utf-8"):
        pid, _, code = line.rstrip("\n").split("\t")
        w, h, vb, hb, clues = decode(code)
        rng = random.Random("%s-%s" % (seed, pid))
        for k in range(per):
            kind = rng.choice(KINDS)
            v, hh, c = vb, hb, clues
            if kind == "d1": c = drop(rng, c, 0.15)
            elif kind == "d2": c = drop(rng, c, 0.45)
            elif kind == "b": c = bump(rng, c)
            elif kind == "db": c = bump(rng, drop(rng, c, 0.2))
            elif kind == "m": v, hh, c = merge(rng, w, h, v, hh, c)
            elif kind == "s": v, hh, c = split(rng, w, h, v, hh, c)
            elif kind == "ms":
                v, hh, c = merge(rng, w, h, v, hh, c)
                v, hh, c = split(rng, w, h, v, hh, c)
            new = encode(w, h, v, hh, c)
            if new != code:
                out.append("%s-%d%s\t%s\n" % (pid, k, kind, new))
    open(dst, "w", encoding="utf-8").writelines(out)
    print(len(out), "boards")

main()
