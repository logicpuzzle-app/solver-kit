#!/usr/bin/env python3
"""Measure a TSV with independent solution counting, using at most eight workers."""
import argparse
import collections
import concurrent.futures
import json
import math
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "rust/target/release/shikaku"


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
    checked = [r for r in valid if "sound" in r]
    print("sound checked", len(checked), "/", len(valid))
    print("sound failures", sum(not r["sound"] for r in checked),
          "broken", sum(r["state"].lower() == "broken" for r in valid))
    print("broken (known unique)", sum(r["state"]=="broken" for r in unique))
    print("solved (known unique)", sum(r["state"].lower() == "solved" for r in unique), "/", len(unique))
    solved = [r for r in valid if r["state"].lower() == "solved"]
    print("solved (all)", len(solved), "/", len(valid))
    print("completion rates (known unique)", {t: round(100*sum(r["state"]=="solved" and r["tier"]<=t for r in unique)/max(1,len(unique)),2) for t in (3,5,6,7)})
    print("solved by tier (cumulative)", {t: sum(r["tier"] <= t for r in solved if r.get("solutions")=="1") for t in range(1, 8)})
    print("technique counts", [sum(counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    print("technique problem counts", [sum(n > 0 for n in counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    for large in (False, True):
        group = [r for r in valid if (r["w"] * r["h"] > 400) == large]
        print("solved", ">400" if large else "<=400", sum(r["state"] == "solved" for r in group), "/", len(group))
    print("time ms (all)", distribution([r["ms"] for r in valid]))
    print("time ms (<=400)", distribution([r["ms"] for r in valid if r["w"]*r["h"]<=400]))
    if all("summary_ms" in r for r in valid):
        print("summary ms (all)", distribution([r["summary_ms"] for r in valid]))
        print("solve + summary ms (all)", distribution([r["ms"] + r["summary_ms"] for r in valid]))
    print("work (unique)", distribution([r["summary"]["work"] for r in unique]))
    print("work (trial users)", distribution([r["summary"]["work"] for r in unique if r["summary"]["trials"] or r["summary"]["nested_trials"]]))
    print("max step work (unique)", distribution([r["summary"]["max_step_work"] for r in unique]))
    print("count nodes", distribution([r["count_nodes"] for r in valid if "count_nodes" in r]))
    print("steps (unique)", distribution([r["steps"] for r in unique]))
    print("steps per clue excluding 1", distribution([r["steps"]/max(1,r["summary"]["clues"]-r["summary"]["ones"]) for r in unique]))
    print("count undecided <=10000", sum(r["solutions"]=="?" and r["w"]*r["h"]<=10000 for r in valid))
    print("count undecided <=400", sum(r["solutions"]=="?" and r["w"]*r["h"]<=400 for r in valid))
    print("declared | solved tier 0 1 2 3 4 5 6 7 | unsolved | total | solved %")
    for d in sorted({r.get("declared", "") for r in valid}):
        group = [r for r in unique if r.get("declared", "") == d]
        done = [r for r in group if r["state"].lower() == "solved"]
        tiers = collections.Counter(r["tier"] for r in done)
        print(d or "-", *(tiers[t] for t in range(8)), "|", len(group) - len(done), "|", len(group), "|", round(100*len(done)/max(1,len(group)),2))
    print("known unique stuck by area and tier", dict(sorted(collections.Counter(
        (next((s for s in (100,225,400,900) if r["w"]*r["h"]<=s), 10000),r["tier"])
        for r in unique if r["state"].lower()=="stuck").items())))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tsv", type=Path, nargs="?", default=ROOT/"testdata/corpus.tsv")
    parser.add_argument("--jobs", type=int, choices=range(1,9), default=1)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--resume", type=Path, help="reuse rows from an interrupted run with the same limits")
    parser.add_argument("--steps", action="store_true", help="include the step list in JSONL output")
    parser.add_argument("--tier", type=int, choices=range(1,8))
    parser.add_argument("--no-trial", action="store_true")
    parser.add_argument("--unlimited", action="store_true")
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
    if args.unlimited:
        command.append("--unlimited")
    if args.steps:
        command.append("--steps")

    def measure(line):
        # Stream each row to the CLI without writing a temporary puzzle file.
        cols = line.split("\t")
        result = subprocess.run(command[:2]+["-"]+command[2:], input=line+"\n", text=True,
                                capture_output=True, check=True, timeout=120)
        row = json.loads(result.stdout)
        if len(cols)>2:
            row["declared"] = cols[1]
        return row

    # Small boards first so unusually large searches cannot delay the bulk.
    def area(line):
        try:
            parts = line.rsplit("\t", 1)[-1].split("?")[-1].split("/")
            return int(parts[1]) * int(parts[2])
        except (ValueError, IndexError):
            return 0
    start=time.monotonic()
    prior = {}
    if args.resume:
        for line in args.resume.read_text().splitlines():
            try:
                row = json.loads(line)
                prior[row["id"]] = row
            except (ValueError, KeyError):
                continue
    results = [prior.get(line.split("\t",1)[0]) for line in rows]
    output = args.output.open("w") if args.output else None
    if output:
        for row in results:
            if row is not None:
                output.write(json.dumps(row, ensure_ascii=False) + "\n")
        output.flush()
    pool = concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs)
    try:
        pending = {pool.submit(measure, rows[i]): i for i in sorted(range(len(rows)), key=lambda i: area(rows[i]), reverse=bool(args.resume)) if results[i] is None}
        for i, future in enumerate(concurrent.futures.as_completed(pending), 1+len(rows)-len(pending)):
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
