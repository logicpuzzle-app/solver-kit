#!/usr/bin/env python3
"""Compare rate JSONL to a saved reference and optional scikit-learn output."""
import argparse
from collections import Counter
from contextlib import contextmanager
import gzip
import json
from pathlib import Path

from rating_features import FEATURE_COUNT, NAMED_LEVEL_NAMES, NAMED_TECHNIQUES, move_features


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


SMALL_BOARD_CELLS = 9


def small_board_difficulty(clamped, cells):
    """rating.rs の small_board_difficulty と同じ計算。"""
    if cells >= SMALL_BOARD_CELLS:
        return clamped
    return 0.50 + (clamped - 0.50) * (max(cells - 1, 0) / (SMALL_BOARD_CELLS - 1))


def cells_of(row):
    cols, rows = row['solve']['board'][:2]
    return cols * rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('actual', type=Path, help='rate --tsv output whose id matches the reference row id')
    parser.add_argument('reference', type=Path, help='reference JSONL.GZ (id, difficulty, rating, max_level, top)')
    parser.add_argument('--python', type=Path, help='v10-python.npz from train_rating.py; requires --features')
    parser.add_argument('--anchors', type=Path, help='候補の rate --features JSONL または JSONL.GZ')
    parser.add_argument('--trace', type=Path,
                        help='手筋のレベルと HQ の回数を照合する手順の JSONL または JSONL.GZ (id, moves)')
    parser.add_argument('--retrained', action='store_true',
                        help='学習し直したあと。基準の difficulty とは比べず、--python の予測とだけ比べる')
    args = parser.parse_args()

    fields = ('max_level', 'top') if args.retrained else ('difficulty', 'rating', 'max_level', 'top')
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

    if args.trace:
        with records(args.trace) as trace:
            traces = by_id(trace)
        if rows.keys() != traces.keys():
            raise SystemExit('Different IDs in the rate output and traces')
        level_mismatches = Counter(dict.fromkeys((*NAMED_LEVEL_NAMES, 'n_HQ'), 0))
        for row_id, row in rows.items():
            if len(row['features']) != FEATURE_COUNT:
                raise SystemExit(f'Expected {FEATURE_COUNT} features per board')
            counted = move_features(m for m in traces[row_id]['moves']
                                    if m['stage'] in NAMED_TECHNIQUES or m['stage'].startswith('HQ'))
            for name, value in zip((*NAMED_LEVEL_NAMES, 'n_HQ'), row['features'][-3:]):
                level_mismatches[name] += value != counted.get(name, 0)
        result['named_level_mismatches'] = level_mismatches
        passed &= not any(level_mismatches.values())

    if args.python:
        import numpy as np
        with np.load(args.python) as python:
            ids = python['ids'].tolist()
            if len(ids) != len(rows) or set(ids) != rows.keys():
                raise SystemExit('Different IDs in the rate output and the training matrix')
            ordered = [rows[row_id] for row_id in ids]
            features = np.asarray([row['features'] for row in ordered])
            if features.shape != (len(rows), FEATURE_COUNT) or python['x'].shape != features.shape:
                raise SystemExit(f'Expected {FEATURE_COUNT} features per board')
            predictions = np.asarray([row['prediction'] for row in ordered])
            result['feature_max_error'] = float(abs(features - python['x']).max())
            expected = python['pred']
            result['prediction_max_error'] = float(abs(predictions - expected).max())
            clamped = expected.clip(0.50, 5.49)
            result['difficulty_raw_max_error'] = float(abs(
                np.asarray([row['difficulty_raw'] for row in ordered])
                - np.asarray([small_board_difficulty(float(value), cells_of(row))
                              for value, row in zip(clamped, ordered)])
            ).max())
        passed &= all(result[key] == 0 for key in (
            'feature_max_error', 'prediction_max_error', 'difficulty_raw_max_error'
        ))

    if args.anchors:
        from train_rating import anchor_rows

        anchor_ids, anchor_x = anchor_rows(args.anchors)
        with records(args.anchors) as actual:
            anchors = by_id(actual)
        result['anchors'] = len(anchor_ids)
        result['anchors_off_floor'] = sum(anchors[row_id]['rating'] != 1.00 for row_id in anchor_ids)
        result['anchors_with_named_levels'] = sum(any(row[-3:]) for row in anchor_x)
        passed &= result['anchors_off_floor'] == result['anchors_with_named_levels'] == 0
        if args.python:
            with np.load(args.python) as python:
                if anchor_ids != python['anchor_ids'].tolist():
                    raise SystemExit('Different IDs in the anchor matrices')
                result['anchor_feature_max_error'] = float(abs(anchor_x - python['anchor_x']).max())
                result['anchor_prediction_max_error'] = float(abs(
                    np.asarray([anchors[row_id]['prediction'] for row_id in anchor_ids]) -
                    python['anchor_pred']
                ).max())
            passed &= result['anchor_feature_max_error'] == result['anchor_prediction_max_error'] == 0

    print(json.dumps(result, ensure_ascii=False))
    return 0 if passed else 1


if __name__ == '__main__':
    raise SystemExit(main())
