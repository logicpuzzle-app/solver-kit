#!/usr/bin/env python3
"""Measure a TSV with independent solution counting, using at most six workers."""
import argparse
import collections
import concurrent.futures
import json
import math
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/shakashaka"
TECHNIQUES = ('zero', 'saturation', 'edge_saturation', 'wall', 'reflection', 'zero_diagonal', 'clue_diagonal', 'black_diagonal', 'wall_black', 'black_corner', 'rectangle', 'white_chain', 'white_divide', 'wall_clue', 'l_corner', 'clue_corner', 'one_corner', 'black_sandwich', 'gap_triangles', 'one_knight', 'four_knight', 'corner_read', 'short_read', 'trial', 'nested_trial')


def percentile(values, q):
    if not values:
        return 0
    return sorted(values)[max(0, math.ceil(len(values)*q)-1)]


def distribution(values):
    return {label: round(percentile(values, q), 3) for label, q in
            [("median", .5), ("p90", .9), ("p99", .99), ("max", 1)]}


def report(rows):
    valid = [r for r in rows if "error" not in r]
    unique = [r for r in valid if r.get("solutions") == "1"]
    print("rows", len(rows), "errors", len(rows)-len(valid))
    print("solutions", dict(collections.Counter(r.get("solutions") for r in valid)))
    checked = [r for r in unique if "sound" in r]
    print("sound checked", len(checked), "/", len(valid))
    print("sound failures", sum(not r["sound"] for r in checked),
          "broken", sum(r["state"].lower() == "broken" for r in unique))
    print("solved (known unique)", sum(r["state"].lower() == "solved" for r in unique), "/", len(unique))
    solved = [r for r in valid if r["state"].lower() == "solved"]
    print("solved (all)", len(solved), "/", len(valid))
    print("solved by tier (cumulative)", {t: sum(r["tier"] <= t for r in solved) for t in range(1, 8)})
    print("unique completion by tier", {t: round(100*sum(r["state"]=="solved" and r["tier"]<=t for r in unique)/max(1,len(unique)),3) for t in (5,6,7)})
    print("technique order", TECHNIQUES)
    print("technique counts", [sum(counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    print("technique cells", [sum(counts) for counts in zip(*(r["summary"]["technique_cells"] for r in valid))])
    print("technique updates", [sum(counts) for counts in zip(*(r["summary"]["technique_updates"] for r in valid))])
    print("total time ms", sum(r["ms"] for r in valid))
    print("technique puzzles", [sum(count > 0 for count in counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    print("steps", distribution([r["steps"] for r in valid]))
    print("steps / white", distribution([r["steps"]/max(1,r["summary"]["white"]) for r in valid]))
    print("read rounds", [sum(counts) for counts in zip(*(r["summary"]["read_round_counts"] for r in valid))])
    for large in (False, True):
        group = [r for r in valid if (r["w"] * r["h"] > 400) == large]
        print("solved", ">400" if large else "<=400", sum(r["state"] == "solved" for r in group), "/", len(group))
    print("time ms (all)", distribution([r["ms"] for r in valid]))
    print("time ms (<=400)", distribution([r["ms"] for r in valid if r["w"]*r["h"]<=400]))
    print("work (unique)", distribution([r["summary"]["work"] for r in unique]))
    print("work (trial users)", distribution([r["summary"]["work"] for r in unique if sum(r["summary"]["tier_counts"][5:])]))
    print("count undecided all", sum(r["solutions"]=="?" for r in valid))
    print("count undecided <=400", sum(r["solutions"]=="?" and r["w"]*r["h"]<=400 for r in valid))
    print("declared (unique) | solved tier 0 1 2 3 4 5 6 7 | unsolved | total")
    for d in sorted({r.get("declared", "") for r in valid}):
        group = [r for r in unique if r.get("declared", "") == d]
        done = [r for r in group if r["state"].lower() == "solved"]
        tiers = collections.Counter(r["tier"] for r in done)
        print(d or "-", *(tiers[t] for t in range(8)), "|", len(group) - len(done), "|", len(group), "completion", round(100*len(done)/max(1,len(group)),2))
    print("stuck (unique) by area and tier", dict(sorted(collections.Counter(
        (next((s for s in (100,225,400,900) if r["w"]*r["h"]<=s), 10000),r["tier"])
        for r in unique if r["state"].lower()=="stuck").items())))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path, nargs="?", default=ROOT/"testdata/corpus.tsv")
    parser.add_argument("--jobs", type=int, choices=range(1,7), default=1)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--steps", action="store_true", help="include the step list in JSONL output")
    parser.add_argument("--tier", type=int, choices=range(1,8))
    parser.add_argument("--no-trial", action="store_true")
    parser.add_argument("--trial-work", type=int)
    parser.add_argument("--total-work", type=int)
    parser.add_argument("--nodes", type=int)
    args = parser.parse_args()
    rows = args.tsv.read_text().splitlines()
    command = [str(BIN), "trace", "--count"]
    for name in ("tier","trial_work","total_work","nodes"):
        value = getattr(args,name)
        if value is not None:
            command.extend(["--"+name.replace("_","-"),str(value)])
    if args.no_trial:
        command.append("--no-trial")
    if args.steps:
        command.append("--steps")

    def measure(line):
        # Temporary input contains one puzzle and is removed immediately.
        cols = line.split("\t")
        with tempfile.NamedTemporaryFile(mode="w", prefix="corpus-", suffix=".tsv") as file:
            file.write(line+"\n")
            file.flush()
            result = subprocess.run(command[:2]+[file.name]+command[2:], text=True,
                                    capture_output=True, check=True)
        row = json.loads(result.stdout)
        if len(cols)>2:
            row["declared"] = cols[1]
        return row

    start=time.monotonic()
    results = [None] * len(rows)
    output = args.output.open("w") if args.output else None
    pool = concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs)
    try:
        pending = {pool.submit(measure, line): i for i, line in enumerate(rows)}
        for i, future in enumerate(concurrent.futures.as_completed(pending), 1):
            row = future.result()
            results[pending[future]] = row
            if output:
                output.write(json.dumps(row, ensure_ascii=False) + "\n")
                output.flush()
            if i % 100 == 0:
                print(f"processed {i}/{len(rows)} ({time.monotonic()-start:.1f}s)", flush=True)
    finally:
        pool.shutdown(wait=True, cancel_futures=True)
        if output:
            output.close()
    if args.output:
        with args.output.open("w") as output:
            for row in results:
                output.write(json.dumps(row, ensure_ascii=False) + "\n")
    report(results)
    print("wall seconds", round(time.monotonic()-start,3))


if __name__=="__main__":
    main()
