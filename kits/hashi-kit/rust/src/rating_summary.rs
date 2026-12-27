// RatingSummary.ts, TechniqueStages.ts
use crate::{
    difficulty::LEVELS,
    labels::{technique_label, trial_name},
    rating::{Mode, Rating, State},
    stars::display_stars,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct ProofHints {
    pub hints: usize,
    pub adjusted: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<BTreeMap<usize, ProofHints>>,
}
pub(crate) fn proof_hints(proof: &crate::thinking_cost::Proof) -> BTreeMap<usize, ProofHints> {
    proof
        .steps
        .iter()
        .map(|s| {
            (
                s.index + 1,
                ProofHints {
                    hints: s.hints.len(),
                    adjusted: s.adjusted.len(),
                    children: s.inner.as_deref().map(proof_hints),
                },
            )
        })
        .collect()
}
#[derive(Clone, Debug, Serialize)]
pub struct AbInfo {
    pub kind: &'static str,
    pub crossing: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Explanation {
    pub level: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hints: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adjusted: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ab: Option<AbInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_non_standard: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof_hints: Option<BTreeMap<usize, ProofHints>>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Guarantee {
    pub index: usize,
    pub reason: String,
}
const NAMES: [&str; 24] = [
    "本数手筋",
    "基本切断辺",
    "数字手筋",
    "島手筋",
    "連鎖",
    "壁際はさみうち",
    "拡張切断辺",
    "入口の行き止まり",
    "奇数・偶数連鎖",
    "複数出口の使い切り禁止",
    "単一出口領域の内部接続",
    "AB原理から最低本数の連鎖",
    "2辺カット",
    "1辺カットの偶奇",
    "接続経路の本数制限",
    "市松塗り",
    "島の塗り分け",
    "AB原理",
    "単一ループの接続経路の本数制限",
    "全域木の本数制限",
    "交差による全域木の辺数制限",
    "3辺カットの領域の出口本数制限",
    "先読み",
    "一段仮定",
];
fn stage_name(level: f64) -> &'static str {
    LEVELS
        .iter()
        .position(|&s| s == level)
        .map_or("", |i| NAMES[i])
}
fn depth_label(depth: usize) -> String {
    if depth <= 1 {
        "先読み".into()
    } else {
        trial_name(depth, true)
    }
}
pub(crate) fn summarize(
    r: &mut Rating,
    result: &str,
    depth: u32,
    mode: Mode,
    comparison_score: Option<f64>,
) {
    let mut counts = vec![];
    let mut totals: BTreeMap<usize, (usize, f64, f64)> = BTreeMap::new();
    let mut hardest = 0.0_f64;
    for level in LEVELS {
        if level >= 5. {
            break;
        }
        let n = r.explanations.iter().filter(|e| e.level == level).count();
        if n != 0 {
            counts.push(format!("{} {}回", stage_name(level), n));
        }
    }
    for (i, h) in r.history.iter().enumerate() {
        if r.explanations[i].level < 5. {
            hardest = hardest.max(h.score.unwrap_or(0.));
        }
        if let Some(b) = &h.branch {
            if h.shared_with.is_some() {
                continue;
            }
            let t = totals.entry(b.depth).or_default();
            t.0 += 1;
            t.1 = t.1.max(h.score.unwrap_or(0.));
            t.2 += h.score.unwrap_or(0.);
        }
    }
    for (&d, t) in &totals {
        counts.push(format!("{} {}回", depth_label(d), t.0));
    }
    let solved = matches!(r.state, State::Solved | State::Unrated);
    r.title = if solved {
        "採点保留"
    } else if r.state == State::Contradiction {
        "判定中に矛盾"
    } else {
        "未完"
    }
    .into();
    r.summary = format!("判定 {}手", r.history.len());
    let mut details = vec![];
    if r.islands.iter().any(|i| i.number.is_none()) {
        details.push("すべての白丸をつなぎます。".into());
    }
    if let (Some(c), Some(level)) = (comparison_score, r.solved_at) {
        let deepest = totals.keys().next_back().copied();
        let stage = deepest.map_or_else(|| stage_name(level).into(), depth_label);
        let title = if deepest.is_some() {
            &stage
        } else {
            "通常手筋"
        };
        r.title = format!("{title}　{}点", r.rating.as_ref().map_or(c, |p| p.score));
        r.summary.push_str(&format!("　{stage}までで完解"));
        if r.top >= 0 {
            details.push(format!(
                "最難手（同点時は最初）　判定 {}手目　{}",
                r.top + 1,
                r.history[r.top as usize].name
            ));
        }
        details.push("★の整数部分は難易度1〜5、小数部分はその中での難しさです。問題の基本評価は表示補正前の上位3手を60%・25%・15%で平均し、最難手からの低下を最大0.4に抑えます。各手の点数は、ヒントの読み取りや先読みに必要な思考負荷の目安です。".into());
        if let Some(p) = &r.rating {
            let star = |v| format!("★{:.1}", display_stars(v));
            let a = &p.adjustment;
            if !a.proof_hints.is_empty() {
                details.push(format!("先読み {}回。盤面{}個＋証明で参照したヒント延べ{}個。基本評価{}の内部値を{}{:0.3}補正（証明ごとに重複を除外）。",a.proof_hints.len(),a.hint_count,a.total,star(p.base_stars),if a.delta>0. {"+"} else {""},a.delta));
            }
            let basic = if a.proof_hints.is_empty() {
                format!("基本評価{}", star(p.base_stars))
            } else {
                "先読み補正後の評価".into()
            };
            details.push(format!("探索負荷 {}点（下限{}）。{}と下限の高い方を採用します。問題全体の補正は最難手の点数には含めません。",p.load,star(p.floor),basic));
            if let Some(g) = &r.guarantee {
                details.push(format!(
                    "判定 {}手目（{}）により、問題全体の下限は{}です。",
                    g.index + 1,
                    g.reason,
                    star(p.technique_floor)
                ));
            }
        }
        if r.history.iter().any(|h| h.score != h.base_score) {
            details.push("行き止まりの通知元は9点超を圧縮して依存1段ごとに×1.3。深さ2以上の手は★4.5以上です。履歴の点数を押すと継承元の手順へ移動できます。".into());
        }
        let mut scores = vec![format!("通常手筋の最高点 {hardest}")];
        for (&d, &(_, max, sum)) in &totals {
            let mut s = format!("{}の最高点 {max}", depth_label(d));
            if d > 1 {
                s.push_str(&format!("（合計 {sum}）"));
            }
            scores.push(s);
        }
        details.push(scores.join("　／　"));
    } else {
        r.summary.push_str(&format!(
            "　{}",
            if solved {
                "証明不足のため未採点"
            } else {
                technique_label(result)
            }
        ));
    }
    if mode == Mode::Lookahead {
        details.push("カットの偶奇、接続経路の本数制限、市松塗り・島の塗り分け、AB原理、交差連鎖、全域木の判定を省きます。".into());
    }
    if !counts.is_empty() {
        details.push(counts.join("　／　"));
    }
    if r.preview {
        details.push("C方式の試算では末端の辺を距離1とし、基本切断辺は距離、拡張切断辺は（距離＋1）×5点です。".into());
    }
    let depth_text = match depth {
        0 => "仮定なし".into(),
        1 => "先読みのみ".into(),
        _ => format!("{}まで", depth_label(depth as usize)),
    };
    details.push(format!("初期盤面から独立に判定します。仮定深度 {depth}（{depth_text}）。単独の先読みだけ手順加重し、多段仮定は最終段も含めすべて×1です。手数は通常の解答履歴と異なる場合があります。同じ仮定の通知はまとめて1回と数えます。"));
    r.details = details;
}
