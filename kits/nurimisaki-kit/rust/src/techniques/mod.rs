mod area_square;
mod black_exists;
mod cape_exit;
mod closed_area;
pub(crate) mod corner_capes;
pub(crate) mod gates;
pub(crate) mod hole;
mod local_cases;
mod not_cape;
pub(crate) mod number_shape;
pub(crate) mod read;
mod run_end;
mod sight;
mod sight_cases;
mod sight_chain;
mod sight_overlap;
mod square;
pub(crate) mod three_square;
pub(crate) mod trial;
mod white_cut;
pub(crate) mod white_extension;

use crate::{board::Geometry, solver::Step, Clue};

pub(crate) const OPEN: u8 = 0;
pub(crate) const WHITE: u8 = 1;
pub(crate) const BLACK: u8 = 2;
pub(crate) type Mark = (usize, u8);
pub(crate) type Pattern = Vec<Mark>;
pub(crate) type Scan = Result<(), ()>;
type Apply = fn(&Geometry<'_>, &mut Context<'_>) -> Scan;

#[derive(Clone, Copy, Debug)]
pub struct TechniqueInfo {
    pub id: &'static str,
    pub tier: u8,
    pub name_ja: &'static str,
    pub name_en: &'static str,
    pub text_ja: &'static str,
    pub text_en: &'static str,
}

macro_rules! info {
    ($id:ident,$tier:literal,$ja:literal,$en:literal,$text:literal,$eng:literal) => {
        TechniqueInfo {
            id: stringify!($id),
            tier: $tier,
            name_ja: $ja,
            name_en: $en,
            text_ja: $text,
            text_en: $eng,
        }
    };
}

const INFO: &[TechniqueInfo] = &[
    info!(
        cape_exit,
        1,
        "岬の出口",
        "Cape exit",
        "丸は岬なので、白い隣はちょうど 1 つです。出口が決まれば残りの隣は黒、残りが 1 つならそこが出口です。",
        "A circle is a cape, so exactly one neighbour is white. Once the exit is known the other neighbours are black; if only one candidate remains, it is the exit."
    ),
    info!(
        square,
        1,
        "2×2",
        "2×2",
        "2×2 に同じ色が 3 マスあれば、残りの 1 マスは反対の色です。",
        "When three cells of a 2×2 share a colour, the fourth takes the other colour."
    ),
    info!(
        not_cape,
        1,
        "行き止まりを作らない",
        "No dead end",
        "丸のない白マスは行き止まりにできません。白い隣が 2 つ以上要ります。",
        "A white cell without a circle cannot be a dead end; it needs at least two white neighbours."
    ),
    info!(
        sight,
        1,
        "数字の長さ",
        "Number length",
        "出口の向きが決まった数字は、丸を含めて数字の分だけ白が続き、その先は黒です。",
        "Once a numbered circle's exit is known, the white run has exactly that many cells including the circle, and the next cell is black."
    ),
    info!(
        black_exists,
        1,
        "黒マスが必要",
        "A black cell is needed",
        "黒マスは 1 つ以上要ります。",
        "The board needs at least one black cell."
    ),
    info!(
        sight_cases,
        2,
        "岬からの見通し",
        "Sight from a cape",
        "丸の出口の向きを全部調べ、成り立つどの向きでも同じ色になるマスを決めます。",
        "Check every exit direction of a circle and fix the cells that take the same colour in all directions that work."
    ),
    info!(
        run_end,
        2,
        "伸びた先で曲がる",
        "Turn at the end",
        "数字から伸びた白の終点は、先が黒なので横へ曲がります。",
        "The last cell of a numbered run has black ahead, so the white path turns sideways there."
    ),
    info!(
        closed_area,
        3,
        "閉じた区画",
        "Closed area",
        "黒や丸に囲まれて白地につながれないマスは黒です。丸は岬（行き止まり）なので、白地は丸を通り抜けてはつながれません。",
        "Cells enclosed by black cells and circles that cannot reach the white area are black. A circle is a cape, a dead end, so the white area cannot connect through it."
    ),
    info!(
        white_cut,
        3,
        "白地のつなぎ目",
        "White connection",
        "黒にすると白地が分かれてしまうマスは白です。丸は岬（行き止まり）なので、白地は丸を通り抜けてはつながれません。",
        "A cell that would split the white area if black must be white. A circle is a cape, a dead end, so the white area cannot connect through it."
    ),
    info!(
        area_square,
        3,
        "区画の出口",
        "Area exit",
        "出口をふさぐと中が全部黒になり、黒の 2×2 ができてしまう区画は、出口が白です。丸は出口になりません。",
        "If closing the exit would turn an area all black and create a black 2×2, the exit is white. A circle is not an exit."
    ),
    info!(
        blockade,
        4,
        "封鎖",
        "Blockade",
        "丸のない白マスは、2 方向以上に白が伸びます。出口が 1 つ以下の白マスができる置き方はできません。",
        "A white cell without a circle extends in at least two directions. A placement that leaves a white cell with at most one exit is forbidden."
    ),
    info!(
        cup,
        4,
        "禁止形（カップ・N・T）",
        "Forbidden shape (cup, N, T)",
        "黒マスや壁に狭く囲まれたマスは、黒で埋まります。埋まった結果、黒の 2×2 ができる置き方はできません。",
        "Cells tightly enclosed by black cells or walls fill in with black. A placement that would fill in a black 2×2 is forbidden."
    ),
    info!(
        hollow,
        4,
        "くぼみ",
        "Hollow",
        "丸のない白マスは、2 方向以上に白が伸びます。伸びた結果、白の 2×2 ができる置き方はできません。",
        "A white cell without a circle extends in at least two directions. A placement that would extend into a white 2×2 is forbidden."
    ),
    info!(
        cape_hit,
        4,
        "岬にぶつかる",
        "Running into a cape",
        "丸は岬で、白い隣はちょうど 1 つです。丸の隣に白が 2 つ並ぶ・出口が無くなる・数字が合わなくなる置き方はできません。",
        "A circle is a cape with exactly one white neighbour. A placement that gives it two white neighbours, leaves it without an exit or violates its number is forbidden."
    ),
    info!(
        cape_pair,
        4,
        "岬のペア",
        "Cape pair",
        "丸の隣は 3 マスが黒なので、隣を 2 マスずつの組に分けると、どちらかの組は両方黒です。片方の組を両方黒にすると成り立たないので、もう片方の組が黒に決まります。",
        "Three neighbours of a circle are black, counting walls as black. Split the four directions into two pairs. If one pair cannot be entirely black, the other pair must be black."
    ),
    info!(
        short_read,
        5,
        "短い読み",
        "Short lookahead",
        "破線のマスを仮に置いて簡単な手を 2〜3 回進めると、黒や白の 2×2・行き止まりの白マス・岬にならない丸のどれかができてしまいます。",
        "Assuming the dashed cells' colours and applying two or three rounds of simple deductions creates a black or white 2×2, a white dead end or an invalid cape."
    ),
    info!(
        sight_overlap,
        5,
        "見通しの重なり",
        "Overlapping sights",
        "2 つの丸の出口の向きの組を比べ、両立するどの組でも同じ色になるマスを決めます。",
        "Compare the exit directions of two circles and fix the cells that take the same colour in every compatible pair."
    ),
    info!(
        sight_chain,
        5,
        "見通しの連鎖",
        "Sight chain",
        "ほかの丸と両立しなくなった出口の向きを、丸から丸へ順に除いていきます。",
        "Remove exit directions that no longer fit another circle, passing the effect from circle to circle."
    ),
    info!(
        local_cases,
        5,
        "小さな範囲の塗り分け",
        "Small-area colourings",
        "小さな範囲の塗り方を全部並べ、成り立つどの塗り方でも同じ色になるマスを決めます。",
        "List every colouring of a small area and fix the cells that take the same colour in all colourings that work."
    ),
    info!(
        trial,
        6,
        "仮置き",
        "Trial",
        "1 マスを黒・白の両方で試します。片方が矛盾すればもう片方に決まり、どちらでも同じ色になるマスも決まります。",
        "Try one cell as black and as white. If one side fails the other is fixed, and cells that end up the same either way are fixed too."
    ),
    info!(
        nested_trial,
        7,
        "入れ子の仮置き",
        "Nested trial",
        "仮置きの中で、さらに読みや仮置きを使います。",
        "Use additional lookahead or trials inside a trial."
    ),
    info!(
        case_split,
        8,
        "場合分け",
        "Case analysis",
        "仮定した色から場合分けを繰り返し、すべての場合が矛盾するため反対の色に決まります。",
        "Split into cases under an assumption. If every case contradicts the rules, the opposite colour is forced."
    ),
    info!(
        hole_two,
        1,
        "幅2の穴埋め",
        "Two-cell pocket",
        "丸のない幅2の穴に白が入ると、行き止まりを避けるために白の2×2ができます。穴を2マスとも黒にします。",
        "Either white cell would force both cells and both exits white, making a white 2×2. Fill the pocket black."
    ),
    info!(
        white_bend, 1, "白の伸び先と白四角", "Forced white square",
        "ここが白なら両側に伸びて対角の白と白い2×2を作るため、黒にします。",
        "Both exits would be white and complete a white square. Mark the cell black."
    ),
    info!(
        double_hit, 1, "岬への二重の当たり", "Two forced cape exits",
        "ここが白なら両側に伸びて対角の岬に2方向から当たるため、黒にします。",
        "Both exits would touch the same cape. Mark the cell black."
    ),
    info!(
        unavoidable_hit, 1, "岬に必ず当たる白", "Unavoidable cape contact",
        "この白は対角の岬の隣を避けて2方向には伸びられません。岬の出口を両者に共通する隣に絞り、それ以外を黒にします。",
        "This white cell needs two exits. At least one touches the cape, ruling out all non-shared cape exits."
    ),
    info!(
        number_wall, 2, "数字と壁の距離", "Number near a wall",
        "壁との間が1マスなら③以上で壁沿いに黒が3つ並びます。間が2マスなら正面が白で、④以上では壁沿いに左右にも伸びます。",
        "With one intervening cell, a clue of at least three forces three blacks on the wall. With two, the facing cell is white and extends both ways for four or more."
    ),
    info!(
        number_diagonal, 2, "対角の③以上", "Diagonal numbers",
        "3×3の対角に③以上があると、残りの角を黒にすれば中央から反対側へ白の2×2ができます。",
        "With clues of at least three on opposite corners of a 3×3, black at either other corner forces a white square."
    ),
    info!(
        three_turn, 2, "壁際の③の曲がり先", "Turn beside a three",
        "壁沿いに伸びる③は終点から内側へ曲がります。他の出口でも2×2と行き止まりを避けるため同じ白が必要です。",
        "A three running along a wall turns inward at its end. Other exits require the same white cells to avoid squares and dead ends."
    ),
    info!(
        three_square, 2, "③の正方形", "Square of threes",
        "③が4つ作る正方形の2通りに共通する色を取り、片方が消えれば残りを確定します。",
        "Keep shared marks of the two orientations, or the surviving orientation."
    ),
    info!(
        three_partial, 2, "③が3つの正方形", "Three threes and a cape",
        "③が3つなら残る岬のすぐ外側が黒です。",
        "With three threes, block the outward exit of the fourth cape."
    ),
    info!(
        corner_capes, 2, "角の4岬", "Four capes around a corner",
        "4つの岬が角の白の通り道を制限します。白の分断と行き止まり、同色の2×2を避けると黒3マスと白2マスが決まります。",
        "Four capes restrict the paths out of the corner. Connectivity, degrees and the square rule force three black and two white cells."
    ),
    info!(
        corner_inset, 2, "角の内側の岬", "Inset cape near a corner",
        "角側の2方向を閉じると、行き止まりを避けた結果、角に黒の2×2ができます。外側の2方向を黒にします。",
        "Closing both exits toward the corner forces a black square. Block the exits away from the corner."
    ),
    info!(
        corner_pair, 2, "角を囲む2岬", "Two capes enclosing a corner",
        "壁側に出ると2つの岬が角の白を分断します。隣の辺にも近くに岬があれば、その方向も閉じます。",
        "An exit toward the wall traps white cells between the two capes. A nearby cape on the other wall can block a second exit."
    ),
    info!(
        corner_wall, 2, "角から2マスの壁際の岬", "Wall cape two cells from a corner",
        "壁沿いに角から離れると、角の行き止まりを避けられず同色の2×2ができます。",
        "Following the wall away from the corner forces a monochromatic square."
    ),
    info!(
        corner_near, 2, "角近くの内側の岬", "Inset cape one step from the corner square",
        "角側の2方向を閉じると角に同色の2×2ができるため、外側の出口を閉じます。",
        "Closing both exits toward the corner forces a monochromatic square. Block the outward exits."
    ),
    info!(
        corner_diagonal, 2, "角から対角の2岬", "Diagonal capes at a corner",
        "角の岬の出口がどちらでも、対角の岬は角側にしか出られません。",
        "Either exit of the corner cape forces the diagonal cape to point toward the corner."
    ),
    info!(required_gate, 3, "必須ゲート", "Required gate",
    "白地をつなぐために、この隙間を通ります。","This gap is required to connect the white regions."),
    info!(diagonal_gate, 5, "斜めの必須ゲート", "Required diagonal gate",
    "斜めの隙間を通る向きに共通する色を決めます。","Use marks common to all crossings of this diagonal gap."),
    info!(gate_escape,8,"行き止まりの隣室","Exits near a dead end",
    "行き止まりに接する部屋から出る経路に共通する色を決めます。","Keep colours shared by every possible exit near a dead end."),
    info!(gate_route,8,"必須部屋の接続","Connecting required rooms",
    "必須部屋をつなぐ経路に共通する色を決めます。","Keep colours shared by routes connecting the required rooms."),
];

pub fn techniques() -> &'static [TechniqueInfo] {
    &INFO[..hole::INDEX]
}

pub(crate) fn all_techniques() -> &'static [TechniqueInfo] {
    INFO
}

pub(crate) const LOCAL: &[(usize, Apply)] = &[
    (0, cape_exit::apply),
    (1, square::apply),
    (2, not_cape::apply),
    (3, sight::apply),
    (4, black_exists::apply),
    (hole::INDEX, hole::apply),
    (white_extension::INDEX, white_extension::apply),
    (three_square::INDEX, three_square::apply),
    (5, sight_cases::apply),
    (6, run_end::apply),
    (7, closed_area::apply),
    (8, white_cut::apply),
    (9, area_square::apply),
    // One scan finds the four one-round shapes in cell order, then cape pairs.
    (10, read::ahead),
    (15, read::short),
    (18, local_cases::apply),
    (16, sight_overlap::apply),
    (17, sight_chain::apply),
];

pub(crate) struct LocalCache {
    pub changed_at: Vec<usize>,
    pub rectangle_miss: Vec<usize>,
    pub sight_pairs: Vec<Vec<(usize, [u8; 4])>>,
}

impl LocalCache {
    pub fn new(n: usize) -> Self {
        Self {
            changed_at: vec![1; n],
            rectangle_miss: Vec::new(),
            sight_pairs: Vec::new(),
        }
    }

    pub fn update(&mut self, step: &Step, generation: usize) {
        for &i in step.black.iter().chain(&step.white) {
            self.changed_at[i] = generation;
        }
    }
}

pub(crate) struct Context<'a> {
    pub cells: &'a mut [u8],
    pub cache: Option<&'a mut LocalCache>,
    pub step: Option<Step>,
    index: usize,
}

impl<'a> Context<'a> {
    pub fn new(cells: &'a mut [u8], index: usize) -> Self {
        Self {
            cells,
            cache: None,
            step: None,
            index,
        }
    }

    // Record one deduction and leave the board ready for the next technique.
    pub fn emit(&mut self, marks: &[Mark], focus: &[usize]) -> Result<bool, ()> {
        // Keep the final trace replayable even when a puzzle has no solution.
        if !self.compatible(marks) {
            return Err(());
        }
        let mut black = Vec::new();
        let mut white = Vec::new();
        for &(i, color) in marks {
            match self.cells[i] {
                OPEN => {
                    self.cells[i] = color;
                    if color == BLACK {
                        black.push(i);
                    } else {
                        white.push(i);
                    }
                }
                c if c == color => {}
                _ => return Err(()),
            }
        }
        if !black.is_empty() || !white.is_empty() {
            black.sort_unstable();
            white.sort_unstable();
            let mut focus = focus.to_vec();
            focus.sort_unstable();
            focus.dedup();
            self.step = Some(Step {
                technique: INFO[self.index].id,
                tier: INFO[self.index].tier,
                black,
                white,
                focus,
                assumed: Vec::new(),
                end: None,
                pivot: None,
                rounds: None,
                depth: None,
                cases: None,
                chain: Vec::new(),
                work: 0,
            });
            return Ok(true);
        }
        Ok(false)
    }

    pub fn compatible(&self, marks: &[Mark]) -> bool {
        compatible(self.cells, marks)
    }
}

pub(crate) fn compatible(cells: &[u8], marks: &[Mark]) -> bool {
    marks
        .iter()
        .all(|&(i, c)| cells[i] == OPEN || cells[i] == c)
}

pub(crate) fn common<P: AsRef<[Mark]>>(patterns: &[P]) -> Pattern {
    patterns.first().map_or_else(Vec::new, |first| {
        first
            .as_ref()
            .iter()
            .copied()
            .filter(|m| patterns[1..].iter().all(|p| p.as_ref().contains(m)))
            .collect()
    })
}

// Each numbered circle has at most four straight-run patterns. The same
// representation handles an unnumbered circle's immediate exit.
pub(crate) fn patterns(g: &Geometry<'_>, i: usize) -> Vec<Pattern> {
    let n = match g.p.clues()[i] {
        Clue::Number(n) if n < 2 => return Vec::new(),
        Clue::Number(n) => usize::from(n),
        _ => 2,
    };
    let numbered = matches!(g.p.clues()[i], Clue::Number(_));
    let mut result = Vec::new();
    for dir in 0..4 {
        let mut marks = Vec::new();
        for (d, j) in g.neighbours[i].iter().enumerate() {
            if d != dir {
                if let Some(j) = *j {
                    marks.push((j, BLACK));
                }
            }
        }
        let mut end = i;
        let mut valid = true;
        for distance in 1..n {
            let Some(next) = g.neighbours[end][dir] else {
                valid = false;
                break;
            };
            end = next;
            if numbered && distance < n - 1 && g.p.clues()[end] != Clue::None {
                valid = false;
                break;
            }
            marks.push((end, WHITE));
        }
        if !valid {
            continue;
        }
        if numbered {
            if matches!(g.p.clues()[end],Clue::Number(m) if usize::from(m)!=n) {
                continue;
            }
            if let Some(j) = g.neighbours[end][dir] {
                marks.push((j, BLACK));
            }
        }
        if marks
            .iter()
            .any(|&(j, c)| c == BLACK && g.p.clues()[j] != Clue::None)
        {
            continue;
        }
        result.push(marks);
    }
    result
}

#[cfg(test)]
pub(crate) fn deduction(url: &str, fixed: &[(usize, u8)], index: usize) -> Step {
    let p = crate::puzzlink::parse(url).unwrap();
    let g = Geometry::new(&p);
    let mut b = vec![OPEN; p.len()];
    for &i in &g.circles {
        b[i] = WHITE;
    }
    for &(i, c) in fixed {
        b[i] = c;
    }
    let mut ctx = Context::new(&mut b, index);
    LOCAL.iter().find(|(i, _)| *i == index).unwrap().1(&g, &mut ctx).unwrap();
    ctx.step.unwrap()
}
