#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    starbattle trace <一覧.tsv> --work 5000 > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl [--vectors] [--loo]

一覧は「番号 TAB 申告難易度(1〜5) TAB 盤面」。完解した盤面だけを使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
材料は ln(手数) と ln(1 + 手筋の点の合計 / 100) の 2 つ（trace の summary.steps と summary.points）。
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

BALANCE = (0.5, 0.0, 0.3, 0.5)
L2 = 0.3
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def features(summary):
    return [math.log(max(summary["steps"], 1)), math.log1p(summary["points"] / 100)]


def load(listing, trace):
    declared = {}
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) >= 3:
            declared[cells[0]] = int(cells[1])
    rows, grades = [], []
    for line in open(trace, encoding="utf-8"):
        record = json.loads(line)
        if record.get("state") != "solved":
            continue
        rows.append(features(record["summary"]))
        grades.append(declared[record["id"]])
    return np.array(rows), np.array(grades)


def fit_cut(x, passed, balance):
    """1 つの区切りを当てはめ、もとの単位の係数と切片を返す。"""
    mean, spread = x.mean(0), x.std(0)
    z = (x - mean) / spread
    share = passed.mean()
    weight = np.where(passed == 1, (0.5 / share) ** balance, (0.5 / (1 - share)) ** balance)
    size = x.shape[1]

    def loss(p):
        score = z @ p[:size] + p[size]
        return (weight * (np.logaddexp(0, score) - passed * score)).sum() + L2 * (p[:size] ** 2).sum()

    p = minimize(loss, np.zeros(size + 1), method="BFGS").x
    coefficients = p[:size] / spread
    return np.append(coefficients, p[size] - (coefficients * mean).sum())


def fit(x, grades):
    return [fit_cut(x, (grades > index + 1).astype(float), BALANCE[index]) for index in range(4)]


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
    x, grades = load(sys.argv[1], sys.argv[2])
    model = fit(x, grades)
    for index, cut in enumerate(model):
        print(f"★{index + 1}|{index + 2}: ln(手数) {cut[0]:.4f}, ln(1+点/100) {cut[1]:.4f}, 切片 {cut[2]:.4f}")

    if "--vectors" in sys.argv:
        for row in x[::14]:
            print(f"([{row[0]:.6f}, {row[1]:.6f}], {shown(model, row):.4f}),")

    table = report("全問で当てはめ", np.array([shown(model, row) for row in x]), grades)
    print("申告（行）× 推定（列）:")
    for index, counts in enumerate(table):
        print(f"  ★{index + 1}: " + " ".join(f"{count:4d}" for count in counts))

    if "--loo" in sys.argv:
        everything = np.arange(len(grades))
        held = []
        for index in everything:
            rest = np.delete(everything, index)
            held.append(shown(fit(x[rest], grades[rest]), x[index]))
        report("1 問ずつ抜いて当てはめ", np.array(held), grades)


if __name__ == "__main__":
    main()
