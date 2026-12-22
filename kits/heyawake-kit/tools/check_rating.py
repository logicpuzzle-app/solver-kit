#!/usr/bin/env python3
"""Compare rate JSONL to the U16 reference and optional scikit-learn output."""
import argparse
from collections import Counter
from contextlib import contextmanager
import gzip
import json
from pathlib import Path


@contextmanager
def records(path):
    reader = gzip.open if path.suffix == '.gz' else open
    with reader(path, 'rt', encoding='utf-8') as source:
        yield map(json.loads, source)


def by_id(rows):
    indexed = {}
    for row in rows:
        row_id = str(row['id'])
        if row_id in indexed:
            raise SystemExit('Duplicate corpus row')
        indexed[row_id] = row
    return indexed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('actual', type=Path, help='rate --tsv with id set to the U16 row id')
    parser.add_argument('reference', type=Path, help='U16 corpus JSONL.GZ')
    parser.add_argument('--python', type=Path, help='u16-python.npz from train_rating.py; requires --features')
    args = parser.parse_args()

    fields = ('difficulty', 'max_level', 'top')
    mismatches = Counter(dict.fromkeys(fields, 0))
    with records(args.actual) as actual, records(args.reference) as reference:
        rows = by_id(actual)
        expected = by_id(reference)
    if rows.keys() != expected.keys() or len(expected) != 7357:
        raise SystemExit('Expected the same 7,357 corpus rows')

    for row_id, row in rows.items():
        for field in fields:
            mismatches[field] += row[field] != expected[row_id][field]
    result = dict(rows=len(rows), mismatches=mismatches)
    passed = not any(mismatches.values())

    if args.python:
        import numpy as np
        with np.load(args.python) as python:
            ordered = [rows[str(row_id)] for row_id in python['ids']]
            features = np.asarray([row['features'] for row in ordered])
            predictions = np.asarray([row['prediction'] for row in ordered])
            result['feature_max_error'] = float(abs(features - python['x']).max())
            expected = python['pred']
            result['prediction_max_error'] = float(abs(predictions - expected).max())
            result['difficulty_raw_max_error'] = float(abs(
                np.asarray([row['difficulty_raw'] for row in ordered]) - expected.clip(0.50, 5.49)
            ).max())
        passed &= all(result[key] == 0 for key in (
            'feature_max_error', 'prediction_max_error', 'difficulty_raw_max_error'
        ))

    print(json.dumps(result, ensure_ascii=False))
    return 0 if passed else 1


if __name__ == '__main__':
    raise SystemExit(main())
