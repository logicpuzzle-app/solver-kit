use crate::{check_solution, Puzzle};
use serde::Serialize;
#[path = "techniques/mod.rs"]
mod techniques;
use techniques::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Solved,
    Stuck,
    Broken,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Step {
    pub technique: &'static str,
    pub tier: u8,
    pub wall: Vec<usize>,
    pub open: Vec<usize>,
    pub focus: Vec<usize>,
    pub assumed: Vec<(usize, bool)>,
    pub rounds: Option<u8>,
    pub chain: Vec<(usize, bool)>,
    pub work: u64,
    pub candidates: Option<u32>,
    pub partial: bool,
    pub depth: Option<u32>,
    pub search_nodes: u64,
    pub search_work: u64,
    pub proof_reused: bool,
    pub proof_block: bool,
    pub shapes: Vec<crate::ShapeInfo>,
    pub shape_count: usize,
    pub shape_size: Option<usize>,
    pub shape_numbered: Option<bool>,
    pub shape_copied: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Solved {
    pub state: State,
    pub steps: Vec<Step>,
    pub walls: Vec<Option<bool>>,
    pub tier: u8,
    pub work: u64,
    pub shape_attempts: u64,
    pub shape_cutoffs: u64,
    pub partial_attempts: u64,
    pub partial_cutoffs: u64,
    pub cutoff_types: Vec<([usize; 4], u64)>,
    pub long_read_nodes: u64,
    pub long_read_work: u64,
    pub long_read_legacy_nodes: u64,
    pub long_read_catalog_nodes: u64,
    pub long_read_catalog_checks: u64,
    pub long_read_branch_nodes: u64,
}
#[derive(Clone, Debug)]
pub struct Limits {
    pub max_tier: u8,
    pub trial_work: u64,
    pub total_work: u64,
    pub long_read_nodes: u64,
    pub long_read_work: u64,
    /// Work allowed per squared cell on a board over 900 cells, instead of
    /// `total_work`. Zero leaves such a board untouched.
    pub large_work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_tier: 7,
            trial_work: 150_000_000,
            total_work: 390_000_000,
            long_read_nodes: 40_000_000,
            long_read_work: 40_000_000_000,
            large_work: 4_000,
        }
    }
}
impl Limits {
    /// No allowance on the total work or on the long reading, for a board the
    /// default one leaves unfinished: the solver stops only when nothing applies.
    pub fn unlimited() -> Self {
        Self {
            total_work: u64::MAX,
            long_read_nodes: u64::MAX,
            long_read_work: u64::MAX,
            large_work: u64::MAX,
            ..Self::default()
        }
    }
    /// A smaller deterministic allowance for interactive use.
    pub fn interactive() -> Self {
        Self {
            total_work: 250_000_000,
            long_read_nodes: 20_000_000,
            long_read_work: 500_000_000,
            ..Self::default()
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct TechniqueInfo {
    pub id: &'static str,
    pub tier: u8,
    pub name_ja: &'static str,
    pub name_en: &'static str,
    pub text_ja: &'static str,
    pub text_en: &'static str,
}
macro_rules! info {
    ($id:literal,$tier:literal,$ja:literal,$en:literal,$text:literal,$eng:literal) => {
        TechniqueInfo {
            id: $id,
            tier: $tier,
            name_ja: $ja,
            name_en: $en,
            text_ja: $text,
            text_en: $eng,
        }
    };
}
static INFO: &[TechniqueInfo] = &[
    info!(
        "number_differ",
        1,
        "違う数字",
        "Different clues",
        "違う数字が入るマス同士は別のブロック。",
        "Different positive clues require separate blocks."
    ),
    info!(
        "same_block",
        1,
        "同じ・別のブロック",
        "Block boundary",
        "同じブロックの内側と別ブロックの境界を確定し、線の行き止まりも除く。",
        "Open internal edges, close separate block boundaries and eliminate wall dead ends."
    ),
    info!(
        "color_full",
        1,
        "色が満員",
        "Color full",
        "数字の数までそろった色はこれ以上広がらない。",
        "A full color cannot grow."
    ),
    info!(
        "block_done",
        1,
        "ブロック完成",
        "Block complete",
        "大きさが確定したブロックを囲う。",
        "Enclose a block of fixed size."
    ),
    info!(
        "one_exit",
        1,
        "唯一の出口",
        "Only exit",
        "未完成のブロックの唯一の出口をつなぐ。",
        "An incomplete block must use its only exit."
    ),
    info!(
        "reach",
        2,
        "届く範囲",
        "Reach",
        "同じ色の届く範囲が数字と一致すれば必要なつながりを決める。",
        "A color with exactly enough reachable cells must use them."
    ),
    info!(
        "size_match",
        2,
        "大きさ合わせ",
        "Size match",
        "相手の色の上限に達した色はこれ以上広がらない。",
        "A color cannot exceed the available opposite color."
    ),
    info!(
        "need_partner",
        2,
        "相手の色への道",
        "Partner contact",
        "相手の色につながる唯一の辺を開く。",
        "Use the only edge that can reach the opposite color."
    ),
    info!(
        "two_tiles",
        2,
        "同色のつなぎ目",
        "Tile connection",
        "同じブロックの同色マスを結ぶ唯一の経路をつなぐ。",
        "Join required cells by their only same-color path."
    ),
    info!(
        "leftover",
        2,
        "残りのマス",
        "Remaining region",
        "分けると白と灰色の数が合わない区画のつなぎ目を開く。",
        "Keep a passage whose removal would unbalance the region."
    ),
    info!(
        "color_balance",
        2,
        "色の配分",
        "Color balance",
        "同色のかたまり間で白と灰色を同数ずつ配分できる接触を残す。",
        "Keep contacts that can distribute equal numbers of both colors."
    ),
    info!(
        "domino_pair",
        2,
        "ドミノ同士",
        "Domino pair",
        "白と灰色が各2マスのドミノになる置き方の共通辺を決める。",
        "Use shared edges of paired domino placements."
    ),
    info!(
        "straight_three",
        2,
        "直線3マス",
        "Straight triomino",
        "白と灰色がともに直線3マスになる置き方の共通辺を決める。",
        "Use shared edges of straight triomino pairs."
    ),
    info!(
        "corner_three",
        2,
        "L字3マス",
        "Corner triomino",
        "白と灰色がともにL字3マスになる置き方の共通辺を決める。",
        "Use shared edges of corner triomino pairs."
    ),
    info!(
        "square_four",
        2,
        "正方形4マス",
        "Square tetromino",
        "白と灰色がともに2×2の正方形になる置き方の共通辺を決める。",
        "Use shared edges of square tetromino pairs."
    ),
    info!(
        "shape_copy",
        2,
        "形を写す",
        "Shape copy",
        "完成した色と同じ形を置ける場所の共通部分を決める。",
        "Use the shared edges of copies of a completed tile."
    ),
    info!(
        "shape_only",
        2,
        "形と置き方が一つ",
        "Only shape and placement",
        "ブロックを置ける場所が一通りに決まる。",
        "Only one placement fits."
    ),
    info!(
        "shape_small",
        2,
        "小さい形",
        "Small shapes",
        "片側3マス以下の少数の形に共通する辺を決める。",
        "Use common edges of a few small paired shapes."
    ),
    info!(
        "clue_join",
        3,
        "同じ数字のまとまり",
        "Joined equal clues",
        "同じ数字のブロックが二つ収まらない色のかたまりでは数字を一つのブロックにまとめる。",
        "Join equal clues when there is no capacity for two separate halves of that size."
    ),
    info!(
        "clue_packing",
        3,
        "数字のマス数の配分",
        "Clue allocation",
        "異なるブロックの数字が必要とするマスを色のかたまりに配分する。",
        "Allocate the required cells of distinct numbered blocks."
    ),
    info!(
        "shape_contact",
        3,
        "相手側の候補",
        "Contact placements",
        "届く相手側の全候補からこのマスを含む形を集める。",
        "Collect possible blocks from the opposite-color contacts."
    ),
    info!(
        "shape_common",
        3,
        "置き方に共通する線",
        "Common shape placements",
        "一つのブロックに成り立つ形の組に共通する辺を決める。",
        "Use edges shared by all possible paired shapes."
    ),
    info!(
        "shape_fit",
        3,
        "入る形が一種類",
        "One fitting shape",
        "白と灰色の両方に入る形が一種類なので、置き方に共通する辺を決める。",
        "Use shared edges of placements of the only fitting free shape."
    ),
    info!(
        "only_cover",
        3,
        "このマスを含むブロック",
        "Only cover",
        "相手側の全候補でこのマスを含むブロックが一つに限られる。",
        "Identify the only block that can cover the cell."
    ),
    info!(
        "shape_bound",
        3,
        "形の収まる範囲",
        "Shape bounds",
        "回転・裏返しで重なる範囲から、入れないマスと必ず通るマスを決める。",
        "Use cells excluded by every geometric fit or required by every fit."
    ),
    info!(
        "shape_root",
        4,
        "形の根元",
        "Shape root",
        "根元の広がり方を比べると、残りの形がどう伸びても共通する辺が決まる。",
        "Compare the possible root expansions and use edges shared by every completion."
    ),
    info!(
        "shape_witness",
        4,
        "形の置き方の証人",
        "Shape witness",
        "線のありとなしになる形を探すと、一方にしか置けない辺が決まる。",
        "Find witnesses for each edge value and use edges with only one possible value."
    ),
    info!(
        "shape_many",
        4,
        "多い形の候補",
        "Many placements",
        "複数の形の候補すべてに共通する辺を決める。",
        "Use edges shared by many placements."
    ),
    info!(
        "shape_unclued",
        4,
        "数字のない形",
        "Unnumbered shapes",
        "大きさが未定のブロックの候補を比べる。",
        "Compare placements of a block of unknown size."
    ),
    info!(
        "partner_matching",
        4,
        "相手マスの配分",
        "Partner allocation",
        "白と灰色のマスを一対一で配分できる組だけを残す。",
        "Keep pairs supported by a one-to-one allocation of white and gray cells."
    ),
    info!(
        "leftover_shape",
        4,
        "形を置いた残り",
        "Remaining shapes",
        "形を置くと残りの区画の白と灰色の数が合わない候補を除く。",
        "Reject placements leaving a region with unequal color counts."
    ),
    info!(
        "leftover_clues",
        4,
        "数字の残り方",
        "Remaining clues",
        "形を置くと残った同色の数字に必要なマス数が足りない候補を除く。",
        "Reject placements leaving too few cells for the remaining clues."
    ),
    info!(
        "read_size",
        4,
        "数字・色の数の矛盾",
        "Size contradiction",
        "仮の辺によって数字の数や白と灰色の数を満たせなくなる。",
        "An assumed edge violates a clue or prevents equal color sizes."
    ),
    info!(
        "read_partner",
        4,
        "つながりの矛盾",
        "Connectivity contradiction",
        "仮の辺によって必要な色のつながりが失われるか線が行き止まりになる。",
        "An assumed edge loses required color connectivity or creates a wall dead end."
    ),
    info!(
        "read_shape",
        4,
        "形の矛盾",
        "Shape contradiction",
        "仮の辺によって同形のブロックが置けなくなる。",
        "An assumed edge rules out all paired shapes."
    ),
    info!(
        "shape_support",
        5,
        "隣の形が収まる範囲",
        "Shape support",
        "この形を置くと隣の数字の形が収まらなくなる置き方を除く。",
        "Reject a placement that leaves no geometric fit for a neighboring clue."
    ),
    info!(
        "shape_allocation",
        5,
        "形の範囲の配分",
        "Shape allocation",
        "白と灰色の形が収まる範囲にマスを配分すると、同じブロックと別のブロックの辺が決まる。",
        "Allocate cells within the geometric envelopes of the two colors."
    ),
    info!(
        "shape_deep",
        5,
        "多数の形の比較",
        "Extensive shape comparison",
        "16通りを超える形の候補に共通する辺を決める。",
        "Use common edges of more than sixteen placements."
    ),
    info!(
        "shape_pair",
        5,
        "形の組み合わせ",
        "Shape pairing",
        "別のブロックと重なるか、残りのマスを分けられない置き方の組を除く。",
        "Discard pairs that overlap or leave an impossible remainder."
    ),
    info!(
        "shape_chain",
        5,
        "形の選択の連動",
        "Placement chain",
        "一つの形を置くと近くの形の選択や残り方が両立できない置き方を除く。",
        "Reject a placement that makes the neighboring block choices incompatible."
    ),
    info!(
        "short_read",
        5,
        "短い読み",
        "Short read",
        "仮の辺から数手進めると矛盾する。",
        "A few deductions from an assumption lead to contradiction."
    ),
    info!(
        "trial",
        6,
        "仮置き",
        "Trial",
        "両方の仮置きで矛盾または同じ確定を探す。",
        "Test both edge values for contradiction or common deductions."
    ),
    info!(
        "nested_trial",
        7,
        "入れ子の仮置き",
        "Nested trial",
        "仮置きの中でさらに仮置きする。",
        "Test further assumptions within a branch."
    ),
    info!(
        "partner_moves",
        4,
        "相手と向き",
        "Partner isometries",
        "相手になれるマスと向きを比べると、この辺のあり・なしが決まる。",
        "Compare the remaining partner cells and isometries to determine the edge."
    ),
    info!(
        "long_read",
        7,
        "長い読み",
        "Long read",
        "長い読みで、ブロックの形または辺のあり・なしが決まる。",
        "A long reading determines the block or edge."
    ),
];
pub fn techniques() -> &'static [TechniqueInfo] {
    INFO
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Conflict {
    Number,
    Size,
    Partner,
    Shape,
    Deadend,
}
type Marks = Vec<(usize, bool)>;
#[derive(Debug)]
struct Deduction {
    id: &'static str,
    marks: Marks,
    focus: Vec<usize>,
    assumed: Marks,
    rounds: Option<u8>,
    chain: Marks,
    candidates: Option<u32>,
    partial: bool,
    depth: Option<u32>,
    search_nodes: u64,
    search_work: u64,
    proof_reused: bool,
    proof_block: bool,
    shapes: Vec<crate::ShapeInfo>,
    shape_count: usize,
    shape_size: Option<usize>,
    shape_numbered: Option<bool>,
    shape_copied: Option<bool>,
}
impl Deduction {
    fn new(id: &'static str, marks: Marks, focus: Vec<usize>) -> Self {
        Self {
            id,
            marks,
            focus,
            assumed: Vec::new(),
            rounds: None,
            chain: Vec::new(),
            candidates: None,
            partial: false,
            depth: None,
            search_nodes: 0,
            search_work: 0,
            proof_reused: false,
            proof_block: false,
            shapes: Vec::new(),
            shape_count: 0,
            shape_size: None,
            shape_numbered: None,
            shape_copied: None,
        }
    }
}
struct Budget {
    work: u64,
    limit: u64,
}
impl Budget {
    fn spend(&mut self, n: usize) -> bool {
        if n as u64 > self.limit.saturating_sub(self.work) {
            self.work = self.limit;
            false
        } else {
            self.work += n as u64;
            true
        }
    }
    fn exhausted(&self) -> bool {
        self.work >= self.limit
    }
}
// Every distinct numbered size in a connected possible region reserves
// at least that many cells of each color. If another block of the same
// size cannot fit in the slack, all clues of that size belong together.
struct Allocation {
    regions: Vec<usize>,
    slack: Vec<usize>,
    numbered: Vec<std::collections::BTreeMap<usize, Vec<usize>>>,
    impossible: bool,
}
impl Allocation {
    fn build(b: &Board<'_>) -> Self {
        let (regions, cells) = b.p.groups(|_, _, e| b.walls[e] != Some(true));
        let mut slack = Vec::new();
        let mut numbered = Vec::new();
        let mut impossible = false;
        for cells in cells {
            let mut sizes = std::collections::BTreeMap::<usize, Vec<usize>>::new();
            let gray = cells.iter().filter(|&&i| b.p.gray()[i]).count();
            for &i in &cells {
                if let Some(n) = b.numbers[b.ids[i]] {
                    sizes.entry(n).or_default().push(i);
                }
            }
            let capacity = gray.min(cells.len() - gray);
            let reserved = sizes.keys().copied().sum::<usize>();
            impossible |= reserved > capacity;
            slack.push(capacity.saturating_sub(reserved));
            numbered.push(sizes);
        }
        Self {
            regions,
            slack,
            numbered,
            impossible,
        }
    }
    fn slack(&self, i: usize) -> usize {
        self.slack[self.regions[i]]
    }
    fn forced(&self, i: usize, size: usize) -> Option<&[usize]> {
        self.numbered[self.regions[i]].get(&size).map(Vec::as_slice)
    }
}
struct Board<'a> {
    p: &'a Puzzle,
    walls: &'a [Option<bool>],
    ids: Vec<usize>,
    blocks: Vec<Vec<usize>>,
    numbers: Vec<Option<usize>>,
    counts: Vec<[usize; 2]>,
    separated: Vec<Vec<usize>>,
    allocation: std::cell::OnceCell<Allocation>,
}
impl<'a> Board<'a> {
    fn new(p: &'a Puzzle, walls: &'a [Option<bool>]) -> Result<Self, Conflict> {
        let (ids, blocks) = p.groups(|_, _, e| walls[e] == Some(false));
        let mut numbers = Vec::new();
        let mut counts = Vec::new();
        for block in &blocks {
            let mut number = None;
            let mut count = [0; 2];
            for &i in block {
                count[p.gray()[i] as usize] += 1;
                if let Some(n) = p.clues()[i].size() {
                    if number.is_some_and(|m| m != n) {
                        return Err(Conflict::Number);
                    }
                    number = Some(n);
                }
            }
            if number.is_some_and(|n| count.iter().any(|&c| c > n)) {
                return Err(Conflict::Number);
            }
            numbers.push(number);
            counts.push(count);
        }
        let mut separated = vec![Vec::new(); blocks.len()];
        for (e, &(a, b)) in p.edges().iter().enumerate() {
            if walls[e] == Some(true) {
                if ids[a] == ids[b] {
                    return Err(Conflict::Deadend);
                }
                separated[ids[a]].push(ids[b]);
                separated[ids[b]].push(ids[a]);
            }
        }
        for neighbors in &mut separated {
            neighbors.sort_unstable();
            neighbors.dedup();
        }
        Ok(Self {
            p,
            walls,
            ids,
            blocks,
            numbers,
            counts,
            separated,
            allocation: std::cell::OnceCell::new(),
        })
    }
    fn allocation(&self) -> &Allocation {
        self.allocation.get_or_init(|| Allocation::build(self))
    }
    fn boundary(&self, k: usize) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        self.blocks[k].iter().flat_map(move |&a| {
            self.p.adjacent[a]
                .iter()
                .filter_map(move |&(b, e)| (self.ids[b] != k).then_some((a, b, e)))
        })
    }
    fn compatible(&self, k: usize, i: usize) -> bool {
        self.separated[k].binary_search(&self.ids[i]).is_err()
            && self.numbers[k].is_none_or(|n| self.numbers[self.ids[i]].is_none_or(|m| n == m))
    }
    fn reach(&self, k: usize, color: bool, start: &[usize]) -> Vec<usize> {
        let mut seen = vec![false; self.p.len()];
        let mut q = Vec::new();
        for &i in start {
            if !seen[i] {
                seen[i] = true;
                q.push(i)
            }
        }
        let mut head = 0;
        while head < q.len() {
            let i = q[head];
            head += 1;
            for &(j, e) in &self.p.adjacent[i] {
                if !seen[j]
                    && self.walls[e] != Some(true)
                    && self.p.gray()[j] == color
                    && self.compatible(k, j)
                {
                    seen[j] = true;
                    q.push(j)
                }
            }
        }
        q.sort_unstable();
        q
    }
    fn fixed_color(&self, k: usize, color: bool) -> Vec<usize> {
        self.blocks[k]
            .iter()
            .copied()
            .filter(|&i| self.p.gray()[i] == color)
            .collect()
    }
    fn incomplete(&self, k: usize) -> bool {
        let [a, b] = self.counts[k];
        a == 0 || b == 0 || a != b || self.numbers[k].is_some_and(|n| a != n)
    }
}
fn direct(
    p: &Puzzle,
    walls: &[Option<bool>],
    tier: u8,
    budget: &mut Budget,
    cache: &mut shape_list::Cache,
    full_shapes: bool,
) -> Result<Option<Deduction>, Conflict> {
    if !budget.spend(p.len() + p.edge_count()) {
        return Ok(None);
    }
    let b = Board::new(p, walls)?;
    if let Some(d) = number_differ::find(&b) {
        return Ok(Some(d));
    }
    if let Some(d) = same_block::find(&b)? {
        return Ok(Some(d));
    }
    if let Some(d) = color_full::find(&b) {
        return Ok(Some(d));
    }
    if let Some(d) = block_done::find(&b)? {
        return Ok(Some(d));
    }
    if let Some(d) = one_exit::find(&b)? {
        return Ok(Some(d));
    }
    if tier >= 2 {
        if let Some(d) = leftover::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = need_partner::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = two_tiles::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = reach::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = size_match::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = color_balance::find(&b, budget)? {
            return Ok(Some(d));
        }
    }
    if tier >= 3 {
        if let Some(d) = clue_join::find(&b, budget)? {
            return Ok(Some(d));
        }
        if let Some(d) = clue_packing::find(&b, budget)? {
            return Ok(Some(d));
        }
    }
    if tier >= 4 {
        if let Some(d) = partner_matching::find(&b, budget, cache)? {
            return Ok(Some(d));
        }
    }
    if tier >= 2 {
        if let Some(d) = shape_list::find(&b, budget, cache, full_shapes, tier)? {
            return Ok(Some(d));
        }
    }
    Ok(None)
}
pub fn solve(p: &Puzzle, limits: &Limits) -> Solved {
    let mut out = Solved {
        state: State::Stuck,
        steps: Vec::new(),
        walls: vec![None; p.edge_count()],
        tier: 0,
        work: 0,
        shape_attempts: 0,
        shape_cutoffs: 0,
        partial_attempts: 0,
        partial_cutoffs: 0,
        cutoff_types: Vec::new(),
        long_read_nodes: 0,
        long_read_work: 0,
        long_read_legacy_nodes: 0,
        long_read_catalog_nodes: 0,
        long_read_catalog_checks: 0,
        long_read_branch_nodes: 0,
    };
    // One scan of the board costs in proportion to its cells, and so does the
    // number of steps: a large board gets an allowance that grows with the
    // square of the cells. The long reading is far too slow there.
    let large = p.len() > 900;
    if large && limits.large_work == 0 {
        return out;
    }
    let mut budget = Budget {
        work: 0,
        limit: if large {
            (p.len() as u64).pow(2).saturating_mul(limits.large_work)
        } else {
            limits.total_work
        },
    };
    let mut cache = shape_list::Cache::new(p);
    // A scan of a larger board costs more per reading round. Reserve
    // the larger default trial allowance for boards up to 100 cells.
    let trial_work = if p.len() > 100 {
        limits.trial_work / 30 * 17 + limits.trial_work % 30 * 17 / 30
    } else {
        limits.trial_work
    };
    let mut tier = 1;
    let mut last_work = 0;
    let mut light_work = 0;
    let mut geometry = None;
    let mut long = long_read::LongRead::default();
    loop {
        if out.walls.iter().all(Option::is_some) {
            let final_walls: Vec<_> = out.walls.iter().map(|v| v.unwrap()).collect();
            out.state =
                if Board::new(p, &out.walls).is_ok() && check_solution(p, &final_walls).is_ok() {
                    State::Solved
                } else {
                    State::Broken
                };
            break;
        }
        let ordinary = !budget.exhausted()
            && tier <= limits.max_tier.min(7)
            && (!long.ready(&out.walls) || tier <= 2);
        // Once a long reading has made progress, basic techniques still
        // get a turn even if the ordinary budget was exhausted.
        let light = !ordinary && tier <= 2 && (long.nodes > 0 || long.work > 0);
        let mut result = if light {
            let mut local = Budget {
                work: 0,
                limit: 2_000_000,
            };
            let result = direct(p, &out.walls, tier, &mut local, &mut cache, false);
            light_work += local.work;
            result
        } else if ordinary && tier <= 5 {
            direct(p, &out.walls, tier, &mut budget, &mut cache, true)
        } else {
            Ok(None)
        };
        if ordinary && matches!(result, Ok(None)) && tier == 5 && p.len() <= 400 {
            let g = geometry.get_or_insert_with(|| crate::moves::Geometry::new(p));
            let mut local = Budget {
                work: 0,
                limit: 2_000_000.min(budget.limit - budget.work),
            };
            result = partner_moves::find(p, &out.walls, g, &mut local);
            budget.work += local.work;
        }
        if ordinary && matches!(result, Ok(None)) && tier == 6 && p.len() <= 400 && trial_work > 0 {
            let g = geometry.get_or_insert_with(|| crate::moves::Geometry::new(p));
            let mut local = Budget {
                work: 0,
                limit: 2_000_000
                    .min(trial_work / 10)
                    .min(budget.limit - budget.work),
            };
            result = partner_moves::trial(p, &out.walls, g, &mut local);
            budget.work += local.work;
        }
        if ordinary && matches!(result, Ok(None)) && tier >= 4 && !budget.exhausted() {
            if tier >= 6 && trial_work == 0 {
                break;
            }
            let mut trial_budget = Budget {
                work: 0,
                limit: (if tier == 4 {
                    250_000
                } else if tier == 5 {
                    500_000
                } else {
                    trial_work / 2
                })
                .min(budget.limit - budget.work),
            };
            result = if tier <= 5 {
                read::find(p, &out.walls, tier, &mut trial_budget, &cache)
            } else {
                trial::find(p, &out.walls, tier, &mut trial_budget, &cache)
            };
            budget.work += trial_budget.work;
        }
        if matches!(result, Ok(None)) && ((!ordinary && (!light || tier == 2)) || tier == 7) {
            if large
                || limits.max_tier < 7
                || trial_work == 0
                || limits.long_read_nodes == 0
                || limits.long_read_work == 0
                || limits.total_work == 0
            {
                break;
            }
            let Some(d) = long.find(p, &out.walls, limits, &cache) else {
                break;
            };
            result = Ok(Some(d));
        }
        match result {
            Err(_) => {
                out.state = State::Broken;
                break;
            }
            Ok(None) => tier += 1,
            Ok(Some(mut d)) => {
                d.marks.sort_unstable();
                d.marks.dedup();
                let info = INFO.iter().find(|info| info.id == d.id).unwrap();
                let mut step = Step {
                    technique: info.id,
                    tier: info.tier,
                    wall: Vec::new(),
                    open: Vec::new(),
                    focus: d.focus,
                    assumed: d.assumed,
                    rounds: d.rounds,
                    chain: d.chain,
                    work: budget.work + light_work + long.ordering_work - last_work,
                    candidates: d.candidates,
                    partial: d.partial,
                    depth: d.depth,
                    search_nodes: d.search_nodes,
                    search_work: d.search_work,
                    proof_reused: d.proof_reused,
                    proof_block: d.proof_block,
                    shapes: d.shapes,
                    shape_count: d.shape_count,
                    shape_size: d.shape_size,
                    shape_numbered: d.shape_numbered,
                    shape_copied: d.shape_copied,
                };
                step.focus.sort_unstable();
                step.focus.dedup();
                for (e, value) in d.marks {
                    if out.walls[e].is_none() {
                        out.walls[e] = Some(value);
                        if value {
                            step.wall.push(e)
                        } else {
                            step.open.push(e)
                        }
                    }
                }
                if step.wall.is_empty() && step.open.is_empty() {
                    break;
                }
                out.tier = out.tier.max(step.tier);
                out.steps.push(step);
                last_work = budget.work + light_work + long.ordering_work;
                tier = 1;
            }
        }
    }
    out.work = budget.work + light_work + long.ordering_work;
    out.long_read_nodes = long.nodes;
    out.long_read_work = long.work;
    out.long_read_legacy_nodes = long.legacy_nodes;
    out.long_read_catalog_nodes =
        long.catalog_units - long.catalog_checks * p.len().div_ceil(32) as u64;
    out.long_read_catalog_checks = long.catalog_checks;
    out.long_read_branch_nodes = long.nodes - long.legacy_nodes - long.catalog_units;
    out.shape_attempts = cache.attempts;
    out.shape_cutoffs = cache.cutoffs;
    out.partial_attempts = cache.partial_attempts;
    out.partial_cutoffs = cache.partial_cutoffs;
    out.cutoff_types = cache.cutoff_types.into_iter().collect();
    out
}
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub state: State,
    pub tier: u8,
    pub steps: usize,
    pub technique_counts: Vec<usize>,
    pub technique_edges: Vec<usize>,
    pub tier_counts: [usize; 7],
    pub trials: usize,
    pub nested_trials: usize,
    pub long_reads: usize,
    pub long_read_proofs: usize,
    pub long_read_edges: usize,
    pub long_read_nodes: u64,
    pub long_read_work: u64,
    pub long_read_legacy_nodes: u64,
    pub long_read_catalog_nodes: u64,
    pub long_read_catalog_checks: u64,
    pub long_read_branch_nodes: u64,
    pub work: u64,
    pub max_step_work: u64,
    pub candidate_total: u64,
    pub candidate_max: u32,
    pub max_shape_size: usize,
    pub max_shape_count: usize,
    pub shape_kind_total: usize,
    pub multi_shape_steps: usize,
    pub many_shape_steps: usize,
    pub large_shape_steps: usize,
    pub candidate_log_sum: f64,
    pub many_placement_steps: usize,
    pub very_many_placement_steps: usize,
    pub single_shape_candidate_max: u32,
    pub unnumbered_shape_steps: usize,
    pub paired_shape_steps: usize,
    pub leftover_shape_steps: usize,
    pub complex_shape_steps: usize,
    pub shape_attempts: u64,
    pub shape_cutoffs: u64,
    pub partial_attempts: u64,
    pub partial_cutoffs: u64,
    pub cutoff_types: Vec<([usize; 4], u64)>,
    pub w: usize,
    pub h: usize,
    pub cells: usize,
    pub edges: usize,
    pub gray: usize,
    pub numbers: usize,
    pub unknowns: usize,
    pub max_number: u32,
    pub mean_number: f64,
    pub ones: usize,
    pub color_contacts: usize,
    pub color_groups: usize,
    pub max_color_group: usize,
    pub tier1_edges: usize,
    pub tier2_prefix_edges: usize,
    pub tier3_prefix_edges: usize,
    pub partial_steps: usize,
    pub partial_edges: usize,
    pub max_partial_depth: u32,
    pub read_rounds: [usize; 3],
}
pub fn summary(p: &Puzzle, s: &Solved) -> Summary {
    use crate::Clue;
    let numbers: Vec<_> = p
        .clues()
        .iter()
        .filter_map(|c| {
            if let Clue::Number(n) = c {
                Some(*n)
            } else {
                None
            }
        })
        .collect();
    let (_, groups) = p.groups(|a, b, _| p.gray()[a] == p.gray()[b]);
    let mut out = Summary {
        state: s.state,
        tier: s.tier,
        steps: s.steps.len(),
        technique_counts: vec![0; INFO.len()],
        technique_edges: vec![0; INFO.len()],
        tier_counts: [0; 7],
        trials: 0,
        nested_trials: 0,
        long_reads: 0,
        long_read_proofs: 0,
        long_read_edges: 0,
        long_read_nodes: s.long_read_nodes,
        long_read_work: s.long_read_work,
        long_read_legacy_nodes: s.long_read_legacy_nodes,
        long_read_catalog_nodes: s.long_read_catalog_nodes,
        long_read_catalog_checks: s.long_read_catalog_checks,
        long_read_branch_nodes: s.long_read_branch_nodes,
        work: s.work,
        max_step_work: 0,
        candidate_total: 0,
        candidate_max: 0,
        max_shape_size: 0,
        max_shape_count: 0,
        shape_kind_total: 0,
        multi_shape_steps: 0,
        many_shape_steps: 0,
        large_shape_steps: 0,
        candidate_log_sum: 0.0,
        many_placement_steps: 0,
        very_many_placement_steps: 0,
        single_shape_candidate_max: 0,
        unnumbered_shape_steps: 0,
        paired_shape_steps: 0,
        leftover_shape_steps: 0,
        complex_shape_steps: 0,
        shape_attempts: s.shape_attempts,
        shape_cutoffs: s.shape_cutoffs,
        partial_attempts: s.partial_attempts,
        partial_cutoffs: s.partial_cutoffs,
        cutoff_types: s.cutoff_types.clone(),
        w: p.w(),
        h: p.h(),
        cells: p.len(),
        edges: p.edge_count(),
        gray: p.gray().iter().filter(|&&g| g).count(),
        numbers: numbers.len(),
        unknowns: p.clues().iter().filter(|&&c| c == Clue::Unknown).count(),
        max_number: numbers.iter().copied().max().unwrap_or(0),
        mean_number: numbers.iter().map(|&n| f64::from(n)).sum::<f64>()
            / numbers.len().max(1) as f64,
        ones: numbers.iter().filter(|&&n| n == 1).count(),
        color_contacts: p
            .edges()
            .iter()
            .filter(|&&(a, b)| p.gray()[a] != p.gray()[b])
            .count(),
        color_groups: groups.len(),
        max_color_group: groups.iter().map(Vec::len).max().unwrap_or(0),
        tier1_edges: 0,
        tier2_prefix_edges: 0,
        tier3_prefix_edges: 0,
        partial_steps: 0,
        partial_edges: 0,
        max_partial_depth: 0,
        read_rounds: [0; 3],
    };
    let mut basic = true;
    let mut highest = 0;
    for step in &s.steps {
        let i = INFO.iter().position(|t| t.id == step.technique).unwrap();
        let n = step.wall.len() + step.open.len();
        out.technique_counts[i] += 1;
        out.technique_edges[i] += n;
        out.tier_counts[step.tier as usize - 1] += 1;
        highest = highest.max(step.tier);
        if highest <= 2 {
            out.tier2_prefix_edges += n;
        }
        if highest <= 3 {
            out.tier3_prefix_edges += n;
        }
        if step.partial && !matches!(step.technique, "partner_moves" | "long_read") {
            out.partial_steps += 1;
            out.partial_edges += n;
            out.max_partial_depth = out.max_partial_depth.max(step.depth.unwrap_or(0));
        }
        if let Some(n) = step.candidates.filter(|_| !step.partial) {
            out.candidate_total += u64::from(n);
            out.candidate_max = out.candidate_max.max(n);
            out.max_shape_count = out.max_shape_count.max(step.shape_count);
            out.shape_kind_total += step.shape_count;
            out.multi_shape_steps += usize::from(step.shape_count >= 2);
            out.many_shape_steps += usize::from(step.shape_count >= 4);
            out.large_shape_steps += usize::from(step.shape_size.unwrap_or(0) >= 6);
            out.candidate_log_sum += f64::from(n).ln_1p();
            out.many_placement_steps += usize::from(n >= 8);
            out.very_many_placement_steps += usize::from(n >= 17);
            if step.shape_count == 1 {
                out.single_shape_candidate_max = out.single_shape_candidate_max.max(n);
            }
            out.max_shape_size = out.max_shape_size.max(step.shape_size.unwrap_or(0));
            out.unnumbered_shape_steps += usize::from(step.shape_numbered == Some(false));
            out.paired_shape_steps +=
                usize::from(matches!(step.technique, "shape_pair" | "shape_chain"));
            out.leftover_shape_steps += usize::from(matches!(
                step.technique,
                "leftover_shape" | "leftover_clues"
            ));
            out.complex_shape_steps += usize::from(matches!(
                step.technique,
                "shape_many" | "shape_unclued" | "shape_deep"
            ));
        }
        out.max_step_work = out.max_step_work.max(step.work);
        out.trials += usize::from(step.tier == 6);
        out.nested_trials += usize::from(step.technique == "nested_trial");
        if step.technique == "long_read" {
            out.long_reads += 1;
            out.long_read_proofs += usize::from(!step.proof_reused);
            out.long_read_edges += n;
        }
        if let Some(r) = step.rounds {
            out.read_rounds[usize::from(r.saturating_sub(1).min(2))] += 1
        }
        basic &= step.tier == 1;
        if basic {
            out.tier1_edges += n
        }
    }
    out
}
