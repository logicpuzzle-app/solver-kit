#!/usr/bin/env python3
"""Display a stuck trace beside an independent answer for local development."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/lits"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path, nargs="?", default=ROOT/"testdata/corpus.tsv")
    parser.add_argument("--tier", type=int, choices=range(1, 8), default=5)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--declared", type=str)
    parser.add_argument("--max-cells", type=int)
    parser.add_argument("--results", type=Path, help="measure.py JSONL to select earlier stuck rows")
    args = parser.parse_args()
    selected = None
    if args.results:
        selected = {r["id"] for r in map(json.loads,args.results.read_text().splitlines())
                    if (r.get("state", "").lower()=="stuck" or r.get("tier", 0) > args.tier) and r.get("solutions")=="1"
                    and (args.max_cells is None or r.get("w", 0)*r.get("h", 0) <= args.max_cells)}
    shown = 0
    for line in args.tsv.read_text().splitlines():
        cols=line.split("\t")
        if selected is not None and cols[0] not in selected:
            continue
        if args.declared is not None and (len(cols)<3 or cols[1]!=args.declared):
            continue
        if args.max_cells is not None:
            parts = cols[-1].split("?")[-1].split("/")
            if int(parts[1]) * int(parts[2]) > args.max_cells:
                continue
        with tempfile.NamedTemporaryFile(mode="w",prefix="corpus-",suffix=".tsv") as file:
            file.write(line+"\n")
            file.flush()
            result=json.loads(subprocess.check_output([BIN,"trace",file.name,"--tier",str(args.tier),"--steps"],text=True))
        if result.get("state","").lower()!="stuck":
            continue
        answer=subprocess.check_output([BIN,"answer",cols[-1]],text=True).splitlines()
        w,h=result["w"],result["h"]
        if len(answer)!=h:
            continue
        print(f"{w}×{h}, tier {result['tier']}, {result['steps']} steps")
        payload = cols[-1].split("?", 1)[-1].split("/", 3)[-1]
        payload = payload.split("/", 1)[0].split(maxsplit=1)[0] if payload.strip() else ""
        nv = ((w-1)*h + 4)//5
        def bits(text, count):
            values = [bool(int(c, 32) & bit) for c in text for bit in (16,8,4,2,1)]
            return (values + [False]*count)[:count]
        vertical = bits(payload[:nv], (w-1)*h)
        horizontal = bits(payload[nv:nv+(w*(h-1)+4)//5], w*(h-1))
        def draw(cells, y):
            return "".join(c + ("|" if x+1<w and vertical[y*(w-1)+x] else " ")
                           for x,c in enumerate(cells))
        for y in range(h):
            labels=answer[y].split()
            cells=result["black"][y*w:(y+1)*w]
            partial=["#" if cell is True else "." if cell is False else "?" for cell in cells]
            print(draw(partial,y),"   |   ",draw(labels,y))
            if y+1<h:
                wall="".join("- " if horizontal[y*w+x] else "  " for x in range(w))
                print(wall,"   |   ",wall)
        shown+=1
        if shown>=args.count:
            break


if __name__=="__main__":
    main()
