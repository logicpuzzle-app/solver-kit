#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    lits trace <一覧.tsv> > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl [--vectors] [--loo]

一覧は「番号 TAB 申告難易度(1〜5) TAB 盤面」。唯一解の盤面だけを並べておく。
手筋で解ききれなかった盤面（state が solved でないもの）も使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
材料は手詰まり、盤面・部屋の量、部分的な確定率、手筋・段階・読み巡数の手数から交差検証で選ぶ。
係数は 0 以上に制限する（難しい手が増えて評価が下がることがないように）。
下の区切りから順に見て、最初に通らなかった区切りの手前の星になる。
数の少ない側を重く見て当てはめる区切りがある（BALANCE）。
numpy と scipy が要る。
"""
import json
import math
import sys
import os
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "1")

import numpy as np
from scipy.optimize import minimize
from scipy.stats import spearmanr
from scipy.special import expit

NAMES = ("手詰まり", "ln(マス数)") + tuple(f"ln(1+段階{i})" for i in range(1, 8))
TECHNIQUES = ("room_full", "room_exact", "square", "room_common", "same_shape",
              "neighbour", "black_cut", "read_room", "read_square", "read_connect",
              "room_pair", "trial", "nested_trial", "reach", "room_partition",
              "short_read", "read_shape", "shape_exit", "square_pair")
# The summary arrays follow techniques(); the fit retains its original feature order.
RANK_ORDER = ("room_full", "room_exact", "square", "reach", "room_common",
              "same_shape", "neighbour", "black_cut", "shape_exit", "room_partition",
              "read_square", "read_connect", "read_room", "read_shape", "square_pair",
              "room_pair", "short_read", "trial", "nested_trial")
NAMES += ("ln(部屋数)", "ln(最大部屋)", "ln(平均部屋)", "段階1未確定率",
          "ln(4マス部屋数)", "ln(5～6マス部屋数)")
NAMES += tuple(f"ln(1+読み{i}巡)" for i in range(1, 4))
NAMES += tuple(f"ln(1+{name})" for name in TECHNIQUES)
BALANCE = (0.5, 0.3, 0.5, 0.5)
L2 = 0.3
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def features(record):
    summary = record["summary"]
    tiers = summary["tier_counts"]
    return [
        0.0 if record["state"] == "solved" else 1.0,
        math.log(summary["cells"]),
        *(math.log1p(t) for t in tiers),
        math.log(summary["rooms"]), math.log(summary["max_room"]),
        math.log(summary["mean_room"]), 1 - summary["tier1_cells"] / summary["cells"],
        math.log1p(summary["rooms4"]), math.log1p(summary["rooms5_6"]),
        *(math.log1p(t) for t in summary["read_rounds"]),
        *(math.log1p(summary["technique_counts"][RANK_ORDER.index(name)]) for name in TECHNIQUES),
    ]


def load(listing, trace):
    declared = {}
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) >= 3:
            declared[cells[0]] = int(cells[1])
    rows, grades = [], []
    for line in open(trace, encoding="utf-8"):
        record = json.loads(line)
        if record.get("id") not in declared or record.get("solutions") != "1" or "summary" not in record:
            continue
        rows.append(features(record))
        grades.append(declared[record["id"]])
    return np.array(rows), np.array(grades)


def fit_cut(x, passed, balance, initial=None):
    """1 つの区切りを当てはめ、もとの単位の係数と切片を返す。"""
    mean, spread = x.mean(0), x.std(0)
    spread[spread == 0] = 1
    z = (x - mean) / spread
    share = np.clip(passed.mean(), 1e-9, 1 - 1e-9)
    weight = np.where(passed == 1, (0.5 / share) ** balance, (0.5 / (1 - share)) ** balance)
    size = x.shape[1]

    def loss(p):
        score = z @ p[:size] + p[size]
        return (weight * (np.logaddexp(0, score) - passed * score)).sum() + L2 * (p[:size] ** 2).sum()

    def slope(p):
        score = z @ p[:size] + p[size]
        error = weight * (expit(score) - passed)
        return np.append(z.T @ error + 2 * L2 * p[:size], error.sum())

    bounds = [(0, None)] * size + [(None, None)]
    start = np.zeros(size + 1) if initial is None else np.append(initial[:-1] * spread, initial[-1] + initial[:-1] @ mean)
    p = minimize(loss, start, jac=slope, method="L-BFGS-B", bounds=bounds,
                 options={"ftol": 1e-10, "gtol": 1e-6}).x
    coefficients = p[:size] / spread
    return np.append(coefficients, p[size] - (coefficients * mean).sum())


def fit(x, grades, initial=None):
    return [fit_cut(x, (grades > index + 1).astype(float), BALANCE[index],
                    None if initial is None else initial[index]) for index in range(4)]


def shown(model, row):
    """表示の目盛り（★n が n.00〜n.99）。puzsq.rs と同じ計算。"""
    scores = [float(np.dot(cut[:-1], row) + cut[-1]) for cut in model]
    grade = 1
    for score in scores:
        if score <= 0:
            break
        grade += 1
    if grade == 1:
        part = 1 + scores[0] / SPAN
    elif grade == 5:
        part = scores[3] / SPAN
    else:
        above, below = scores[grade - 2], -scores[grade - 1]
        part = above / (above + below) if above + below > 0 else 0.0
    return grade + min(max(part, 0.0), 0.99)


def report(name, value, grades):
    if len(grades) == 0:
        return None
    grade = np.floor(value).astype(int)
    table = np.zeros((5, 5), int)
    for a, b in zip(grades, grade):
        table[a - 1, b - 1] += 1
    each = " ".join(f"★{i + 1} {table[i, i] / max(table[i].sum(), 1) * 100:.0f}%" for i in range(5))
    print(f"{name}: {len(grades)} 問  一致 {np.mean(grade == grades) * 100:.1f}%  "
          f"±1 以内 {np.mean(abs(grade - grades) <= 1) * 100:.1f}%  "
          f"2 以上のずれ {int(np.sum(abs(grade - grades) >= 2))}  順位相関 {spearmanr(value, grades)[0]:.3f}  [{each}]")
    return table


def main():
    global BALANCE
    x, grades = load(sys.argv[1], sys.argv[2])
    # Forward selection by deterministic stratified 5-fold ordinal performance.
    rng = np.random.default_rng(42)
    folds = np.zeros(len(grades), dtype=int)
    for grade in range(1, 6):
        idx = rng.permutation(np.flatnonzero(grades == grade))
        folds[idx] = np.arange(len(idx)) % 5
    incomplete = x[:, 0] == 1
    def cv(columns):
        result = np.zeros(len(grades))
        for fold in range(5):
            train = folds != fold
            model = fit(x[train][:, columns], grades[train])
            result[~train] = [shown(model, row) for row in x[~train][:, columns]]
        predicted = np.floor(result)
        exact = np.mean(predicted == grades)
        within = np.mean(abs(predicted - grades) <= 1)
        rank = spearmanr(result, grades)[0]
        macro = np.mean([np.mean(predicted[grades == g] == g) for g in np.unique(grades)])
        # Retain accuracy on the small group of unfinished puzzles as well.
        incomplete_score = 0.0
        if incomplete.any():
            incomplete_score = 0.05 * np.mean(abs(predicted[incomplete] - grades[incomplete]) <= 1) + 0.02 * np.mean(predicted[incomplete] == grades[incomplete])
        minor = np.mean([np.mean(predicted[grades == g] == g) for g in (2, 4)])
        return exact + 0.1 * within + 0.45 * np.nan_to_num(rank) + 0.2 * macro + 0.3 * minor + incomplete_score - 2 * max(0, 0.65 - exact)
    selected = []
    best = 0.0
    while len(selected) < min(14, len(NAMES)):
        candidates = [(cv(sorted(selected + [i])), i) for i in range(len(NAMES)) if i not in selected]
        score, index = max(candidates)
        print("CV", [(NAMES[i], round(float(v), 4)) for v, i in candidates], flush=True)
        if score <= best:
            break
        selected = sorted(selected + [index])
        best = score
    for index in (1, 2, 0, 3):
        original = BALANCE
        scores = []
        for weight in (0.0, 0.2, 0.4, 0.6, 0.8, 1.0):
            BALANCE = tuple(weight if i == index else b for i, b in enumerate(original))
            scores.append((cv(selected), weight))
        _, weight = max(scores)
        BALANCE = tuple(weight if i == index else b for i, b in enumerate(original))
    print("balance", BALANCE, flush=True)
    print("selected", selected, [NAMES[i] for i in selected], "CV", cv(selected), flush=True)
    stuck = x[:, 0] == 1
    x = x[:, selected]
    model = fit(x, grades)
    for index, cut in enumerate(model):
        terms = ", ".join(f"{name} {value:.4f}" for name, value in zip([NAMES[i] for i in selected], cut))
        print(f"★{index + 1}|{index + 2}: {terms}, 切片 {cut[-1]:.4f}")
        print("coefficients", list(map(float, cut)), flush=True)

    if "--model" in sys.argv:
        path = sys.argv[sys.argv.index("--model") + 1]
        with open(path, "w") as f:
            json.dump({"features": selected, "cuts": [list(map(float, cut)) for cut in model],
                       "balance": BALANCE}, f)
    if "--vectors" in sys.argv:
        for row in x[::60]:
            print(list(row), shown(model, row))
    table = report("全問で当てはめ", np.array([shown(model, row) for row in x]), grades)
    print("申告（行）× 推定（列）:")
    for index, counts in enumerate(table):
        print(f"  ★{index + 1}: " + " ".join(f"{count:4d}" for count in counts))

    if "--loo" in sys.argv:
        everything = np.arange(len(grades))
        held = []
        for index in everything:
            rest = np.delete(everything, index)
            held.append(shown(fit(x[rest], grades[rest], model), x[index]))
            if index % 250 == 0:
                print("LOO", index, flush=True)
        held = np.array(held)
        print(report("1 問ずつ抜いて当てはめ", held, grades))
        report("  うち手筋で完解", held[~stuck], grades[~stuck])
        report("  うち解ききれなかった盤面", held[stuck], grades[stuck])


if __name__ == "__main__":
    main()
