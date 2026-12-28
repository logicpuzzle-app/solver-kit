#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    shakashaka trace <一覧.tsv> --count > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl [--loo]

一覧は「番号 TAB 申告難易度(1〜5) TAB 盤面」。唯一解の盤面だけを並べておく。
手筋で解ききれなかった盤面（state が solved でないもの）も使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
材料は盤面の大きさ、手詰まり、段階と読みの巡数、探索量、最初に決まる割合など。
5 分割の交差検証で材料を前進選択する。
係数は 0 以上に制限する（難しい手が増えて評価が下がることがないように）。
下の区切りから順に見て、最初に通らなかった区切りの手前の星になる。
数の少ない側を重く見て当てはめる区切りがある（BALANCE）。
numpy と scipy が要る。
"""
import json
import math
import sys

import numpy as np
from scipy.optimize import minimize
from scipy.stats import spearmanr
from measure import TECHNIQUES

NAMES = ("手詰まり", "ln(マス数)") + tuple(f"ln(1+段階{i})" for i in range(1, 8))
NAMES += ("最高段階", "ln(1+探索量)", "ln(1+段階4以上の手数)")
NAMES += tuple(f"ln(1+読み{i}巡)" for i in range(1, 4)) + ("段階1で未確定の割合", "定石使用")
NAMES += tuple(f"ln(1+段階{tier}{kind})" for tier in (3, 4) for kind in ("定石", "一般"))
SHAPE_GROUPS = (("wall_clue", "l_corner"), ("clue_corner", "one_corner"), ("black_sandwich", "gap_triangles", "one_knight", "four_knight"), ("corner_read",))
NAMES += ("ln(1+段階2斜め)", "ln(1+段階2黒マスの角)", "ln(1+段階2長方形)")
SHAPE_GROUPS += (("zero_diagonal", "clue_diagonal", "black_diagonal"), ("wall_black", "black_corner"), ("rectangle", "white_chain", "white_divide"))
BALANCE = (0.5, 0.0, 0.0, 0.5)
L2 = 0.3
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def features(record):
    summary = record["summary"]
    tiers = summary["tier_counts"]
    return [float(record["state"] != "solved"), math.log(summary["cells"])] + [
        math.log1p(count) for count in tiers
    ] + [
        summary["tier"], math.log1p(summary["work"]), math.log1p(sum(tiers[3:])),
    ] + [
        math.log1p(count) for count in summary["read_round_counts"]
    ] + [
        1 - summary["initial_tier1"] / max(1, summary["white"]),
        float(tiers[2] > 0),
    ] + [math.log1p(sum(summary["technique_counts"][TECHNIQUES.index(id)] for id in group)) for group in SHAPE_GROUPS]



def load(listing, trace):
    declared = {}
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) >= 3:
            declared[cells[0]] = int(cells[1])
    rows, grades = [], []
    for line in open(trace, encoding="utf-8"):
        record = json.loads(line)
        if record.get("id") not in declared or "summary" not in record or record.get("solutions") != "1":
            continue
        rows.append(features(record))
        grades.append(declared[record["id"]])
    return np.array(rows), np.array(grades)


def fit_cut(x, passed, balance):
    """1 つの区切りを当てはめ、もとの単位の係数と切片を返す。"""
    mean, spread = x.mean(0), x.std(0)
    spread[spread == 0] = 1
    z = (x - mean) / spread
    share = passed.mean()
    weight = np.where(passed == 1, (0.5 / share) ** balance, (0.5 / (1 - share)) ** balance)
    size = x.shape[1]

    def loss(p):
        score = z @ p[:size] + p[size]
        return (weight * (np.logaddexp(0, score) - passed * score)).sum() + L2 * (p[:size] ** 2).sum()

    def slope(p):
        score = z @ p[:size] + p[size]
        error = weight * (1 / (1 + np.exp(-score)) - passed)
        return np.append(z.T @ error + 2 * L2 * p[:size], error.sum())

    bounds = [(0, None)] * size + [(None, None)]
    p = minimize(loss, np.zeros(size + 1), jac=slope, method="L-BFGS-B", bounds=bounds).x
    coefficients = p[:size] / spread
    return np.append(coefficients, p[size] - (coefficients * mean).sum())


def fit(x, grades, balance=BALANCE):
    return [fit_cut(x, (grades > index + 1).astype(float), balance[index]) for index in range(4)]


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


def choose_features(x, grades):
    folds = np.random.default_rng(42).permutation(len(grades)) % 5
    def score(columns):
        predictions = np.zeros(len(grades))
        for fold in range(5):
            train = folds != fold
            model = fit(x[train][:, columns], grades[train])
            predictions[~train] = [shown(model, row) for row in x[~train][:, columns]]
        return np.mean(np.floor(predictions) == grades)
    chosen = [1]
    best = score(chosen)
    while True:
        options = [(score(chosen + [i]), i) for i in range(x.shape[1]) if i not in chosen]
        if not options:
            break
        value, i = max(options)
        if value <= best + 0.0005:
            break
        chosen.append(i)
        best = value
    print("採用:", [NAMES[i] for i in chosen], f"5-fold 一致 {best:.3%}")
    print("不採用:", [name for i, name in enumerate(NAMES) if i not in chosen])
    return chosen


def choose_balances(x, grades):
    """Tune class weighting using the same deterministic five folds."""
    folds = np.random.default_rng(42).permutation(len(grades)) % 5
    weights = list(BALANCE)
    def score(values, rare_grade=False):
        predictions = np.zeros(len(grades))
        for fold in range(5):
            train = folds != fold
            model = fit(x[train], grades[train], values)
            predictions[~train] = [shown(model, row) for row in x[~train]]
        exact = np.mean(np.floor(predictions) == grades)
        # The very small grade-5 class otherwise gets no predictions.
        return exact + 0.025 * np.mean(np.floor(predictions[grades == 1]) == 1) + (0.02 * np.mean(np.floor(predictions[grades == 5]) == 5) if rare_grade else 0)
    for cut in range(4):
        options = []
        for weight in (0, .25, .5, .75, 1):
            candidate = weights.copy()
            candidate[cut] = weight
            options.append((score(candidate, cut == 3), -abs(weight - weights[cut]), weight))
        weights[cut] = max(options)[2]
    print("BALANCE:", weights, f"5-fold 一致 {score(weights):.3%}")
    return weights


def main():
    x, grades = load(sys.argv[1], sys.argv[2])
    stuck = x[:, 0] == 1
    cols = choose_features(x, grades)
    x = x[:, cols]
    weights = choose_balances(x, grades)
    model = fit(x, grades, weights)
    for index, cut in enumerate(model):
        terms = ", ".join(f"{name} {value:.4f}" for name, value in zip((NAMES[i] for i in cols), cut))
        print(f"★{index + 1}|{index + 2}: {terms}, 切片 {cut[-1]:.4f}")

    print("Rust CUTS (全材料の順、最後が切片):")
    for cut in model:
        full = np.zeros(len(NAMES)+1)
        full[cols] = cut[:-1]
        full[-1] = cut[-1]
        print("["+", ".join(f"{v:.10f}" for v in full)+"],")

    table = report("全問で当てはめ", np.array([shown(model, row) for row in x]), grades)
    print("申告（行）× 推定（列）:")
    for index, counts in enumerate(table):
        print(f"  ★{index + 1}: " + " ".join(f"{count:4d}" for count in counts))

    if "--loo" in sys.argv:
        everything = np.arange(len(grades))
        held = []
        for index in everything:
            rest = np.delete(everything, index)
            held.append(shown(fit(x[rest], grades[rest], weights), x[index]))
        held = np.array(held)
        report("1 問ずつ抜いて当てはめ", held, grades)
        report("  うち手筋で完解", held[~stuck], grades[~stuck])
        report("  うち解ききれなかった盤面", held[stuck], grades[stuck])


if __name__ == "__main__":
    main()
