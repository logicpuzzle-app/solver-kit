#!/usr/bin/env python3
"""Display a stuck trace beside an independent answer for local development."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
from measure import TECHNIQUES

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/shakashaka"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path, nargs="?", default=ROOT/"testdata/corpus.tsv")
    parser.add_argument("--tier", type=int, choices=range(1, 8), default=5)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--declared", type=str)
    parser.add_argument("--results", type=Path, help="measure.py JSONL to select earlier stuck rows")
    parser.add_argument("--max-cells",type=int,default=1600)
    args = parser.parse_args()
    selected = None
    if args.results:
        selected = {r["id"] for r in map(json.loads,args.results.read_text().splitlines())
                    if r.get("state","").lower()=="stuck" and r.get("solutions")=="1"}
    shown = 0
    for line in args.tsv.read_text().splitlines():
        cols=line.split("\t")
        if selected is not None and cols[0] not in selected:
            continue
        if args.declared is not None and (len(cols)<3 or cols[1]!=args.declared):
            continue
        with tempfile.NamedTemporaryFile(mode="w",prefix="corpus-",suffix=".tsv") as file:
            file.write(line+"\n")
            file.flush()
            result=json.loads(subprocess.check_output([BIN,"trace",file.name,"--tier",str(args.tier),"--steps"],text=True))
        if result.get("state","").lower()!="stuck" or result["w"]*result["h"]>args.max_cells:
            continue
        answer=subprocess.check_output([BIN,"answer",cols[-1]],text=True).splitlines()
        w,h=result["w"],result["h"]
        if len(answer)!=h:
            continue
        print(f"{w}×{h}, tier {result['tier']}, {result['steps']} steps")
        print("techniques", {name: count for name, count in zip(TECHNIQUES, result["summary"]["technique_counts"]) if count})
        # Preserve the circle labels from the answer rendering.
        for y in range(h):
            labels=answer[y].split()
            cells=result["cells"][y*w:(y+1)*w]
            partial=[label if label not in (".","◤","◥","◢","◣") else ".◤◥◢◣"[cell.bit_length()-1] if cell.bit_count()==1 else "△" if not cell&1 else "?" for label,cell in zip(labels,cells)]
            print("".join(f"{c:>3}" for c in partial),"   |   ",answer[y])
        shown+=1
        if shown>=args.count:
            break


if __name__=="__main__":
    main()
