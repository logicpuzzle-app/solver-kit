#!/usr/bin/env python3
"""Compare complete Hashi traces with the upstream rating summary."""

import argparse
import gzip
import json
import math
from pathlib import Path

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


def difference(expected, actual, path, skip):
    if expected is MISSING or actual is MISSING:
        return None if expected is actual else (path, expected, actual)
    if isinstance(expected, bool) or isinstance(actual, bool):
        equal = type(expected) is type(actual) and expected == actual
    elif isinstance(expected, (int, float)) and isinstance(actual, (int, float)):
        equal = math.isclose(expected, actual, rel_tol=0, abs_tol=1e-9)
    elif isinstance(expected, dict) and isinstance(actual, dict):
        for key in dict.fromkeys([*expected, *actual]):
            if key in skip:
                continue
            diff = difference(expected.get(key, MISSING), actual.get(key, MISSING),
                              f"{path}.{key}", skip)
            if diff:
                return diff
        return None
    elif isinstance(expected, list) and isinstance(actual, list):
        if len(expected) != len(actual):
            return (f"{path}.length", len(expected), len(actual))
        for i, (left, right) in enumerate(zip(expected, actual)):
            diff = difference(left, right, f"{path}[{i}]", skip)
            if diff:
                return diff
        return None
    else:
        equal = type(expected) is type(actual) and expected == actual
    return None if equal else (path, expected, actual)


def compare(expected, actual, skip):
    if "error" in expected or "error" in actual:
        if "error" in expected and "error" in actual:
            return None
        return ("error", expected.get("error", MISSING), actual.get("error", MISSING))
    return difference(expected.get("data", MISSING), actual.get("data", MISSING),
                      "data", skip)


def display(value):
    return "<missing>" if value is MISSING else json.dumps(value, ensure_ascii=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("--skip", default="", help="comma-separated field names to ignore recursively")
    parser.add_argument("--allow-timeout", action="store_true", help="exclude upstream timeout rows")
    args = parser.parse_args()
    skip = set(filter(None, args.skip.split(",")))
    actual, expected = read_rows(args.trace), read_rows(args.upstream)
    matched = mismatched = excluded = 0
    for key in dict.fromkeys([*expected, *actual]):
        if args.allow_timeout and expected.get(key, {}).get("error") == "timeout":
            print(f"{key}\t対象外\ttimeout")
            excluded += 1
            continue
        if key not in expected or key not in actual:
            diff = ("row", expected.get(key, MISSING), actual.get(key, MISSING))
        else:
            diff = compare(expected[key], actual[key], skip)
        if diff:
            path, left, right = diff
            print(f"{key}\t不一致\t{path}\t移植元 {display(left)}\tRust {display(right)}")
            mismatched += 1
        else:
            print(f"{key}\t一致")
            matched += 1
    print(f"合計 {matched + mismatched}　一致 {matched}　不一致 {mismatched}　対象外 {excluded}")
    return int(mismatched != 0)


if __name__ == "__main__":
    raise SystemExit(main())
