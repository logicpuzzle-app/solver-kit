#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    hashi trace <一覧.tsv> --depth 4 --mode technique > technique.jsonl
    hashi trace <一覧.tsv> --depth 4 --mode lookahead > lookahead.jsonl
    python3 fit_puzsq.py <一覧.tsv> technique.jsonl lookahead.jsonl [--vectors]

一覧は「番号 TAB 申告難易度(1〜5) TAB URL」。両方の判定で完解して星の出た盤面だけを使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
  ★1|2・★2|3・★3|4: 盤面の星（手筋優先と先読み優先の低いほう）、ln(手数)、ln(手筋の種類の数)
  ★4|5:              仮定の手を除いた星、ln(1 + 仮定を除いた手の「星 − 3」の合計)
手数・手筋の種類・仮定を除いた量は、手筋優先の記録から取る。
下の区切りから順に見て、最初に通らなかった区切りの手前の星になる。
端の区切り（★1|2 と ★4|5）は、数の少ない側を重く見て当てはめる（END_BALANCE）。
numpy と scipy が要る。
"""
import json
import math
import sys

import numpy as np
from scipy.optimize import minimize
from scipy.stats import spearmanr

LOW = ("stars", "ln_steps", "ln_codes")
TOP = ("stars_without_trials", "hard_amount")
CUTS = (LOW, LOW, LOW, TOP)
END_BALANCE = (0.5, 0.0, 0.0, 0.5)
L2 = 0.3
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def puzzle_stars(stars):
    """hashi-solver の盤面の星（rating.rs の puzzle_stars と同じ）。"""
    top = sorted(stars, reverse=True)[:3]
    if not top:
        return 1.0
    first = top[0]
    second = top[1] if len(top) > 1 else first
    third = top[2] if len(top) > 2 else second
    return max(first - 0.4, first * 0.6 + second * 0.25 + third * 0.15)


def features(technique, lookahead):
    history = technique["history"]
    plain = [step["stars"] for step in history if step.get("stars") is not None and not step.get("branch")]
    return {
        "stars": min(technique["rating"]["stars"], lookahead["rating"]["stars"]),
        "technique_stars": technique["rating"]["stars"],
        "ln_steps": math.log(len(history)),
        "ln_codes": math.log(len({step["code"] for step in history})),
        "stars_without_trials": puzzle_stars(plain),
        "hard_amount": math.log1p(sum(max(0.0, value - 3.0) for value in plain)),
    }


def rated(path):
    """完解して星の出た盤面の data を、番号ごとに返す。"""
    out = {}
    for line in open(path, encoding="utf-8"):
        record = json.loads(line)
        data = record.get("data")
        if data and data.get("rating") and not data.get("warning") and "完解" in data.get("summary", ""):
            out[record["id"]] = data
    return out


def load(listing, technique_path, lookahead_path):
    technique, lookahead = rated(technique_path), rated(lookahead_path)
    rows, grades, unnumbered = [], [], []
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) < 3 or cells[0] not in technique or cells[0] not in lookahead:
            continue
        rows.append(features(technique[cells[0]], lookahead[cells[0]]))
        grades.append(int(cells[1]))
        unnumbered.append("." in cells[2].rstrip("/").split("/")[-1])
    return rows, np.array(grades), np.array(unnumbered)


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
    return coefficients, p[size] - (coefficients * mean).sum()


def fit(rows, grades):
    model = []
    for index, names in enumerate(CUTS):
        x = np.array([[row[name] for name in names] for row in rows])
        model.append(fit_cut(x, (grades > index + 1).astype(float), END_BALANCE[index]))
    return model


def shown(model, row):
    """表示の目盛り（★n が n.00〜n.99）。puzsq.rs と同じ計算。"""
    scores = [float(np.dot(coefficients, [row[name] for name in names]) + intercept)
              for (coefficients, intercept), names in zip(model, CUTS)]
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


def report(name, value, grades, mask):
    grade = np.floor(value[mask]).astype(int)
    truth = grades[mask]
    table = np.zeros((5, 5), int)
    for a, b in zip(truth, grade):
        table[a - 1, b - 1] += 1
    each = " ".join(f"★{i + 1} {table[i, i] / max(table[i].sum(), 1) * 100:.0f}%" for i in range(5))
    print(f"{name}: {mask.sum()} 問  一致 {np.mean(grade == truth) * 100:.1f}%  "
          f"±1 以内 {np.mean(abs(grade - truth) <= 1) * 100:.1f}%  "
          f"2 以上のずれ {int(np.sum(abs(grade - truth) >= 2))}  順位相関 {spearmanr(value[mask], truth)[0]:.3f}  [{each}]")
    return table


def main():
    rows, grades, unnumbered = load(sys.argv[1], sys.argv[2], sys.argv[3])
    everything = np.ones(len(grades), bool)
    model = fit(rows, grades)
    for index, ((coefficients, intercept), names) in enumerate(zip(model, CUTS)):
        terms = ", ".join(f"{name} {value:.4f}" for name, value in zip(names, coefficients))
        print(f"★{index + 1}|{index + 2}: {terms}, 切片 {intercept:.4f}")

    if "--vectors" in sys.argv:
        for row in rows[::9]:
            print("  ", ", ".join(f"{row[name]:.6f}" for name in LOW + TOP), "=>", f"{shown(model, row):.4f}")

    # hashi-solver の星そのまま（★n は n-0.5〜n+0.5）を、同じ目盛りに直して比べる。
    upstream = np.array([min(max(math.floor(row["technique_stars"] + 0.5), 1), 5) + 0.5 for row in rows])
    fitted = np.array([shown(model, row) for row in rows])
    held_out = np.zeros(len(grades))
    for i in range(len(grades)):
        rest = [row for j, row in enumerate(rows) if j != i]
        held_out[i] = shown(fit(rest, np.delete(grades, i)), rows[i])
    for name, mask in (("全部", everything), ("数字だけ", ~unnumbered), ("数字なしの島つき", unnumbered)):
        report(f"hashi-solver の星そのまま（手筋優先） / {name}", upstream, grades, mask)
        report(f"当てはめ（全問） / {name}", fitted, grades, mask)
        table = report(f"当てはめ（1 問ずつ抜いて確かめる） / {name}", held_out, grades, mask)
        if mask is everything:
            print("申告(行) × 推定(列):")
            print(table)


if __name__ == "__main__":
    main()
