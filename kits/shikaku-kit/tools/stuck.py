#!/usr/bin/env python3
"""Display partial ownership and independent answer side by side."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/shikaku"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path, nargs="?", default=ROOT/"testdata/corpus.tsv")
    parser.add_argument("--tier", type=int, choices=range(1,8), default=5)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--declared")
    parser.add_argument("--max-cells", type=int)
    parser.add_argument("--results", type=Path)
    args = parser.parse_args()
    selected = None
    if args.results:
        selected = {r["id"] for r in map(json.loads,args.results.read_text().splitlines())
                    if r.get("solutions")=="1" and (r.get("state")=="stuck" or r.get("tier",0)>args.tier)}
    shown = 0
    for line in args.tsv.read_text().splitlines():
        cols=line.split("\t")
        if selected is not None and cols[0] not in selected:
            continue
        if args.declared is not None and (len(cols)<3 or cols[1]!=args.declared):
            continue
        parts=cols[-1].split("?")[-1].split("/")
        if args.max_cells is not None and int(parts[1])*int(parts[2])>args.max_cells:
            continue
        result=json.loads(subprocess.check_output([BIN,"trace","-","--tier",str(args.tier),"--steps","--count"],input=line+"\n",text=True,timeout=120))
        if result.get("state")!="stuck" or result.get("solutions")!="1":
            continue
        w,h=result["w"],result["h"]
        answer=subprocess.check_output([BIN,"answer",cols[-1]],text=True,timeout=120).splitlines()
        print(f"{w}×{h}, tier {result['tier']}, {result['steps']} steps")
        clues={i:("?" if c=="Unknown" else str(c["Number"])) for i,c in result["clues"]}
        labels=[f"{v}" if v is not None else "?" for v in result["owner"]]
        for i,c in clues.items():
            labels[i]=f"{labels[i]}:{c}"
        width=max(3,max(map(len,labels)))
        for y in range(h):
            partial=" ".join(f"{v:>{width}}" for v in labels[y*w:(y+1)*w])
            correct=" ".join(f"{v:>{width}}" for v in answer[y].split())
            print(partial,"  |  ",correct)
        shown+=1
        if shown>=args.count:
            break


if __name__=="__main__":
    main()
