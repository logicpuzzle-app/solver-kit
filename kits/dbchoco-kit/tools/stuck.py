#!/usr/bin/env python3
"""Display partial edge assignments beside the independent solution."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/dbchoco"


def draw(w, h, gray, clues, walls):
    def mark(edge, vertical):
        value = walls[edge]
        return ("│" if vertical else "───") if value is True else ("·" if vertical else "···") if value is False else ("?" if vertical else "???")
    rows = []
    for y in range(h):
        rows.append("".join((("■" if gray[y*w+x] else "□") + f"{clues[y*w+x]:>2}") +
                            (mark(y*(w-1)+x, True) if x+1<w else "") for x in range(w)))
        if y+1<h:
            rows.append(" ".join(mark((w-1)*h+y*w+x, False) for x in range(w)))
    return rows


def decode_clues(body, count):
    pos=0
    clues=[""] * count
    i=0
    extended={"-":(2,0),"+":(3,0),"=":(3,4096),"%":(3,8192),"@":(3,8192),"*":(4,12240),"$":(5,77776)}
    while i<len(body) and pos<count:
        ch=body[i]
        i+=1
        if ch in "0123456789abcdef":
            clues[pos]=str(int(ch,16));pos+=1
        elif ch==".":
            clues[pos]="?";pos+=1
        elif "g"<=ch<="z":
            pos+=ord(ch)-ord("g")+1
        elif ch in extended:
            size,offset=extended[ch]
            clues[pos]=str(int(body[i:i+size],16)+offset);i+=size;pos+=1
        else:
            break
    return clues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path)
    parser.add_argument("--tier", type=int, choices=range(1,8), default=5)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--declared")
    parser.add_argument("--max-cells", type=int)
    parser.add_argument("--results", type=Path)
    parser.add_argument("--oracle", type=Path)
    parser.add_argument("--measured", action="store_true", help="display the recorded partial board instead of solving again")
    parser.add_argument("--min-cells", type=int, default=0)
    parser.add_argument("--min-empty", type=float, default=0)
    parser.add_argument("--max-empty", type=float, default=1)
    parser.add_argument("--min-declared", type=int, default=1)
    parser.add_argument("--max-declared", type=int, default=5)
    args = parser.parse_args()
    from measure import read_oracle
    oracle = read_oracle(args.oracle)
    selected = None
    records = {}
    if args.results:
        records = {r["id"]:r for r in map(json.loads,args.results.read_text().splitlines())}
        selected = {i for i,r in records.items()
                    if (r.get("state")=="stuck" or (not args.measured and r.get("tier",0)>args.tier))
                    and (oracle.get(i,("?", ""))[0]=="1" or
                         (oracle.get(i,("?", ""))[0]=="?" and r.get("solutions")=="1"))}
    shown=0
    for line in args.tsv.read_text().splitlines():
        cols=line.split("\t")
        if selected is not None and cols[0] not in selected:
            continue
        if args.declared is not None and (len(cols)<3 or cols[1]!=args.declared):
            continue
        _,w,h,body=cols[-1].split("?")[-1].split("/",3)
        w,h=int(w),int(h)
        if not args.min_declared <= int(cols[1] if len(cols)>2 else 1) <= args.max_declared:
            continue
        clues=decode_clues(body[(w*h+4)//5:],w*h)
        empty=sum(c in ("", "?") for c in clues)/(w*h)
        if not args.min_empty <= empty <= args.max_empty or w*h < args.min_cells:
            continue
        if args.max_cells and w*h>args.max_cells:
            continue
        known, answer=oracle.get(cols[0], ("?", ""))
        if args.measured:
            r=records.get(cols[0],{}).copy()
            if "walls" not in r:
                continue
        else:
            with tempfile.NamedTemporaryFile(mode="w",prefix="corpus-",suffix=".tsv") as file:
                file.write(line+"\n")
                file.flush()
                command=[BIN,"trace",file.name,"--tier",str(args.tier),"--steps"]
                if known == "?":
                    command.append("--count")
                r=json.loads(subprocess.check_output(command,text=True))
        if known=="1":
            r["solutions"]="1"
            r["answer"]=[c=="1" for c in answer]
        if r.get("state")!="stuck" or r.get("solutions")!="1":
            continue
        gray=[bool(int(c,32)&bit) for c in body[:(w*h+4)//5] for bit in (16,8,4,2,1)][:w*h]
        print(f"{w}×{h}, tier {r['tier']}, {r['steps']} steps")
        clues=decode_clues(body[(w*h+4)//5:],w*h)
        for a,b in zip(draw(w,h,gray,clues,r["walls"]),draw(w,h,gray,clues,r["answer"])):
            print(a,"   │   ",b)
        shown+=1
        if shown>=args.count:
            break


if __name__=="__main__":
    main()
