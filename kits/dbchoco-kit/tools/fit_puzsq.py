#!/usr/bin/env python3
"""puzsq_rating（rust/src/puzsq.rs）の定数を、申告難易度つきの盤面から当てはめ直す。

使い方:
    dbchoco trace <一覧.tsv> > trace.jsonl
    python3 fit_puzsq.py <一覧.tsv> trace.jsonl [--vectors] [--loo]

一覧は「番号 TAB 申告難易度(1〜5) TAB 盤面」。唯一解と確かめられた盤面だけを使う（検算表を反映した measure.py の結果）。
手筋で解ききれなかった盤面（state が solved でないもの）も使う。

式: ★n と ★n+1 の区切りごとに、通るかどうかの点数（ロジスティック回帰）を持つ。
材料は手詰まり、盤面の量、部分的な確定率、手筋・段階・読み巡数の手数から交差検証で選ぶ。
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
NAMES += ("最高段階", "ln(1+仮置き)", "ln(1+入れ子)", "残り辺率", "数字なし率")
NAMES += ("ln(1+形の候補数合計)", "ln(1+最大候補数)", "ln(1+最大の形)",
          "ln(1+数字なし形の手数)", "ln(1+形の組の手数)", "ln(1+残り形の手数)",
          "ln(1+多候補の手数)", "ln(1+段階3以上)", "ln(1+段階4以上)", "段階4以上の手数率",
          )
TECHNIQUES = (
    'number_differ', 'same_block', 'color_full', 'block_done',
    'one_exit', 'reach', 'size_match', 'need_partner',
    'two_tiles', 'leftover', 'color_balance', 'domino_pair',
    'straight_three', 'corner_three', 'square_four', 'shape_copy',
    'shape_only', 'shape_small', 'clue_join', 'clue_packing',
    'shape_contact', 'shape_common', 'shape_fit', 'only_cover', 'shape_bound', 'shape_root', 'shape_witness', 'shape_many',
    'shape_unclued', 'partner_matching', 'leftover_shape', 'leftover_clues',
    'read_size', 'read_partner', 'read_shape', 'shape_support', 'shape_allocation', 'shape_deep',
    'shape_pair', 'shape_chain', 'short_read', 'trial',
    'nested_trial', 'partner_moves', 'long_read',
)
# The boundaries of the seven tiers in techniques() order.
TECHNIQUE_TIERS = (1,)*5 + (2,)*13 + (3,)*7 + (4,)*10 + (5,)*6 + (6,7,4,7)
NAMES += tuple(f"ln(1+{i})" for i in TECHNIQUES)
NAMES += ("ln(最大同色領域)", "ln(平均同色領域)", "同色境界率", "ln(1+最大数字)",
          "ln(1+平均数字)", "ln(1+候補数/マス数)", "ln(1+候補数/手数)", "ln(1+最大形種類数)",
          "ln(1+形種類数合計)", "ln(1+複数形の手数)", "ln(1+4種類以上の手数)",
          "ln(1+6マス以上の形の手数)", "ln(1+候補数の対数合計)",
          "ln(1+8候補以上の手数)", "ln(1+17候補以上の手数)", "ln(1+単一形の最大置き方数)",
          "段階1で未確定の辺率", "段階3以上の確定辺率", "段階4以上の確定辺率",
          "段階5以上の確定辺率", "ln(1+段階4以上の確定辺)", "ln(1+段階5以上の確定辺)",
          "段階3以上の手数率", "ln(1+形種類数/マス数)", "ln(1+形種類数/手数)",
          "ln(1+仮置きの確定辺)", "段階2までの初期未確定率", "段階3までの初期未確定率",
          "ln(1+部分形の手数)", "部分形の確定辺率", "ln(1+部分形の深さ)",
          "手数/辺数", "ln(1+手数)", "ln(1+長い読みのノード数)", "ln(1+長い読みの証明数)", "長い読みの確定辺率", "ln(探索量+1)")
WORK = len(NAMES)-1
BALANCE = (0.5, 0.3, 0.5, 0.5)
L2 = 0.3
FRACTION_MIX = 0.0
SPAN = 4.0  # 端の星の中の小数を決める幅（区切りの点数の単位）


def features(record):
    summary = record["summary"]
    tiers = summary["tier_counts"]
    if len(summary["technique_counts"]) != len(TECHNIQUES):
        raise ValueError("measurement technique counts do not match this version")
    remaining = summary["edges"] - sum(summary["technique_edges"])
    shapes = record.get("shape_stats", [])
    candidate_total = summary.get("candidate_total", sum(s[1] for s in shapes))
    candidate_max = summary.get("candidate_max", max((s[1] for s in shapes), default=0))
    max_shape_size = summary.get("max_shape_size", max((s[2] for s in shapes), default=0))
    unnumbered = summary.get("unnumbered_shape_steps", sum(not s[3] for s in shapes))
    paired = summary.get("paired_shape_steps", sum(s[0] in ("shape_pair","shape_chain") for s in shapes))
    leftover = summary.get("leftover_shape_steps", sum(s[0] in ("leftover_shape","leftover_clues") for s in shapes))
    complex_shapes = summary.get("complex_shape_steps", sum(s[0] in ("shape_many","shape_unclued","shape_deep") for s in shapes))
    kinds = [s[5] if len(s) > 5 else 0 for s in shapes]
    kind_total = summary.get("shape_kind_total", sum(kinds))
    multi_shape_steps = summary.get("multi_shape_steps", sum(n >= 2 for n in kinds))
    many_shape_steps = summary.get("many_shape_steps", sum(n >= 4 for n in kinds))
    large_shape_steps = summary.get("large_shape_steps", sum(s[2] >= 6 for s in shapes))
    candidate_log_sum = summary.get("candidate_log_sum", sum(math.log1p(s[1]) for s in shapes))
    many_placement_steps = summary.get("many_placement_steps", sum(s[1] >= 8 for s in shapes))
    very_many_placement_steps = summary.get("very_many_placement_steps", sum(s[1] >= 17 for s in shapes))
    single_shape_candidate_max = summary.get("single_shape_candidate_max", max((s[1] for s,n in zip(shapes,kinds) if n==1), default=0))
    tier_edges = [sum(n for n,t in zip(summary["technique_edges"],TECHNIQUE_TIERS) if t==tier) for tier in range(1,8)]
    return [
        0.0 if record["state"] == "solved" else 1.0,
        math.log(summary["cells"]),
        *(math.log1p(t) for t in tiers),
        summary["tier"],
        math.log1p(summary["trials"]),
        math.log1p(summary["nested_trials"]),
        remaining / max(1, summary["edges"]),
        1 - summary["numbers"] / summary["cells"],
        math.log1p(candidate_total), math.log1p(candidate_max), math.log1p(max_shape_size),
        math.log1p(unnumbered), math.log1p(paired), math.log1p(leftover), math.log1p(complex_shapes),
        math.log1p(sum(tiers[2:])), math.log1p(sum(tiers[3:])),
        sum(tiers[3:])/max(1,summary["steps"]),
        *(math.log1p(n) for n in summary["technique_counts"]),
        math.log(summary["max_color_group"]),
        math.log(summary["cells"]/summary["color_groups"]),
        1-summary["color_contacts"]/max(1,summary["edges"]),
        math.log1p(summary["max_number"]), math.log1p(summary["mean_number"]),
        math.log1p(candidate_total/max(1,summary["cells"])),
        math.log1p(candidate_total/max(1,summary["steps"])),
        math.log1p(summary.get("max_shape_count", 0)),
        math.log1p(kind_total), math.log1p(multi_shape_steps), math.log1p(many_shape_steps),
        math.log1p(large_shape_steps), math.log1p(candidate_log_sum),
        math.log1p(many_placement_steps), math.log1p(very_many_placement_steps), math.log1p(single_shape_candidate_max),
        1-summary["tier1_edges"]/max(1,summary["edges"]),
        *(sum(tier_edges[i:])/max(1,summary["edges"]) for i in (2,3,4)),
        math.log1p(sum(tier_edges[3:])), math.log1p(sum(tier_edges[4:])),
        sum(tiers[2:])/max(1,summary["steps"]),
        math.log1p(kind_total/max(1,summary["cells"])), math.log1p(kind_total/max(1,summary["steps"])),
        math.log1p(sum(tier_edges[5:])),
        1-summary["tier2_prefix_edges"]/max(1,summary["edges"]),
        1-summary["tier3_prefix_edges"]/max(1,summary["edges"]),
        math.log1p(summary["partial_steps"]),
        summary["partial_edges"]/max(1,summary["edges"]),
        math.log1p(summary["max_partial_depth"]),
        summary["steps"]/max(1,summary["edges"]),
        math.log1p(summary["steps"]),
        math.log1p(summary.get("long_read_nodes",0)),
        math.log1p(summary.get("long_read_proofs",0)),
        summary.get("long_read_edges",0)/max(1,summary["edges"]),
        math.log1p(summary["work"]),
    ]


def load(listing, trace):
    declared = {}
    for line in open(listing, encoding="utf-8"):
        cells = line.rstrip("\n").split("\t")
        if len(cells) >= 3:
            declared[cells[0]] = int(cells[1])
    rows, grades, unique = [], [], []
    for line in open(trace, encoding="utf-8"):
        record = json.loads(line)
        if record.get("id") not in declared or record.get("solutions") != "1" or "summary" not in record:
            continue
        rows.append(features(record))
        grades.append(declared[record["id"]])
        unique.append(record["solutions"] == "1")
    return np.array(rows), np.array(grades), np.array(unique)


def fit_cut(x, passed, balance, initial=None, regularization=None):
    """1 つの区切りを当てはめ、もとの単位の係数と切片を返す。"""
    regularization = L2 if regularization is None else regularization
    mean, spread = x.mean(0), x.std(0)
    spread[spread == 0] = 1
    z = (x - mean) / spread
    share = np.clip(passed.mean(), 1e-9, 1 - 1e-9)
    weight = np.where(passed == 1, (0.5 / share) ** balance, (0.5 / (1 - share)) ** balance)
    size = x.shape[1]

    def loss(p):
        score = z @ p[:size] + p[size]
        return (weight * (np.logaddexp(0, score) - passed * score)).sum() + regularization * (p[:size] ** 2).sum()

    def slope(p):
        score = z @ p[:size] + p[size]
        error = weight * (expit(score) - passed)
        return np.append(z.T @ error + 2 * regularization * p[:size], error.sum())

    bounds = [(0, None)] * size + [(None, None)]
    start = np.zeros(size + 1) if initial is None else np.append(initial[:-1] * spread, initial[-1] + initial[:-1] @ mean)
    p = minimize(loss, start, jac=slope, method="L-BFGS-B", bounds=bounds,
                 options={"ftol": 1e-10, "gtol": 1e-6}).x
    coefficients = p[:size] / spread
    return np.append(coefficients, p[size] - (coefficients * mean).sum())


def fit(x, grades, initial=None):
    return [fit_cut(x, (grades > index + 1).astype(float), BALANCE[index],
                    None if initial is None else initial[index]) for index in range(4)]


def shown_scores(scores, mix=None):
    """表示の目盛り（★n が n.00〜n.99）。"""
    if mix is None:
        mix = FRACTION_MIX
    grades = 1 + np.cumprod(scores > 0, axis=1).sum(axis=1)
    part = np.zeros(len(scores))
    part[grades == 1] = 1 + scores[grades == 1, 0] / SPAN
    part[grades == 5] = scores[grades == 5, 3] / SPAN
    for grade in range(2, 5):
        mask = grades == grade
        above = scores[mask, grade - 2]
        below = -scores[mask, grade - 1]
        total = above + below
        part[mask] = np.divide(above, total, out=np.zeros_like(above), where=total > 0)
    part = np.clip(part, 0, .99)
    # Combine the within-grade cut distances with the expected number
    # of cuts passed. Integer grades are unaffected by this mixture.
    ordinal = expit(4.0 * (expit(scores).sum(axis=1) - (grades - 1)))
    return grades + np.clip((1-mix)*part + mix*ordinal, 0, .99)


def shown(model, row):
    cuts = np.asarray(model)
    return float(shown_scores((cuts[:, :-1] @ row + cuts[:, -1])[None, :])[0])


def shown_many(model, rows):
    cuts = np.asarray(model)
    return shown_scores(rows @ cuts[:, :-1].T + cuts[:, -1])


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


def refine_model(path, fixed=False):
    """区切りごとに正則化とクラス重みを交差検証で選ぶ。"""
    global FRACTION_MIX
    top_weight=float(sys.argv[sys.argv.index("--top-weight")+1]) if "--top-weight" in sys.argv else 0.0
    original = json.load(open(path))
    x, grades, _ = load(sys.argv[1], sys.argv[2])
    selected = original["features"]
    x = x[:, selected]
    weights = list(original["balance"])
    regularization = list(original.get("l2_by_cut", [original["l2"]] * 4))
    offsets = np.array(original.get("offsets", [0.] * 4))
    FRACTION_MIX = original.get("fraction_mix", 0.)
    rng = np.random.default_rng(42)
    folds = np.zeros(len(grades), dtype=int)
    for grade in range(1, 6):
        idx = rng.permutation(np.flatnonzero(grades == grade))
        folds[idx] = np.arange(len(idx)) % 5
    scores_cache = {}
    def cut_scores(cut, weight, penalty):
        key = (cut, weight, penalty)
        if key not in scores_cache:
            values = np.zeros(len(grades))
            passed = (grades > cut + 1).astype(float)
            for fold in range(5):
                train = folds != fold
                model = fit_cut(x[train], passed[train], weight, regularization=penalty)
                values[~train] = x[~train] @ model[:-1] + model[-1]
            scores_cache[key] = values
        return scores_cache[key]

    def quality(scores, bias, mix):
        value = shown_scores(scores + bias, mix)
        predicted = np.floor(value)
        exact = np.mean(predicted == grades)
        within = np.mean(abs(predicted - grades) <= 1)
        rank = np.nan_to_num(spearmanr(value, grades)[0])
        each = [np.mean(predicted[grades == g] == g) for g in range(1,6)]
        merit = exact + .7*within + rank + .08*np.mean(each) - 3*max(0,.613-exact) - 3*max(0,.985-within) - 4*max(0,.680-rank)
        merit -= .1*sum(v==0 for v in each)
        merit += top_weight*each[4]
        return merit, exact, within, rank, each

    scores = np.column_stack([cut_scores(i, weights[i], regularization[i]) for i in range(4)])
    print("refine initial", quality(scores, offsets, FRACTION_MIX), flush=True)
    for _ in range(0 if fixed else 2):
        for cut in range(4):
            best = (quality(scores, offsets, FRACTION_MIX)[0], weights[cut], regularization[cut], offsets[cut])
            proposals = sorted({0., .2, .4, .6, weights[cut]})
            for weight in proposals:
                for penalty in (.1,.3,1.,2.,4.,7.,10.,20.):
                    proposal = scores.copy()
                    proposal[:,cut] = cut_scores(cut, weight, penalty)
                    offsets_to_try=np.linspace(-.5,1.0,16) if cut==3 and top_weight>0 else np.linspace(-.5,.5,11)
                    for offset in offsets_to_try:
                        bias = offsets.copy()
                        bias[cut] = offset
                        value = quality(proposal, bias, FRACTION_MIX)[0]
                        if value > best[0]:
                            best = (value, weight, penalty, offset)
            _, weights[cut], regularization[cut], offsets[cut] = best
            scores[:,cut] = cut_scores(cut, weights[cut], regularization[cut])
        FRACTION_MIX = max((quality(scores, offsets, mix)[0], -mix, mix)
                           for mix in (0., .25, .5, .75, 1.))[2]
        print("refine CV", weights, regularization, list(offsets), FRACTION_MIX,
              quality(scores, offsets, FRACTION_MIX), flush=True)

    raw = np.array([fit_cut(x, (grades > i+1).astype(float), weights[i],
                            regularization=regularization[i]) for i in range(4)])
    def calibrate(cuts):
        cuts = np.asarray(cuts).copy()
        cuts[:, -1] += offsets
        return cuts
    model = calibrate(raw)
    if "--model" in sys.argv:
        with open(sys.argv[sys.argv.index("--model")+1], "w") as f:
            json.dump({**original, "feature_names": list(NAMES), "cuts": model.tolist(), "balance": weights,
                       "l2_by_cut": regularization, "offsets": list(offsets),
                       "fraction_mix": FRACTION_MIX}, f)
    print(report("全問で当てはめ", shown_many(model, x), grades), flush=True)
    if "--loo" in sys.argv:
        held = []
        for index in range(len(grades)):
            rest = np.arange(len(grades)) != index
            cuts = [fit_cut(x[rest], (grades[rest] > i+1).astype(float), weights[i],
                            initial=raw[i], regularization=regularization[i]) for i in range(4)]
            held.append(shown(calibrate(cuts), x[index]))
            if index % 250 == 0:
                print("LOO", index, flush=True)
        print(report("1 問ずつ抜いて当てはめ", np.asarray(held), grades), flush=True)


def main():
    global BALANCE, L2, FRACTION_MIX
    x, grades, unique = load(sys.argv[1], sys.argv[2])
    print("training", len(grades), "known unique", int(unique.sum()), "count undecided", int((~unique).sum()), flush=True)
    # Forward selection by deterministic stratified 5-fold ordinal performance.
    rng = np.random.default_rng(42)
    folds = np.zeros(len(grades), dtype=int)
    for grade in range(1, 6):
        idx = rng.permutation(np.flatnonzero(grades == grade))
        folds[idx] = np.arange(len(idx)) % 5
    cv_cache = {}
    compact = "--compact" in sys.argv
    seed_previous = "--seed-previous" in sys.argv
    warm_materials = None
    if "--warm-materials" in sys.argv:
        path=sys.argv[sys.argv.index("--warm-materials")+1]
        source = json.load(open(path))
        if "feature_names" in source:
            warm_materials = [NAMES.index(source["feature_names"][i]) for i in source["features"]]
        else:
            warm_materials = source["features"]
            # Older unlabelled models preceded the two additional
            # techniques. The current-technique model keeps their indices.
            if "--warm-current" not in sys.argv:
                warm_materials = [i if i < 67 else i + 2 for i in warm_materials]
            # The two reading materials are appended before ordinary work.
            warm_materials = [WORK if i == WORK - 2 else i for i in warm_materials]
    def cv(columns):
        key = (tuple(columns), BALANCE, L2)
        if key in cv_cache:
            return cv_cache[key]
        result = np.zeros(len(grades))
        for fold in range(5):
            train = folds != fold
            model = fit(x[train][:, columns], grades[train])
            result[~train] = shown_many(model, x[~train][:, columns])
        predicted = np.floor(result)
        exact = np.mean(predicted == grades)
        within = np.mean(abs(predicted - grades) <= 1)
        rank = np.nan_to_num(spearmanr(result, grades)[0])
        each = [np.mean(predicted[grades == g] == g) for g in np.unique(grades)]
        # Give all five classes a voice while keeping overall agreement primary.
        merit = exact + .7*within + 1.0*rank + .08*np.mean(each) - 3*max(0,.613-exact) - 3*max(0,.985-within) - 4*max(0,.680-rank)
        merit -= .1*sum(v==0 for v in each)
        if compact:
            merit -= .0015*len(columns)
        cv_cache[key] = merit, exact, within, rank, each
        return cv_cache[key]

    def rank_merit(result):
        _, exact, within, rank, each = result
        return (rank + .02*exact + .01*within + .005*min(each)
                - 4*max(0,.57-exact) - 2*max(0,.97-within)
                - .1*sum(v==0 for v in each))

    def select(include_work):
        global BALANCE, L2
        BALANCE = (0.5, 0.3, 0.5, 0.5)
        L2=.3
        allowed = list(range(len(NAMES) if include_work else WORK))
        selected = [WORK] if include_work else []
        if warm_materials is not None:
            selected=sorted(set(selected+[i for i in warm_materials if i in allowed]))
        elif seed_previous:
            # A compact material set useful in the preceding solver is
            # an additional starting point for forward selection.
            seed = ("ln(1+段階5)", "残り辺率", "数字なし率", "ln(1+形の候補数合計)",
                    "ln(1+数字なし形の手数)", "段階4以上の手数率",
                    "ln(1+size_match)", "ln(1+need_partner)", "ln(1+domino_pair)",
                    "ln(1+shape_small)", "ln(1+clue_join)", "ln(1+partner_matching)",
                    "ln(1+leftover_shape)", "ln(1+read_size)", "ln(1+shape_deep)",
                    "ln(1+shape_chain)")
            selected = sorted(set(selected + [NAMES.index(name) for name in seed]))
        best = cv(selected)[0] if selected else -1.0
        while len(selected) < len(allowed):
            choices = [(cv(sorted(selected+[i]))[0], i) for i in allowed if i not in selected]
            score,index=max(choices)
            if score <= best + .0002:
                break
            selected=sorted(selected+[index])
            best=score
            print("CV add",NAMES[index],round(float(score),4),flush=True)
        for _ in range(2):
            for index in (1, 2, 0, 3):
                original=BALANCE
                scores=[]
                for weight in (0.0,0.2,0.4,0.6,0.8,1.0):
                    BALANCE=tuple(weight if i==index else b for i,b in enumerate(original))
                    scores.append((cv(selected)[0],weight))
                _,weight=max(scores)
                BALANCE=tuple(weight if i==index else b for i,b in enumerate(original))
        scores=[]
        for regularization in (.05,.3,1.0,3.0):
            L2=regularization
            scores.append((cv(selected)[0],regularization))
        _,L2=max(scores)
        # Recheck additions and removals with the selected weights.
        for _ in range(4):
            base=cv(selected)[0]
            proposals=[sorted(selected+[i]) for i in allowed if i not in selected]
            if len(selected)>1:
                proposals.extend([j for j in selected if j!=i] for i in selected if i!=WORK)
            score,choice=max((cv(cols)[0],cols) for cols in proposals)
            if score<=base+.0002:
                break
            selected=choice
            print("CV refine",selected,round(float(score),4),flush=True)
        # If ordinal agreement is still below the target, refine the
        # selected subset for rank while retaining the accuracy floors.
        original = selected[:], BALANCE, L2, cv(selected)
        if original[3][3] < .68:
            for _ in range(2):
                for index in (0,1,2,3):
                    previous = BALANCE
                    options = []
                    for weight in (0.0,0.2,0.4,0.6,0.8,1.0):
                        BALANCE=tuple(weight if i==index else b for i,b in enumerate(previous))
                        options.append((rank_merit(cv(selected)),weight))
                    _,weight=max(options)
                    BALANCE=tuple(weight if i==index else b for i,b in enumerate(previous))
                options=[]
                for regularization in (.05,.3,1.,3.,10.):
                    L2=regularization
                    options.append((rank_merit(cv(selected)),regularization))
                _,L2=max(options)
                for _ in range(6):
                    base=rank_merit(cv(selected))
                    proposals=[sorted(selected+[i]) for i in allowed if i not in selected]
                    proposals.extend([j for j in selected if j!=i] for i in selected if i!=WORK and len(selected)>1)
                    score,choice=max((rank_merit(cv(cols)),cols) for cols in proposals)
                    if score<=base+.0001:
                        break
                    selected=choice
                    print("CV rank refine",selected,round(float(score),4),flush=True)
            result=cv(selected)
            if result[3] <= original[3][3] or result[1] < .57 or result[2] < .97 or min(result[4]) == 0:
                selected,BALANCE,L2,_=original
        return selected,BALANCE,L2,cv(selected)

    no_work,no_balance,no_l2,no_cv=select(False)
    with_work,with_balance,with_l2,with_cv=select(True)
    print("CV without work",no_work,no_balance,no_l2,no_cv,flush=True)
    print("CV with work",with_work,with_balance,with_l2,with_cv,flush=True)
    if with_cv[1] >= no_cv[1] + .02:
        selected,BALANCE,L2=with_work,with_balance,with_l2
    else:
        selected,BALANCE,L2=no_work,no_balance,no_l2
    # A finer calibration of the chosen feature set near the rank target.
    # Use only the same cross-validation folds, before the leave-one-out test.
    def fine_tune(columns):
        global BALANCE, L2
        for _ in range(2):
            for index in range(4):
                before = BALANCE
                options = []
                for weight in np.linspace(0,1,11):
                    BALANCE=tuple(float(weight) if i==index else b for i,b in enumerate(before))
                    options.append((cv(columns)[0],float(weight)))
                _,weight=max(options)
                BALANCE=tuple(weight if i==index else b for i,b in enumerate(before))
            options=[]
            for regularization in (.1,.3,.5,1.,2.,3.,4.,5.,7.,10.,15.):
                L2=regularization
                options.append((cv(columns)[0],regularization))
            _,L2=max(options)
        print("CV fine calibration",BALANCE,L2,cv(columns),flush=True)

    fine_tune(selected)
    if WORK in selected and cv(selected)[1] < no_cv[1] + .02:
        selected,BALANCE,L2=no_work,no_balance,no_l2
        fine_tune(selected)
    # Calibrate the four decision thresholds on held-out scores, with
    # the selected material and regularization fixed. The same offsets
    # are retained for each leave-one-out fit.
    held_scores = np.zeros((len(grades), 4))
    for fold in range(5):
        train = folds != fold
        cuts = np.asarray(fit(x[train][:, selected], grades[train]))
        held_scores[~train] = x[~train][:, selected] @ cuts[:, :-1].T + cuts[:, -1]

    def calibration(offsets, mix):
        value = shown_scores(held_scores + offsets, mix)
        predicted = np.floor(value)
        exact = np.mean(predicted == grades)
        within = np.mean(abs(predicted - grades) <= 1)
        rank = np.nan_to_num(spearmanr(value, grades)[0])
        each = [np.mean(predicted[grades == g] == g) for g in np.unique(grades)]
        merit = exact + .7*within + rank + .08*np.mean(each) - 3*max(0,.613-exact) - 3*max(0,.985-within) - 4*max(0,.680-rank)
        merit -= .1*sum(v==0 for v in each)
        return merit, exact, within, rank, each

    offsets = np.zeros(4)
    for _ in range(3):
        for cut in range(4):
            options = []
            for offset in np.arange(-.6, .601, .05):
                proposal = offsets.copy()
                proposal[cut] = offset
                options.append((calibration(proposal, FRACTION_MIX)[0], -abs(offset), offset))
            offsets[cut] = max(options)[2]
        FRACTION_MIX = max((calibration(offsets, mix)[0], -mix, mix)
                           for mix in (0., .25, .5, .75, 1.))[2]
    print("CV threshold calibration", list(map(float, offsets)), FRACTION_MIX,
          calibration(offsets, FRACTION_MIX), flush=True)
    print("L2",L2,flush=True)
    print("balance",BALANCE,flush=True)
    print("selected",selected,[NAMES[i] for i in selected], "CV",cv(selected),flush=True)
    print("not selected",[NAMES[i] for i in range(len(NAMES)) if i not in selected],flush=True)
    stuck = x[:, 0] == 1
    x = x[:, selected]
    raw_model = fit(x, grades)
    def calibrated(model):
        cuts = np.asarray(model).copy()
        cuts[:, -1] += offsets
        return cuts
    model = calibrated(raw_model)
    for index, cut in enumerate(model):
        terms = ", ".join(f"{name} {value:.4f}" for name, value in zip([NAMES[i] for i in selected], cut))
        print(f"★{index + 1}|{index + 2}: {terms}, 切片 {cut[-1]:.4f}")
        print("coefficients", list(map(float, cut)), flush=True)

    if "--model" in sys.argv:
        path = sys.argv[sys.argv.index("--model") + 1]
        with open(path, "w") as f:
            json.dump({"features": selected, "feature_names": list(NAMES), "cuts": [list(map(float, cut)) for cut in model],
                       "balance": BALANCE, "l2": L2, "offsets": list(map(float, offsets)),
                       "fraction_mix": FRACTION_MIX}, f)
    if "--vectors" in sys.argv:
        for row in x[::60]:
            print(list(row), shown(model, row))
    values = shown_many(model, x)
    table = report("全問で当てはめ", values, grades)
    report("  うち唯一解", values[unique], grades[unique])
    print("申告（行）× 推定（列）:")
    for index, counts in enumerate(table):
        print(f"  ★{index + 1}: " + " ".join(f"{count:4d}" for count in counts))

    if "--loo" in sys.argv:
        everything = np.arange(len(grades))
        held = []
        for index in everything:
            rest = np.delete(everything, index)
            held.append(shown(calibrated(fit(x[rest], grades[rest], raw_model)), x[index]))
            if index % 250 == 0:
                print("LOO", index, flush=True)
        held = np.array(held)
        print(report("1 問ずつ抜いて当てはめ", held, grades))
        report("  うち唯一解", held[unique], grades[unique])
        report("  うち手筋で完解", held[~stuck], grades[~stuck])
        report("  うち解ききれなかった盤面", held[stuck], grades[stuck])


if __name__ == "__main__":
    if "--refit-model" in sys.argv:
        refine_model(sys.argv[sys.argv.index("--refit-model") + 1], fixed=True)
    elif "--refine-model" in sys.argv:
        refine_model(sys.argv[sys.argv.index("--refine-model") + 1])
    else:
        main()
