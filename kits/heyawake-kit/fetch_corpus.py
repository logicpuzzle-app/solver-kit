#!/usr/bin/env python3
"""puzsq からへやわけ(kind 7)の問題を集めて corpus.tsv にする。

usage: python3 fetch_corpus.py [--max-cells 900]

出力は `id<TAB>申告難易度<TAB>puzz.link コード`。

API は 1 回で全件返す。返るのは
`{"<id>": {"kind":18, "difficulty":3, "variation":0, "url":"https://puzz.link/p?heyawake/..."}}`
という id をキーにした辞書。`variation != 0` は追加ルールつきの変種なので落とす。

**不定形へやわけは入れる。**部屋が長方形でないもの・部屋を仕切らない太線があるものは、
標準ルール(白の並びが太線を 2 本またがない)でそのまま解ける。puzz.link の `heyawacky/` も
`heyawake/` の別名なので読む。変種として投稿されていても、違いが「3 部屋またぎ禁を太線
2 本またぎ禁と読む」だけのものは `testdata/included.tsv`(`id<TAB>理由`)に載せて入れる。

`testdata/excluded.tsv`(`id<TAB>理由`)にある問題も落とす。標準ルールで読めない
もの(変種・壊れた URL)と、全探索で答えが 1 つでないと分かったものを載せてある。
変種は `variation` が立っていないものも混じっていて、標準ルールで解くと答えが
複数あるか 1 つもないかのどちらかになる。

**極端に大きい盤面が混じっている**(137x112 など)。較正には使えるが 1 問で何分も
かかるので、既定では 900 マス(30x30 相当)までに絞る。
"""

import json
import sys
import urllib.request
from pathlib import Path

KIND = 7
API = f"https://puzsq.logicpuzzle.app/api/problem/kind/{KIND}"
OUT = Path(__file__).parent / "testdata/corpus.tsv"
EXCLUDED = Path(__file__).parent / "testdata/excluded.tsv"
INCLUDED = Path(__file__).parent / "testdata/included.tsv"
KINDS = ("heyawake/", "heyawacky/")


def listed_ids(path):
    if not path.exists():
        return set()
    return {
        int(line.split("\t")[0])
        for line in path.read_text().splitlines()
        if line and not line.startswith("#")
    }


def main():
    args = sys.argv[1:]
    max_cells = int(args[args.index("--max-cells") + 1]) if "--max-cells" in args else 900

    with urllib.request.urlopen(API, timeout=60) as res:
        data = json.loads(res.read())
    print(f"{len(data)} 件")

    rows = []
    excluded = listed_ids(EXCLUDED)
    included = listed_ids(INCLUDED)
    skipped_variant = skipped_big = skipped_listed = 0
    for pid, row in data.items():
        if int(pid) in excluded:
            skipped_listed += 1
            continue
        if row.get("variation") and int(pid) not in included:
            skipped_variant += 1
            continue
        difficulty = row.get("difficulty")
        url = row.get("url") or ""
        if not difficulty or not any(kind in url for kind in KINDS):
            skipped_variant += 1
            continue
        code = url.split("?", 1)[-1]
        parts = code.split("/")
        try:
            cells = int(parts[1]) * int(parts[2])
        except (IndexError, ValueError):
            continue
        if cells > max_cells:
            skipped_big += 1
            continue
        rows.append((int(pid), int(difficulty), code))

    rows.sort()
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text("\n".join(f"{a}\t{b}\t{c}" for a, b, c in rows) + "\n")
    print(
        f"変種を除外 {skipped_variant} / 大きすぎる盤面を除外 {skipped_big}"
        f" / excluded.tsv で除外 {skipped_listed}"
    )
    print(f"{len(rows)} 問を {OUT} に書き出しました")

    counts = {}
    for _, difficulty, _ in rows:
        counts[difficulty] = counts.get(difficulty, 0) + 1
    print("申告の分布: " + "  ".join(f"★{k}:{counts.get(k, 0)}" for k in sorted(counts)))


if __name__ == "__main__":
    main()
