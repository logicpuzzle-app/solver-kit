#!/usr/bin/env python3
"""Compare Star Battle JSONL traces against a saved reference (plain or gzip)."""
import argparse
import gzip
import json


def read_rows(path):
    opener = gzip.open if path.endswith(".gz") else open
    rows = {}
    with opener(path, "rt", encoding="utf-8") as source:
        for line in source:
            if line.strip():
                row = json.loads(line)
                key = row["id"]
                if key in rows:
                    raise ValueError(f"duplicate id {key}")
                rows[key] = row
    return rows


def same(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return a == b


def compare(expected, actual):
    if "error" in actual:
        return "error"
    for i, (left, right) in enumerate(zip(expected["steps"], actual["steps"]), 1):
        if not same(left, right):
            return f"step {i}"
    if len(expected["steps"]) != len(actual["steps"]):
        return f"step {min(len(expected['steps']), len(actual['steps'])) + 1} (missing or extra)"
    for field in ("id", "open", "stars"):
        if not same(expected[field], actual[field]):
            return field
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace")
    parser.add_argument("reference")
    parser.add_argument("--strict", action="store_true",
                        help="also flag rows absent from the reference")
    args = parser.parse_args()
    actual, expected = read_rows(args.trace), read_rows(args.reference)
    keys = dict.fromkeys([*expected, *actual]) if args.strict else expected
    mismatches = 0
    for key in keys:
        diff = "missing or extra row" if key not in expected or key not in actual else compare(expected[key], actual[key])
        if diff:
            print(f"{key}\t{diff}")
            mismatches += 1
    print(f"total {len(keys)} matched {len(keys) - mismatches} mismatched {mismatches}")
    if not args.strict:
        print(f"outside reference: {len(actual.keys() - expected.keys())}")
    return int(mismatches != 0)


if __name__ == "__main__":
    raise SystemExit(main())
