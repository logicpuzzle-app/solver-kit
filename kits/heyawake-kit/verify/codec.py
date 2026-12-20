"""puzz.link のへやわけコードの読み書き(検証用)。"""
B32 = "0123456789abcdefghijklmnopqrstuv"

def dec_bits(text, count):
    n = -(-count // 5)
    bits = []
    for ch in text[:n]:
        v = B32.index(ch)
        for b in (16, 8, 4, 2, 1):
            if len(bits) < count:
                bits.append(bool(v & b))
    return bits, text[n:]

def enc_bits(bits):
    out = []
    for i in range(0, len(bits), 5):
        chunk = bits[i:i + 5] + [False] * (5 - len(bits[i:i + 5]))
        out.append(B32[sum(b << (4 - k) for k, b in enumerate(chunk))])
    return "".join(out)

def rooms_of(w, h, vb, hb):
    room = [-1] * (w * h)
    n = 0
    for s in range(w * h):
        if room[s] >= 0:
            continue
        room[s] = n
        st = [s]
        while st:
            c = st.pop()
            x, y = c % w, c // w
            if x + 1 < w and not vb[y * (w - 1) + x] and room[c + 1] < 0:
                room[c + 1] = n; st.append(c + 1)
            if x > 0 and not vb[y * (w - 1) + x - 1] and room[c - 1] < 0:
                room[c - 1] = n; st.append(c - 1)
            if y + 1 < h and not hb[y * w + x] and room[c + w] < 0:
                room[c + w] = n; st.append(c + w)
            if y > 0 and not hb[(y - 1) * w + x] and room[c - w] < 0:
                room[c - w] = n; st.append(c - w)
        n += 1
    return room, n

def decode(code):
    _, w, h, body = code.split("/", 3)
    w, h = int(w), int(h)
    vb, rest = dec_bits(body, h * (w - 1))
    hb, rest = dec_bits(rest, (h - 1) * w)
    room, n = rooms_of(w, h, vb, hb)
    clues = [None] * n
    at = i = 0
    while i < len(rest) and at < n:
        ch = rest[i]
        if ch in "0123456789abcdef":
            clues[at] = int(ch, 16); at += 1; i += 1
        elif ch == "-":
            clues[at] = int(rest[i + 1:i + 3], 16); at += 1; i += 3
        elif ch == "+":
            clues[at] = int(rest[i + 1:i + 4], 16); at += 1; i += 4
        elif ch == ".":
            clues[at] = -1; at += 1; i += 1
        else:
            at += int(ch, 36) - 15; i += 1
    return w, h, vb, hb, clues

def encode(w, h, vb, hb, clues):
    out = []
    empty = 0
    def flush():
        nonlocal empty
        while empty > 0:
            t = min(empty, 20)
            out.append("0123456789abcdefghijklmnopqrstuvwxyz"[15 + t]); empty -= t
    for c in clues:
        if c is None:
            empty += 1
            continue
        flush()
        if c == -1: out.append(".")
        elif c < 16: out.append("%x" % c)
        elif c < 256: out.append("-%02x" % c)
        else: out.append("+%03x" % c)
    flush()
    return "heyawake/%d/%d/%s%s%s" % (w, h, enc_bits(vb), enc_bits(hb), "".join(out))
