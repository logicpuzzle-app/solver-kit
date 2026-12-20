#!/usr/bin/env python3
"""gen.py <出力> <枚数> [seed] : 乱数で長方形の部屋割りと正しい解を作り、その解の黒の数を数字にした問題を出す。
数字を付ける割合を振るので、一意のもの・複数解のものが混ざる。解が必ず 1 つはある。"""
import random, sys
from codec import encode

def partition(rng, w, h, big):
    rooms = []
    def cut(x0, y0, x1, y1):
        cw, ch = x1 - x0, y1 - y0
        area = cw * ch
        stop = area == 1 or (area <= big and rng.random() < 0.55) or (area <= 6 and rng.random() < 0.5)
        if stop:
            rooms.append((x0, y0, x1, y1)); return
        if cw > 1 and (ch == 1 or rng.random() < cw / (cw + ch)):
            m = rng.randrange(x0 + 1, x1); cut(x0, y0, m, y1); cut(m, y0, x1, y1)
        else:
            m = rng.randrange(y0 + 1, y1); cut(x0, y0, x1, m); cut(x0, m, x1, y1)
    cut(0, 0, w, h)
    room = [0] * (w * h)
    rooms.sort(key=lambda r: (r[1], r[0]))
    for i, (x0, y0, x1, y1) in enumerate(rooms):
        for y in range(y0, y1):
            for x in range(x0, x1):
                room[y * w + x] = i
    return room, len(rooms)

def neighbours(w, h, c):
    x, y = c % w, c // w
    if x > 0: yield c - 1
    if x + 1 < w: yield c + 1
    if y > 0: yield c - w
    if y + 1 < h: yield c + w

def connected(w, h, black):
    start = next((c for c in range(w * h) if not black[c]), None)
    if start is None: return False
    seen = {start}; st = [start]
    while st:
        c = st.pop()
        for n in neighbours(w, h, c):
            if not black[n] and n not in seen:
                seen.add(n); st.append(n)
    return len(seen) == black.count(False)

def can_black(w, h, black, c):
    if black[c] or any(black[n] for n in neighbours(w, h, c)): return False
    black[c] = True
    ok = connected(w, h, black)
    black[c] = False
    return ok

def runs(w, h, room, black):
    """白の並びで 3 部屋以上にまたがるもの(最小の窓)を返す。"""
    out = []
    for horizontal in (True, False):
        outer, inner = (h, w) if horizontal else (w, h)
        for a in range(outer):
            line = [a * w + b for b in range(inner)] if horizontal else [b * w + a for b in range(inner)]
            i = 0
            while i < len(line):
                if black[line[i]]: i += 1; continue
                j = i
                while j < len(line) and not black[line[j]]: j += 1
                seg = line[i:j]
                # seg の中で 3 部屋にまたがる最小の区間
                k = 0
                while k < len(seg):
                    r0 = room[seg[k]]
                    m = k
                    seen = [r0]
                    while m + 1 < len(seg) and len(seen) < 3:
                        m += 1
                        if room[seg[m]] != seen[-1]: seen.append(room[seg[m]])
                    if len(seen) >= 3:
                        # 先頭の部屋の最後のマスから 3 部屋目の最初のマスまで
                        s = k
                        while room[seg[s + 1]] == r0: s += 1
                        out.append(seg[s:m + 1]); break
                    k = len(seg)
                i = j
    return out

def solution(rng, w, h, room):
    black = [False] * (w * h)
    cells = list(range(w * h)); rng.shuffle(cells)
    density = rng.choice([0.5, 0.8, 1.0, 1.0])
    for c in cells:
        if rng.random() < density and can_black(w, h, black, c): black[c] = True
    for _ in range(4 * w * h):
        bad = runs(w, h, room, black)
        if not bad: return black
        win = rng.choice(bad)
        opts = [c for c in win if can_black(w, h, black, c)]
        if not opts:
            # 近くの黒を 1 つ外してやり直す
            near = [n for c in win for n in neighbours(w, h, c) if black[n]]
            if not near: return None
            black[rng.choice(near)] = False
            continue
        black[rng.choice(opts)] = True
    return None

def main():
    dst, count = sys.argv[1], int(sys.argv[2])
    rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    shapes = [(5, 5), (6, 6), (7, 7), (8, 8), (10, 10), (10, 10), (12, 12), (14, 14), (17, 17), (20, 6), (6, 20), (24, 8), (8, 24), (30, 5), (36, 10), (10, 36), (20, 20), (9, 13)]
    out = []
    tries = 0
    while len(out) < count:
        tries += 1
        w, h = rng.choice(shapes)
        big = rng.choice([4, 6, 9, 12, 20, 35, 60])
        room, n = partition(rng, w, h, big)
        black = solution(rng, w, h, room)
        if black is None: continue
        p = rng.choice([0.5, 0.7, 0.85, 0.95, 1.0])
        clues = []
        for r in range(n):
            clues.append(sum(black[c] for c in range(w * h) if room[c] == r) if rng.random() < p else None)
        if all(c is None for c in clues): continue
        vb = [room[y * w + x] != room[y * w + x + 1] for y in range(h) for x in range(w - 1)]
        hb = [room[y * w + x] != room[(y + 1) * w + x] for y in range(h - 1) for x in range(w)]
        out.append("g%d-%dx%d-b%d-p%d\t%s\n" % (len(out), w, h, big, int(p * 100), encode(w, h, vb, hb, clues)))
    open(dst, "w").writelines(out)
    print(len(out), "boards,", tries, "tries")

if __name__ == "__main__":
    main()
