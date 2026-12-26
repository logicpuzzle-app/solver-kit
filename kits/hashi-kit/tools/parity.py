#!/usr/bin/env python3
"""Compare Hashi traces with the upstream rating summary."""
import argparse
import gzip
import json
import math
from pathlib import Path

STEP_FIELDS = ("code", "checked", "targets", "draws", "score", "sharedWith", "stars", "branch")
SUMMARY_FIELDS = ("top", "rating", "warning", "preview")
MISSING = object()


def read_rows(path):
    opener = gzip.open if str(path).endswith(".gz") else open
    rows = {}
    with opener(path, "rt", encoding="utf-8") as source:
        for line in source:
            if line.strip():
                row = json.loads(line)
                key = str(row["id"])
                if key in rows:
                    raise ValueError(f"duplicate id {key}")
                rows[key] = row
    return rows


def difference(a, b, path):
    if a is MISSING or b is MISSING:
        return None if a is b else path
    if isinstance(a, bool) or isinstance(b, bool):
        return None if type(a) is type(b) and a == b else path
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return None if math.isclose(a, b, rel_tol=0, abs_tol=1e-9) else path
    if isinstance(a, dict) and isinstance(b, dict):
        for key in dict.fromkeys([*a, *b]):
            diff = difference(a.get(key, MISSING), b.get(key, MISSING), f"{path}.{key}")
            if diff:
                return diff
        return None
    if isinstance(a, list) and isinstance(b, list):
        for i, (left, right) in enumerate(zip(a, b)):
            diff = difference(left, right, f"{path}[{i}]")
            if diff:
                return diff
        return None if len(a) == len(b) else f"{path}.length"
    return None if type(a) is type(b) and a == b else path


def compare(expected, actual):
    if "error" in expected or "error" in actual:
        return None if "error" in expected and "error" in actual else "error"
    a, b = expected["data"], actual["data"]
    for i, (left, right) in enumerate(zip(a["history"], b["history"]), 1):
        for key in STEP_FIELDS:
            diff = difference(left.get(key, MISSING), right.get(key, MISSING), f"手 {i}.{key}")
            if diff:
                return diff
        # The upstream exposes crossing consideration through the Japanese label.
        if "crossing" in right and right["crossing"] != left.get("name", "").endswith("（交差考慮）"):
            return f"手 {i}.crossing"
    if len(a["history"]) != len(b["history"]):
        return f"history.length ({len(a['history'])} != {len(b['history'])})"
    for key in SUMMARY_FIELDS:
        diff = difference(a.get(key, MISSING), b.get(key, MISSING), key)
        if diff:
            return diff
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("upstream", type=Path)
    parser.add_argument(
        "--numbered-from", type=Path,
        help="restrict comparison to numbered puzzles in this input TSV",
    )
    args = parser.parse_args()
    actual, expected = read_rows(args.trace), read_rows(args.upstream)
    keys = dict.fromkeys([*expected, *actual])
    if args.numbered_from is not None:
        keys = {}
        with args.numbered_from.open(encoding="utf-8") as source:
            for line in source:
                if line.strip():
                    key, _, url = line.rstrip("\n").split("\t", 2)
                    body = url.split()[0].rstrip("/").rsplit("/", 1)[-1]
                    if "." not in body:
                        keys[key] = None
    matched = mismatched = 0
    for key in keys:
        diff = "missing row" if key not in expected or key not in actual else compare(expected[key], actual[key])
        if diff:
            print(f"{key}\t不一致\t{diff}")
            mismatched += 1
        else:
            print(f"{key}\t一致")
            matched += 1
    print(f"合計 {matched + mismatched}　一致 {matched}　不一致 {mismatched}")
    return int(mismatched != 0)


if __name__ == "__main__":
    raise SystemExit(main())
