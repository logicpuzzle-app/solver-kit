#!/usr/bin/env python3
"""gen_irregular.py <出力> <枚数> [seed] : 不定形へやわけの盤面を乱数で作る。

部屋は長方形に限らない(乱数で育てた形)。さらに太線を足し引きして、部屋を仕切らない
太線(部屋の中で途切れる線)も混ぜる。部屋は太線で仕切られた連結成分、白の並びの規則は
「太線を 2 本またがない」で数える(pzpr の heyawake / heyawacky と同じ)。
正しい解を 1 つ作ってから数字を付けるので、解が必ず 1 つはある。"""
import random, sys
from codec import encode, rooms_of
from gen import neighbours, can_black


def grow(rng, w, h, mean):
    """種から 1 マスずつ育てて、盤面を不定形の部屋に分ける。"""
    n = w * h
    room = [-1] * n
    seeds = rng.sample(range(n), max(1, round(n / mean)))
    front = []
    for i, s in enumerate(seeds):
        room[s] = i
        front.append(s)
    while front:
        c = front.pop(rng.randrange(len(front)))
        free = [m for m in neighbours(w, h, c) if room[m] < 0]
        if not free:
            continue
        m = rng.choice(free)
        room[m] = room[c]
        front += [c, m]
    return room


def windows(w, h, vb, hb):
    """隣り合う太線 2 本にはさまれた最小の区間(黒が 1 つ要る)。"""
    out = []
    for y in range(h):
        marks = [x for x in range(w - 1) if vb[y * (w - 1) + x]]
        out += [[y * w + x for x in range(a, b + 2)] for a, b in zip(marks, marks[1:])]
    for x in range(w):
        marks = [y for y in range(h - 1) if hb[y * w + x]]
        out += [[y * w + x for y in range(a, b + 2)] for a, b in zip(marks, marks[1:])]
    return out


def solution(rng, w, h, wins):
    black = [False] * (w * h)
    cells = list(range(w * h))
    rng.shuffle(cells)
    density = rng.choice([0.5, 0.8, 1.0, 1.0])
    for c in cells:
        if rng.random() < density and can_black(w, h, black, c):
            black[c] = True
    for _ in range(4 * w * h):
        bad = [win for win in wins if not any(black[c] for c in win)]
        if not bad:
            return black
        win = rng.choice(bad)
        opts = [c for c in win if can_black(w, h, black, c)]
        if not opts:
            near = [m for c in win for m in neighbours(w, h, c) if black[m]]
            if not near:
                return None
            black[rng.choice(near)] = False
            continue
        black[rng.choice(opts)] = True
    return None


def main():
    dst, count = sys.argv[1], int(sys.argv[2])
    rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    shapes = [(4, 4), (5, 5), (6, 6), (7, 7), (8, 8), (10, 10), (10, 10), (12, 12), (14, 14), (17, 17), (20, 6), (6, 20), (24, 8), (9, 13)]
    out = []
    tries = stray = bent = 0
    while len(out) < count:
        tries += 1
        w, h = rng.choice(shapes)
        base = grow(rng, w, h, rng.choice([3, 5, 8, 12, 20, 40]))
        vb = [base[y * w + x] != base[y * w + x + 1] for y in range(h) for x in range(w - 1)]
        hb = [base[y * w + x] != base[(y + 1) * w + x] for y in range(h - 1) for x in range(w)]
        # 太線を足す(部屋の中に途切れた線ができる)・消す(部屋がつながり、線の端が残る)
        add, cut = rng.choice([(0, 0), (0.03, 0), (0, 0.08), (0.05, 0.08), (0.12, 0.15)])
        vb = [(b and rng.random() >= cut) or (not b and rng.random() < add) for b in vb]
        hb = [(b and rng.random() >= cut) or (not b and rng.random() < add) for b in hb]
        room, n = rooms_of(w, h, vb, hb)
        black = solution(rng, w, h, windows(w, h, vb, hb))
        if black is None:
            continue
        p = rng.choice([0.5, 0.7, 0.85, 0.95, 1.0])
        clues = [sum(black[c] for c in range(w * h) if room[c] == r) if rng.random() < p else None for r in range(n)]
        if all(c is None for c in clues):
            continue
        loose = sum(b and room[y * w + x] == room[y * w + x + 1] for y in range(h) for x in range(w - 1) for b in [vb[y * (w - 1) + x]])
        loose += sum(b and room[y * w + x] == room[(y + 1) * w + x] for y in range(h - 1) for x in range(w) for b in [hb[y * w + x]])
        stray += loose > 0
        cells = [[c for c in range(w * h) if room[c] == r] for r in range(n)]
        bent += any((max(c % w for c in cs) - min(c % w for c in cs) + 1) * (max(c // w for c in cs) - min(c // w for c in cs) + 1) != len(cs) for cs in cells)
        out.append("i%d-%dx%d-r%d-s%d-p%d\t%s\n" % (len(out), w, h, n, loose, int(p * 100), encode(w, h, vb, hb, clues)))
    open(dst, "w").writelines(out)
    print(len(out), "boards,", tries, "tries,", bent, "with a non-rectangular room,", stray, "with a border inside a room")


if __name__ == "__main__":
    main()
