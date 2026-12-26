use crate::{
    clear_cache, next_hint_with, techniques, Board, Limit, Puzzle, Reply, Technique, CROSS, OPEN,
    STAR,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Solved,
    Stuck,
}

#[derive(Debug, Serialize)]
pub struct StepRecord {
    pub hint: Value,
    pub work: u64,
}

#[derive(Debug, Serialize)]
pub struct Solved {
    pub state: State,
    pub steps: Vec<StepRecord>,
    pub stars: Vec<usize>,
    pub shade: Vec<i8>,
    /// Open cells before completing the solved board with crosses.
    pub open: usize,
    pub h: usize,
    pub w: usize,
    pub k: usize,
    pub rooms: usize,
}

pub fn solve(p: &Puzzle, limit: Limit) -> Solved {
    solve_with_explain(p, limit, false)
}

pub fn solve_with_explain(p: &Puzzle, limit: Limit, explain: bool) -> Solved {
    solve_until(p, limit, explain, u64::MAX)
}

/// 仮置きの探索の量を、1 手ごと（`per_hint`）と盤面全体（`total`）の両方で抑えて解く。
/// 盤面全体の量が `total` を超えたら、そこで止めて `Stuck` を返す。時刻は読まない。
pub fn solve_within(p: &Puzzle, per_hint: u64, total: u64) -> Solved {
    solve_until(p, Limit::Work(per_hint), false, total)
}

fn solve_until(p: &Puzzle, limit: Limit, explain: bool, total: u64) -> Solved {
    clear_cache();
    let mut used = 0u64;
    let mut shade = vec![None; p.h() * p.w()];
    let mut steps = Vec::new();
    while let Ok(result) = next_hint_with(p, &shade, None, limit, explain) {
        let Reply::Hint { ref values, .. } = result.reply else {
            break;
        };
        if !values.iter().any(|(&i, _)| shade[i].is_none()) {
            break;
        }
        for (&i, &v) in values {
            shade[i] = Some(v);
        }
        steps.push(StepRecord {
            hint: serde_json::to_value(result.reply).unwrap(),
            work: result.work,
        });
        used = used.saturating_add(result.work);
        if used > total {
            break;
        }
    }
    clear_cache();
    let b = Board::setup(p);
    let stars: Vec<_> = shade
        .iter()
        .enumerate()
        .filter_map(|(i, v)| (*v == Some(STAR)).then_some(i))
        .collect();
    let valid = b
        .units()
        .all(|(_, cells)| cells.iter().filter(|&&i| shade[i] == Some(STAR)).count() == b.k)
        && stars
            .iter()
            .all(|&i| b.near[i].iter().all(|&j| shade[j] != Some(STAR)));
    let open = shade.iter().filter(|v| v.is_none()).count();
    Solved {
        state: if valid { State::Solved } else { State::Stuck },
        steps,
        stars,
        shade: shade
            .into_iter()
            .map(|v| v.unwrap_or(if valid { CROSS } else { OPEN }))
            .collect(),
        open,
        h: p.h(),
        w: p.w(),
        k: p.k(),
        rooms: b.areas.len(),
    }
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub steps: usize,
    /// Counts indexed by techniques() order, including zero counts.
    pub techniques: [usize; 14],
    pub top: Option<Technique>,
    pub h: usize,
    pub w: usize,
    pub k: usize,
    pub rooms: usize,
    pub trials: usize,
    pub work: u64,
    /// 手筋ごとの点（`puzsq::step_points`）の合計。
    pub points: u32,
}

pub fn summary(solved: &Solved) -> Summary {
    let mut counts = [0; 14];
    for step in &solved.steps {
        for id in techniques() {
            if step.hint["technique"] == serde_json::to_value(id).unwrap() {
                counts[id as usize] += 1;
                break;
            }
        }
    }
    Summary {
        steps: solved.steps.len(),
        techniques: counts,
        top: techniques().filter(|&id| counts[id as usize] > 0).last(),
        h: solved.h,
        w: solved.w,
        k: solved.k,
        rooms: solved.rooms,
        trials: counts[Technique::Trial as usize],
        work: solved
            .steps
            .iter()
            .map(|s| s.work)
            .fold(0, u64::saturating_add),
        points: solved
            .steps
            .iter()
            .map(|s| crate::puzsq::step_points(&s.hint))
            .sum(),
    }
}
