#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    nurimisaki trace <一覧.tsv> > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl [--vectors] [--loo]

局所の手筋を入れた手順（`trace --patterns`）に当てはめるときは `--patterns` を付ける:
    nurimisaki trace <一覧.tsv> --patterns > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl --patterns [--vectors] [--loo]

一覧は「番号 TAB 申告難易度(1〜5) TAB 盤面」。唯一解の盤面だけを並べておく。
手筋で解ききれなかった盤面（state が solved でないもの）も使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
材料は 7 つ: 手筋で解ききれなかったか（0／1）、ln(マス数)、
ln(1 + 段階 3 の手数)、ln(1 + 段階 4 の手数)、ln(1 + 段階 5 の手数)、ln(1 + 段階 6 の手数)、
ln(1 + 段階 7 の手数)。
`--patterns` では、局所の手筋の手数を 4 組に分けて足す（全部で 11）:
ln(1 + 段階 1 の局所の手筋)、ln(1 + 数字の配置)、ln(1 + ③の手筋)、ln(1 + 角の岬の配置)。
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

NAMES = ("手詰まり", "ln(マス数)", "ln(1+段階3)", "ln(1+段階4)", "ln(1+段階5)", "ln(1+段階6)", "ln(1+段階7)")
# 局所の手筋の 4 組。数は `patterns::techniques()` の並びでの位置（`summary.technique_counts` の添字）。
PATTERN_GROUPS = (
    ("ln(1+段階1の局所)", (22, 23, 24, 25)),  # hole_two, white_bend, double_hit, unavoidable_hit
    ("ln(1+数字の配置)", (26, 27)),  # number_wall, number_diagonal
    ("ln(1+③の手筋)", (28, 29, 30)),  # three_turn, three_square, three_partial
    ("ln(1+角の岬)", (31, 32, 33, 34, 35, 36)),  # corner_capes … corner_diagonal
)
PATTERNS = "--patterns" in sys.argv
if PATTERNS:
    NAMES += tuple(name for name, _ in PATTERN_GROUPS)
BALANCE = (0.5, 0.0, 0.3, 0.5)
L2 = 0.3
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def features(record):
    summary = record["summary"]
    tiers = summary["tier_counts"]
    row = [
        0.0 if record["state"] == "solved" else 1.0,
        math.log(summary["cells"]),
        math.log1p(tiers[2]),
        math.log1p(tiers[3]),
        math.log1p(tiers[4]),
        math.log1p(tiers[5]),
        math.log1p(tiers[6]),
    ]
    if PATTERNS:
        counts = summary["technique_counts"]
        if len(counts) != 37:
            sys.exit("--patterns には `trace --patterns` の出力を渡す（technique_counts が 37 個）")
        row += [math.log1p(sum(counts[i] for i in slots)) for _, slots in PATTERN_GROUPS]
    return row


def load(listing, trace):
    declared = {}
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) >= 3:
            declared[cells[0]] = int(cells[1])
    rows, grades = [], []
    for line in open(trace, encoding="utf-8"):
        record = json.loads(line)
        if record.get("id") not in declared or "summary" not in record:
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
    x, grades = load(sys.argv[1], sys.argv[2])
    model = fit(x, grades)
    for index, cut in enumerate(model):
        terms = ", ".join(f"{name} {value:.4f}" for name, value in zip(NAMES, cut))
        print(f"★{index + 1}|{index + 2}: {terms}, 切片 {cut[-1]:.4f}")

    if "--vectors" in sys.argv:
        # puzsq.rs のテストに貼る形（解ききれなかったか、マス数、段階 3〜7 の手数、値）。
        # --patterns では、段階 3〜7 の手数のあとに局所の手筋の 4 組の手数が続く。
        for row in x[::60]:
            counts = ", ".join(str(round(math.expm1(value))) for value in row[2:7])
            extra = ", ".join(str(round(math.expm1(value))) for value in row[7:])
            groups = f", [{extra}]" if PATTERNS else ""
            print(f"({'true' if row[0] else 'false'}, {round(math.exp(row[1]))}, [{counts}]{groups}, {shown(model, row):.4f}),")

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
        held = np.array(held)
        report("1 問ずつ抜いて当てはめ", held, grades)
        stuck = x[:, 0] == 1
        report("  うち手筋で完解", held[~stuck], grades[~stuck])
        report("  うち解ききれなかった盤面", held[stuck], grades[stuck])


if __name__ == "__main__":
    main()
