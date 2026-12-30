#!/usr/bin/env python3
"""Measure a TSV with independent solution counting, using at most sixteen workers."""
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
BIN = ROOT / "rust/target/release/dbchoco"


def percentile(values, q):
    if not values:
        return 0
    return sorted(values)[max(0, math.ceil(len(values)*q)-1)]


def distribution(values):
    return {label: round(percentile(values, q), 3) for label, q in
            [("median", .5), ("p90", .9), ("p99", .99), ("max", 1)]}


def read_oracle(path):
    if not path:
        return {}
    result = {}
    for line in path.read_text().splitlines():
        cols = line.split("\t")
        if len(cols) == 3 and cols[1] in ("0", "1", "2+", "?"):
            result[cols[0]] = (cols[1], cols[2])
    return result


def apply_oracle(row, oracle):
    if "error" in row:
        return
    row["kit_solutions"] = row.get("solutions", "?")
    row["kit_first_found"] = row.get("answer") is not None
    count, edges = oracle.get(row["id"], ("?", ""))
    row["oracle_solutions"] = count
    if count == "?":
        return
    row["solutions"] = count
    row["count_mismatch"] = row["kit_solutions"] not in ("?", count)
    row["count_unconfirmed"] = row["kit_solutions"] == "?"
    if count == "1":
        answer = [c == "1" if c in "01" else None for c in edges]
        row["answer_mismatch"] = row.get("answer") is not None and row["answer"] != answer
        assert len(answer) == len(row["walls"]) and None not in answer
        row["sound"] = all(v is None or v == a for v, a in zip(row["walls"], answer)) and all(
            all(answer[e] for e in step["wall"]) and all(not answer[e] for e in step["open"])
            for step in row["step_list"])
        row["answer"] = answer


def report(rows):
    valid = [r for r in rows if "error" not in r]
    unique = [r for r in valid if r.get("solutions") == "1"]
    print("rows", len(rows), "errors", len(rows)-len(valid))
    print("oracle unique", sum(r.get("oracle_solutions")=="1" for r in valid))
    print("oracle count mismatches",sum(r.get("count_mismatch",False) for r in valid), "unconfirmed",sum(r.get("count_unconfirmed",False) for r in valid), "answer mismatches",sum(r.get("answer_mismatch",False) for r in valid))
    print("kit solutions", dict(collections.Counter(r.get("kit_solutions") for r in valid)))
    print("solutions", dict(collections.Counter(r.get("solutions") for r in valid)))
    checked = [r for r in valid if "sound" in r]
    print("sound checked", len(checked), "/", len(valid))
    print("sound failures", sum(not r["sound"] for r in checked),
          "broken", sum(r["state"].lower() == "broken" for r in unique))
    print("solved (known unique)", sum(r["state"].lower() == "solved" for r in unique), "/", len(unique))
    solved = [r for r in valid if r["state"].lower() == "solved"]
    print("solved (all)", len(solved), "/", len(valid))
    print("completion rates (known unique)", {t: round(100*sum(r["state"]=="solved" and r["tier"]<=t for r in unique)/max(1,len(unique)),2) for t in (5,6,7)})
    oracle_unique=[r for r in valid if r.get("oracle_solutions")=="1"]
    if oracle_unique:
        print("oracle first answers compared",sum(r.get("kit_first_found",r.get("kit_solutions")=="1") for r in oracle_unique))
        print("oracle unique sound failures",sum(not r.get("sound",False) for r in oracle_unique),
              "broken",sum(r["state"]=="broken" for r in oracle_unique))
        for d in ["all"]+sorted({r.get("declared","") for r in oracle_unique}):
            group=[r for r in oracle_unique if d=="all" or r.get("declared","")==d]
            done=[sum(r["state"]=="solved" and r["tier"]<=t for r in group) for t in (5,6,7)]
            print("oracle completion",d,len(group),done,[round(100*n/max(1,len(group)),2) for n in done])
    print("solved by tier (cumulative)", {t: sum(r["tier"] <= t for r in solved if r.get("solutions")=="1") for t in range(1, 8)})
    print("technique counts", [sum(counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    print("technique edges", [sum(counts) for counts in zip(*(r["summary"]["technique_edges"] for r in valid))])
    long_users=[r for r in unique if r["summary"].get("long_reads",0)]
    print("long read users",len(long_users),"steps",sum(r["summary"]["long_reads"] for r in long_users),
          "steps distribution",distribution([r["summary"]["long_reads"] for r in long_users]),
          "proofs",distribution([r["summary"].get("long_read_proofs",0) for r in long_users]),
          "edges",distribution([r["summary"].get("long_read_edges",0) for r in long_users]),
          "nodes",distribution([r["summary"]["long_read_nodes"] for r in long_users]),
          "work",distribution([r["summary"]["long_read_work"] for r in long_users]))
    for key in ("long_read_legacy_nodes", "long_read_catalog_nodes", "long_read_catalog_checks", "long_read_branch_nodes"):
        if any(key in r["summary"] for r in valid):
            print(key, distribution([r["summary"].get(key, 0) for r in long_users]))
    if oracle_unique:
        print("oracle completion before long reads",sum(r["state"]=="solved" and not r["summary"].get("long_reads",0) for r in oracle_unique))
    print("step/edge ratio", distribution([r["steps"]/max(1,r["summary"]["edges"]) for r in unique]))
    print("technique problem counts", [sum(n > 0 for n in counts) for counts in zip(*(r["summary"]["technique_counts"] for r in valid))])
    for large in (False, True):
        group = [r for r in valid if (r["w"] * r["h"] > 400) == large]
        print("solved", ">400" if large else "<=400", sum(r["state"] == "solved" for r in group), "/", len(group))
    print("time ms (all)", distribution([r["ms"] for r in valid]))
    print("time ms (<=400)", distribution([r["ms"] for r in valid if r["w"]*r["h"]<=400]))
    for label, group in [
        ("all", valid),
        ("<=400", [r for r in valid if r["w"]*r["h"]<=400]),
        ("oracle unique", oracle_unique),
        ("oracle unique <=400", [r for r in oracle_unique if r["w"]*r["h"]<=400]),
        ("no long read work", [r for r in valid if not r["summary"].get("long_read_work",0)
                               and not r["summary"].get("long_read_nodes",0)]),
    ]:
        print("time ms", label, distribution([r["ms"] for r in group]),
              "over 5s / 30s / 60s", [sum(r["ms"]>t for r in group) for t in (5_000,30_000,60_000)])
    print("work (unique)", distribution([r["summary"]["work"] for r in unique]))
    print("work (trial users)", distribution([r["summary"]["work"] for r in unique if r["summary"]["trials"] or r["summary"]["nested_trials"]]))
    print("max step work (unique)", distribution([r["summary"]["max_step_work"] for r in unique]))
    print("count nodes", distribution([r["count_nodes"] for r in valid if "count_nodes" in r]))
    for area in (100,400):
        group=[r for r in valid if r["w"]*r["h"]<=area and "count_ms" in r]
        print("count ms",area,distribution([r["count_ms"] for r in group]))
    for label,group in [("decided",[r for r in valid if r.get("kit_solutions")!="?"]),
                        ("undecided",[r for r in valid if r.get("kit_solutions")=="?"])]:
        print("count",label,len(group),"cells",distribution([r["summary"]["cells"] for r in group]),
              "empty",distribution([1-r["summary"]["numbers"]/r["summary"]["cells"] for r in group]),
              "max color group",distribution([r["summary"]["max_color_group"] for r in group]))
    print("shape attempts",sum(r["summary"].get("shape_attempts",0) for r in valid),
          "cutoffs",sum(r["summary"].get("shape_cutoffs",0) for r in valid),
          "puzzles with cutoffs",sum(r["summary"].get("shape_cutoffs",0)>0 for r in valid))
    attempts = sum(r["summary"].get("shape_attempts",0) for r in valid)
    cutoffs = sum(r["summary"].get("shape_cutoffs",0) for r in valid)
    print("shape cutoff percent",round(100*cutoffs/max(1,attempts),2))
    partial_attempts = sum(r["summary"].get("partial_attempts", 0) for r in valid)
    partial_cutoffs = sum(r["summary"].get("partial_cutoffs", 0) for r in valid)
    print("partial attempts", partial_attempts, "partial cutoffs", partial_cutoffs,
          "puzzles with partial cutoffs", sum(r["summary"].get("partial_cutoffs", 0)>0 for r in valid))
    print("any shape cutoff puzzles", sum(r["summary"].get("partial_cutoffs",0)+r["summary"].get("shape_cutoffs",0)>0 for r in valid))
    cutoff_types = collections.Counter()
    for r in valid:
        for (cap, region, numbered, fixed), count in r["summary"].get("cutoff_types", []):
            size = "1-5" if cap <= 5 else "6-8" if cap <= 8 else "9-12" if cap <= 12 else "13+"
            cutoff_types[(bool(numbered), size, fixed == 1)] += count
    print("full cutoff types (numbered, cap, singleton)", dict(cutoff_types))
    for d in sorted({r.get("declared","") for r in valid}):
        shapes=[s for r in valid if r.get("declared","")==d for s in r.get("shape_stats",[])]
        if shapes:
            print("shape distribution",d,len(shapes),"candidates",distribution([s[1] for s in shapes]),
                  "size",distribution([s[2] for s in shapes]),"numbered",sum(s[3] for s in shapes),
                  "copied",sum(s[4] for s in shapes), "shape kinds", distribution([s[5] for s in shapes if len(s)>5]))
    print("count undecided <=400", sum(r.get("kit_solutions",r.get("solutions","?"))=="?" and r["w"]*r["h"]<=400 for r in valid))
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
    parser.add_argument("--binary",type=Path,default=BIN,help="use a fixed release executable for this measurement")
    parser.add_argument("--jobs", type=int, choices=range(1,17), default=1)
    parser.add_argument("--output", "--out", type=Path)
    parser.add_argument("--resume", type=Path, help="reuse rows from an interrupted run with the same limits")
    parser.add_argument("--oracle", type=Path)
    parser.add_argument("--no-count",action="store_true",help="measure only the hand solver, using the oracle for verification")
    parser.add_argument("--oracle-only", action="store_true",
                        help="skip independent counting where the oracle is decided (solver experiments only)")
    parser.add_argument("--steps", action="store_true", help="include the step list in JSONL output")
    parser.add_argument("--tier", type=int, choices=range(1,8))
    parser.add_argument("--no-trial", action="store_true")
    parser.add_argument("--trial-work", type=int)
    parser.add_argument("--total-work", type=int)
    parser.add_argument("--nodes", type=int)
    parser.add_argument("--interactive", action="store_true")
    parser.add_argument("--long-read-nodes", type=int)
    parser.add_argument("--long-read-work", type=int)
    args = parser.parse_args()
    if args.oracle_only and not args.oracle:
        parser.error("--oracle-only requires --oracle")
    rows = args.tsv.read_text().splitlines()
    command = [str(args.binary.resolve()), "trace", "--count"]
    if args.interactive:
        command.append("--interactive")
    for name in ("tier","trial_work","total_work","nodes","long_read_nodes","long_read_work"):
        value = getattr(args,name)
        if value is not None:
            command.extend(["--"+name.replace("_","-"),str(value)])
    if args.no_trial:
        command.append("--no-trial")
    oracle = read_oracle(args.oracle)
    command.append("--steps")

    def measure(line):
        # Temporary input contains one puzzle and is removed immediately.
        cols = line.split("\t")
        with tempfile.NamedTemporaryFile(mode="w", prefix="corpus-", suffix=".tsv") as file:
            file.write(line+"\n")
            file.flush()
            flags=command[2:]
            if args.no_count or (args.oracle_only and oracle.get(cols[0],("?", ""))[0]!="?"):
                flags=[flag for flag in flags if flag!="--count"]
            result = subprocess.run(command[:2]+[file.name]+flags, text=True,
                                    capture_output=True, check=True)
        row = json.loads(result.stdout)
        if len(cols)>2:
            row["declared"] = cols[1]
        apply_oracle(row, oracle)
        if "step_list" in row:
            row["shape_stats"] = [[s["technique"], s["candidates"], s["shape_size"], s["shape_numbered"], s["shape_copied"], s.get("shape_count", 0)] for s in row["step_list"] if s.get("candidates") is not None and not s.get("partial", False)]
        if "step_list" in row:
            row["partial_stats"] = [[s["technique"], s["candidates"], s["depth"], s["shape_size"]]
                                    for s in row["step_list"] if s.get("partial", False) and s["technique"] not in ("partner_moves","long_read")]
        if not args.steps:
            row.pop("step_list", None)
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
                # Re-run rows whose reference answer changed, so every
                # recorded step is checked against the new table.
                if args.oracle and row.get("oracle_solutions") != oracle.get(row["id"],("?", ""))[0]:
                    continue
                if args.steps and "step_list" not in row:
                    continue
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
