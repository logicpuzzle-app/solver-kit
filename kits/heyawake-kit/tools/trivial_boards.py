#!/usr/bin/env python3
"""解くところがない盤面の候補を作る(学習の錨にする)。

どの部屋も「数字 0 の長方形」か「数字 1 の 1 マス」で、部屋の数字だけで全マスが決まる盤面。
難易度 v10 の 193 特徴は `heyawake rate --tsv <この出力> --features` で取得する。
`train_rating.py --anchors` は、その結果から規則に合う候補 619 個を選ぶ。

  python3 tools/trivial_boards.py > candidates.tsv
  heyawake rate --tsv candidates.tsv --features > anchors.jsonl
"""
import random
import sys

SEED = 20261224
# 1 部屋・2 部屋・4 部屋の全白を作る大きさ。コーパスの大きさ(4〜900 マス、10×10 が 6 割)にまたがらせる。
SIZES = (
    [(w, h) for w in range(1, 7) for h in range(1, 7)]
    + [(n, n) for n in range(7, 21)]
    + [(12, 8), (8, 12), (15, 10), (10, 15), (18, 10), (10, 18), (20, 15), (24, 14), (36, 20), (20, 36), (30, 30)]
)
# 黒 1 マスの部屋を混ぜる盤面を試す大きさと回数。
CARVED = [((w, h), 12) for w in range(1, 7) for h in range(1, 7)] + [
    ((n, n), 150) for n in (7, 8, 9, 11, 12)
] + [((10, 10), 1200), ((17, 17), 150), ((15, 10), 100), ((10, 15), 100)]


def encode(width, height, rooms):
    """rooms: (x, y, w, h, clue) の長方形で盤面を敷き詰めたもの。puzz.link の heyawake の URL を返す。"""
    owner = {}
    for index, (x, y, w, h, _) in enumerate(rooms):
        for cy in range(y, y + h):
            for cx in range(x, x + w):
                assert (cx, cy) not in owner
                owner[cx, cy] = index
    assert len(owner) == width * height

    def pack(bits):
        chars = []
        for start in range(0, len(bits), 5):
            chunk = bits[start:start + 5] + [0] * (5 - len(bits[start:start + 5]))
            chars.append('0123456789abcdefghijklmnopqrstuv'[int(''.join(map(str, chunk)), 2)])
        return ''.join(chars)

    vertical = [int(owner[x, y] != owner[x + 1, y]) for y in range(height) for x in range(width - 1)]
    horizontal = [int(owner[x, y] != owner[x, y + 1]) for y in range(height - 1) for x in range(width)]
    # 数字は、部屋の左上のマスを上の行から順に見た並び。
    order = sorted(range(len(rooms)), key=lambda i: (rooms[i][1], rooms[i][0]))
    clues = ''.join(str(rooms[i][4]) for i in order)
    return f'https://puzz.link/p?heyawake/{width}/{height}/{pack(vertical)}{pack(horizontal)}{clues}'


def all_white(width, height, rng):
    """1 部屋、2 部屋(縦・横)、4 部屋(田の字)。全部の部屋が数字 0。"""
    yield [(0, 0, width, height, 0)]
    xs = list(range(1, width))
    ys = list(range(1, height))
    for x in rng.sample(xs, min(len(xs), 2)):
        yield [(0, 0, x, height, 0), (x, 0, width - x, height, 0)]
    for y in rng.sample(ys, min(len(ys), 2)):
        yield [(0, 0, width, y, 0), (0, y, width, height - y, 0)]
    crosses = [(x, y) for x in xs for y in ys]
    for x, y in rng.sample(crosses, min(len(crosses), 2)):
        yield [(0, 0, x, y, 0), (x, 0, width - x, y, 0),
               (0, y, x, height - y, 0), (x, y, width - x, height - y, 0)]


def carved(width, height, rng):
    """長方形をくり返し 2 つに割る。細い帯に割りやすくして、1 マスの部屋(数字 1)ができるようにする。"""
    rooms, stack = [], [(0, 0, width, height)]
    budget = rng.randint(1, 7)
    while stack:
        x, y, w, h = stack.pop()
        if (w == 1 and h == 1) or budget <= 0 or rng.random() < 0.15:
            clue = int(w == 1 and h == 1 and rng.random() < 0.8)
            rooms.append((x, y, w, h, clue))
            continue
        budget -= 1
        horizontal = h > 1 and (w == 1 or rng.random() < 0.5)
        length = h if horizontal else w
        cut = rng.choice([1, length - 1]) if rng.random() < 0.7 else rng.randint(1, length - 1)
        if horizontal:
            stack += [(x, y, w, cut), (x, y + cut, w, h - cut)]
        else:
            stack += [(x, y, cut, h), (x + cut, y, w - cut, h)]
    return rooms


def main():
    rng = random.Random(SEED)
    seen = set()
    print('id\tcode')

    def emit(kind, width, height, rooms):
        code = encode(width, height, rooms)
        if code not in seen:
            seen.add(code)
            print(f'{kind}-{len(seen)}\t{code}')

    for width, height in SIZES:
        for rooms in all_white(width, height, rng):
            emit('white', width, height, rooms)
    emit('black', 1, 1, [(0, 0, 1, 1, 1)])
    for (width, height), tries in CARVED:
        for _ in range(tries):
            rooms = carved(width, height, rng)
            if any(room[4] for room in rooms):
                emit('carved', width, height, rooms)
    print(f'{len(seen)} candidates', file=sys.stderr)


if __name__ == '__main__':
    main()
