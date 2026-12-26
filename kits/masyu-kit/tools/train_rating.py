#!/usr/bin/env python3
"""難易度モデル(`rust/src/rating.rs`)の木を作る。

  python3 tools/train_rating.py features --output <特徴.jsonl> [--jobs 8] [--timeout 150]
  python3 tools/train_rating.py fit --features <特徴.jsonl> --target <補正申告.tsv> [--export]

features は testdata/corpus.tsv の全問に `masyu features` をかける(先に
`cargo build --release --manifest-path rust/Cargo.toml`)。

fit は 5 分割の検証を出し、--export を付けると全問で学習した木を
rust/src/rating/trees.bin と schema.rs に書き出す。

学習の目標は補正した申告 ★(列 id・corrected)。この表はリポジトリの外に置く。
--target を省くと corpus.tsv の申告 ★ をそのまま目標にする。
"""
import argparse
import csv
import json
import struct
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
BIN = HERE / 'rust/target/release/masyu'
CORPUS = HERE / 'testdata/corpus.tsv'
MODEL = HERE / 'rust/src/rating'
FEATURE_COUNT = 104
# 増えたら ★ が下がることはない、と縛る特徴(難しい手の数・読みの深さ・残り)。
MONOTONE = set("""
s_level s_trial s_nested s_pure_unknown s_shallow_unknown
s_reason4 s_reason5 s_reason6 s_reason7 s_reason8 s_reason9 s_reason10 s_reason11 s_reason12
h_n_conn h_n_cut h_n_region h_n_passage h_n_pinch h_n_inout h_n_rpearl h_n_redge h_n_wpearl h_n_wedge
h_sl_sum h_sl_max h_sl_ge20 h_sl_sumsqrt
r_n r_max r_sum r_sumsqrt r_ge2 r_ge3 r_ge5 r_cost r_costmax r_w1 r_hard_w
w_n w_max w_sum w_ge3 w_cost
h_hard h_peak h_peak2 h_peak3 h_stop_left h_out_of_budget
""".split())
PARAMS = dict(max_iter=300, learning_rate=0.05, max_leaf_nodes=15, min_samples_leaf=20,
              l2_regularization=1.0, random_state=0)


def corpus():
    with open(CORPUS, encoding='utf-8') as source:
        return [line.rstrip('\n').split('\t') for line in source if line.strip()]


def cmd_features(args):
    def run(row):
        pid, star, url = row
        try:
            done = subprocess.run([str(BIN), 'features', url], capture_output=True, text=True,
                                  timeout=args.timeout)
            out = json.loads(done.stdout)
        except subprocess.TimeoutExpired:
            out = dict(status='Timeout')
        except json.JSONDecodeError:
            out = dict(status='Error')
        out['id'] = pid
        out['declared'] = int(star)
        return out

    counts = {}
    with ThreadPoolExecutor(args.jobs) as pool, open(args.output, 'w', encoding='utf-8') as sink:
        for out in pool.map(run, corpus()):
            counts[out['status']] = counts.get(out['status'], 0) + 1
            sink.write(json.dumps(out, ensure_ascii=False) + '\n')
    print(json.dumps(counts, ensure_ascii=False))


def load(features_path, target_path):
    import numpy as np
    rows = [json.loads(line) for line in open(features_path, encoding='utf-8') if line.strip()]
    rows = [r for r in rows if r['status'] == 'Completed']
    if any(len(r['features']) != FEATURE_COUNT for r in rows):
        raise ValueError(f'Expected {FEATURE_COUNT} features per board')
    target = None
    if target_path:
        with open(target_path, encoding='utf-8', newline='') as source:
            table = list(csv.DictReader(source, delimiter='\t'))
        if 'kind' in table[0]:
            table = [r for r in table if r['kind'] == '2']
        target = {r['id']: float(r['corrected']) for r in table}
        rows = [r for r in rows if r['id'] in target]
    rows.sort(key=lambda r: r['id'])
    x = np.array([r['features'] for r in rows], dtype=float)
    declared = np.array([r['declared'] for r in rows])
    y = np.array([target[r['id']] for r in rows]) if target else declared.astype(float)
    if not (np.isfinite(x).all() and np.isfinite(y).all()):
        raise ValueError('Expected finite features and targets')
    return rows, x, y, declared


def feature_names():
    names = subprocess.run([str(BIN), 'feature-names'], capture_output=True, text=True,
                           check=True).stdout.split()
    if len(names) != FEATURE_COUNT or not MONOTONE <= set(names):
        raise ValueError('Feature names do not match the binary')
    return names


def fit(x, y, mono):
    from sklearn.ensemble import HistGradientBoostingRegressor
    return HistGradientBoostingRegressor(**PARAMS, monotonic_cst=mono).fit(x, y)


def report(pred, y, declared):
    import numpy as np
    from scipy.stats import spearmanr
    band = np.clip(np.rint(pred), 1, 5).astype(int)
    return dict(
        rows=int(len(y)),
        exact=round(100 * float((band == declared).mean()), 2),
        within1=round(100 * float((abs(band - declared) <= 1).mean()), 2),
        spearman_declared=round(float(spearmanr(pred, declared).correlation), 4),
        spearman_target=round(float(spearmanr(pred, y).correlation), 4),
        mae_target=round(float(abs(pred - y).mean()), 4),
        confusion=[[int(((declared == s) & (band == b)).sum()) for b in range(1, 6)] for s in range(1, 6)],
    )


def export(model, output):
    if model.do_early_stopping_ or model.n_iter_ != PARAMS['max_iter']:
        raise ValueError('Unexpected early stopping')
    roots, nodes = [], bytearray()
    # 1 節 20 バイト: f64 のしきい(葉なら値)と i32 が 3 つ(特徴の番号、左、右)。
    # 葉は特徴の番号が -1。子は節の通し番号。最後の f64 は最初の予想値。
    for stage in model._predictors:
        predictor, = stage
        offset = len(nodes) // 20
        roots.append(offset)
        for node in predictor.nodes:
            if node['is_categorical']:
                raise ValueError('Unexpected categorical split')
            if node['is_leaf']:
                nodes.extend(struct.pack('<diii', node['value'], -1, 0, 0))
            else:
                nodes.extend(struct.pack('<diii', node['num_threshold'], node['feature_idx'],
                                         offset + node['left'], offset + node['right']))
    output.mkdir(parents=True, exist_ok=True)
    (output / 'trees.bin').write_bytes(nodes + struct.pack('<d', model._baseline_prediction[0, 0]))
    (output / 'schema.rs').write_text(
        '// Generated by tools/train_rating.py.\n'
        f'pub(super) const ROOTS: [usize; {len(roots)}] = {roots!r};\n', encoding='utf-8')
    return len(roots), len(nodes) // 20


def cmd_fit(args):
    import numpy as np
    import sklearn
    from sklearn.model_selection import KFold
    rows, x, y, declared = load(args.features, args.target)
    mono = [int(name in MONOTONE) for name in feature_names()]
    outer = np.zeros(len(y))
    for seed in range(args.repeats):
        for train, test in KFold(5, shuffle=True, random_state=seed).split(x):
            outer[test] += fit(x[train], y[train], mono).predict(x[test])
    outer /= args.repeats
    summary = dict(sklearn=sklearn.__version__, monotone=sum(mono), cv=report(outer, y, declared))
    model = fit(x, y, mono)
    inner = model.predict(x)
    summary['fit'] = report(inner, y, declared)
    if args.export:
        trees, nodes = export(model, MODEL)
        summary['export'] = dict(trees=trees, nodes=nodes)
    if args.predictions:
        with open(args.predictions, 'w', encoding='utf-8') as sink:
            for row, o, i in zip(rows, outer, inner):
                sink.write(f"{row['id']}\t{o:.6f}\t{i:.6f}\n")
    print(json.dumps(summary, ensure_ascii=False, indent=1))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    one = sub.add_parser('features')
    one.add_argument('--output', type=Path, required=True)
    one.add_argument('--jobs', type=int, default=8)
    one.add_argument('--timeout', type=float, default=150)
    one.set_defaults(run=cmd_features)
    two = sub.add_parser('fit')
    two.add_argument('--features', type=Path, required=True)
    two.add_argument('--target', type=Path, help='リポジトリの外の補正申告 TSV(id・corrected)')
    two.add_argument('--repeats', type=int, default=3)
    two.add_argument('--export', action='store_true')
    two.add_argument('--predictions', type=Path, help='検証の外側の予想と、全問で学習した予想を書く')
    two.set_defaults(run=cmd_fit)
    args = parser.parse_args()
    args.run(args)


if __name__ == '__main__':
    main()
