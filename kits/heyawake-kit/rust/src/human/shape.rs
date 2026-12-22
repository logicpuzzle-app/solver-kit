use crate::board::Board;

pub type Point = (i32, i32);

type Walls = [bool; 4];

/// 上・下・左・右の順。値 2 は 2 マス以上を表す。
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Margin(pub [i32; 4]);

impl Default for Margin {
    fn default() -> Self {
        Self([2; 4])
    }
}

impl Margin {
    pub(super) fn from_bounds(board: &Board, left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self([top, board.rows - 1 - bottom, left, board.cols - 1 - right].map(|n| n.min(2)))
    }

    fn walls(self) -> Walls {
        self.0.map(|n| n == 0)
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ShapeKey {
    pub a: i32,
    pub b: i32,
    pub n: i32,
    walls: Walls,
    /// 長方形は None。不定形では外接長方形内の行優先の在室ビット。
    pub cells: Option<Vec<bool>>,
    /// 部屋の中で途切れる太線(正規形での両端のマス座標)。
    pub borders: Vec<(Point, Point)>,
    pub margin: Margin,
}

#[derive(Clone, Copy)]
pub(super) struct Symmetry {
    transpose: bool,
    flip_x: bool,
    flip_y: bool,
}

impl Symmetry {
    fn dimensions(self, width: i32, height: i32) -> (i32, i32) {
        if self.transpose {
            (height, width)
        } else {
            (width, height)
        }
    }

    pub(super) fn point(self, (mut x, mut y): Point, width: i32, height: i32) -> Point {
        if self.transpose {
            (x, y) = (y, x);
        }
        let (width, height) = self.dimensions(width, height);
        if self.flip_x {
            x = width - 1 - x;
        }
        if self.flip_y {
            y = height - 1 - y;
        }
        (x, y)
    }

    pub(super) fn sides<T>(self, [mut top, mut bottom, mut left, mut right]: [T; 4]) -> [T; 4] {
        if self.transpose {
            (top, bottom, left, right) = (left, right, top, bottom);
        }
        if self.flip_x {
            std::mem::swap(&mut left, &mut right);
        }
        if self.flip_y {
            std::mem::swap(&mut top, &mut bottom);
        }
        [top, bottom, left, right]
    }

    fn margin(self, Margin(sides): Margin) -> Margin {
        Margin(self.sides(sides))
    }
}

impl ShapeKey {
    pub fn for_room(board: &Board, room_id: usize, n: i32) -> Self {
        Self::room_orientations(board, room_id, n).0
    }

    pub(super) fn room_orientations(
        board: &Board,
        room_id: usize,
        n: i32,
    ) -> (Self, Vec<Symmetry>) {
        let room = board.room(room_id);
        let bounds = room.bounds;
        let origin = (bounds.min_x, bounds.min_y);
        let size = (bounds.max_x + 1 - origin.0, bounds.max_y + 1 - origin.1);
        let margin = Margin::from_bounds(board, origin.0, origin.1, bounds.max_x, bounds.max_y);
        let mut borders = Vec::new();
        let local = |(x, y): Point| (x - origin.0, y - origin.1);
        for &index in &room.cells {
            let (x, y) = board.position(index);
            for (next, border) in [
                (
                    (x + 1, y),
                    x < bounds.max_x && board.has_vertical_border(x, y),
                ),
                (
                    (x, y + 1),
                    y < bounds.max_y && board.has_horizontal_border(x, y),
                ),
            ] {
                if border && board.room_id(board.index(next.0, next.1)) == room_id {
                    borders.push((local((x, y)), local(next)));
                }
            }
        }
        let cells =
            (room.cells.len() as i32 != size.0 * size.1 || !borders.is_empty()).then(|| {
                room.cells
                    .iter()
                    .map(|&i| local(board.position(i)))
                    .collect::<Vec<_>>()
            });
        Self::orientations(size, n, margin, cells.as_deref(), &borders)
    }

    pub(super) fn rectangle(size: Point, n: i32, margin: Margin) -> (Self, Vec<Symmetry>) {
        Self::orientations(size, n, margin, None, &[])
    }

    pub(super) fn footprint(size: Point, n: i32, cells: &[Point]) -> Self {
        Self::orientations(size, n, Margin::default(), Some(cells), &[]).0
    }

    fn orientations(
        (width, height): Point,
        n: i32,
        margin: Margin,
        cells: Option<&[Point]>,
        borders: &[(Point, Point)],
    ) -> (Self, Vec<Symmetry>) {
        let mut best = None;
        let mut orientations = Vec::new();
        for transpose in [false, true] {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let symmetry = Symmetry {
                        transpose,
                        flip_x,
                        flip_y,
                    };
                    let (b, a) = symmetry.dimensions(width, height);
                    if a > b {
                        continue;
                    }
                    let mut borders: Vec<_> = borders
                        .iter()
                        .map(|&(one, two)| {
                            let one = symmetry.point(one, width, height);
                            let two = symmetry.point(two, width, height);
                            (one.min(two), one.max(two))
                        })
                        .collect();
                    borders.sort_unstable();
                    let margin = symmetry.margin(margin);
                    let candidate = Self {
                        a,
                        b,
                        n,
                        walls: margin.walls(),
                        cells: cells.map(|cells| {
                            let mut bits = vec![false; (a * b) as usize];
                            for &cell in cells {
                                let (x, y) = symmetry.point(cell, width, height);
                                bits[(y * b + x) as usize] = true;
                            }
                            bits
                        }),
                        borders,
                        margin,
                    };
                    if best.as_ref().is_none_or(|old| candidate > *old) {
                        best = Some(candidate);
                        orientations.clear();
                        orientations.push(symmetry);
                    } else if best.as_ref() == Some(&candidate) {
                        orientations.push(symmetry);
                    }
                }
            }
        }
        (best.unwrap(), orientations)
    }

    pub fn place(&self) -> &'static str {
        if self.cells.is_some() {
            return "不定形";
        }
        match self.walls {
            [false, false, false, false] => "空中",
            [true, false, false, false] if self.a == self.b => "辺",
            [true, false, false, false] => "辺・寝",
            [false, false, true, false] => "辺・立",
            [true, false, true, false] => "角",
            [true, true, false, false] => "上下壁",
            [false, false, true, true] => "左右壁",
            [true, true, true, false] => "三方壁・短辺自由",
            [true, false, true, true] => "三方壁・長辺自由",
            [true, true, true, true] => "四方壁",
            _ => unreachable!("正規化されていない壁"),
        }
    }

    pub fn name(&self) -> String {
        let mut name = if let Some(cells) = &self.cells {
            let size = cells.iter().filter(|&&cell| cell).count();
            format!("不定形 {}in{size} マス", self.n)
        } else {
            format!("{}の {}in{}×{}", self.place(), self.n, self.a, self.b)
        };
        if self.margin.0.contains(&1) {
            name.push_str("・端まで 1");
        }
        name
    }

    /// より限定的な別名を優先する。四方固めは辺の中点がすべて白のときだけ。
    pub fn alias(&self, placements: Option<usize>, white_midpoints: bool) -> Option<&'static str> {
        if self.n == 0 {
            return Some("0 の部屋");
        }
        if self.cells.is_some() {
            return None;
        }
        match (self.n, self.a, self.b, self.place()) {
            (1, 1, 1, _) => Some("黒一点"),
            (n, 1, b, _) if n >= 2 && b == 2 * n - 1 => Some("飛び石定理"),
            (2, 2, 2, "角") => Some("砲台"),
            (3, 2, 3, "辺・寝") => Some("天地開闢"),
            (5, 3, 3, "空中") => Some("3×3 クロス"),
            (4, 3, 3, "角") => Some("角の白十字"),
            (4, 3, 3, "辺") => Some("かたつむり定理"),
            (4, 3, 3, _) if white_midpoints => Some("四方固め"),
            (21, 7, 7, "空中") => Some("打ち上げ花火 21"),
            (7, 3, 5, "空中") => Some("二段梯子"),
            (n, 2, b, _) if n >= 2 && b == n && placements == Some(2) => Some("市松の二択"),
            _ => None,
        }
    }

    pub(crate) fn json(&self) -> String {
        let [top, bottom, left, right] = self.walls;
        let [mt, mb, ml, mr] = self.margin.0;
        let extra = self.cells.as_ref().map_or_else(String::new, |cells| {
            let rows = cells
                .chunks(self.b as usize)
                .map(|row| {
                    format!(
                        "\"{}\"",
                        row.iter()
                            .map(|&cell| if cell { '1' } else { '0' })
                            .collect::<String>()
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let borders = self
                .borders
                .iter()
                .map(|&((x1, y1), (x2, y2))| format!("[[{x1},{y1}],[{x2},{y2}]]"))
                .collect::<Vec<_>>()
                .join(",");
            format!(",\"cells\":[{rows}],\"borders\":[{borders}]")
        });
        format!(
            "{{\"a\":{},\"b\":{},\"n\":{},\"walls\":{{\"top\":{top},\"bottom\":{bottom},\"left\":{left},\"right\":{right}}},\"margin\":{{\"top\":{mt},\"bottom\":{mb},\"left\":{ml},\"right\":{mr}}}{extra}}}",
            self.a, self.b, self.n,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permute(size: Point, margin: Margin, cells: Option<&[Point]>, borders: &[(Point, Point)]) {
        let (width, height) = size;
        let key = ShapeKey::orientations(size, 3, margin, cells, borders).0;
        for transpose in [false, true] {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let symmetry = Symmetry {
                        transpose,
                        flip_x,
                        flip_y,
                    };
                    let point = |p| symmetry.point(p, width, height);
                    let cells =
                        cells.map(|cells| cells.iter().copied().map(point).collect::<Vec<_>>());
                    let borders = borders
                        .iter()
                        .map(|&(p, q)| (point(p), point(q)))
                        .collect::<Vec<_>>();
                    assert_eq!(
                        key,
                        ShapeKey::orientations(
                            symmetry.dimensions(width, height),
                            3,
                            symmetry.margin(margin),
                            cells.as_deref(),
                            &borders,
                        )
                        .0
                    );
                }
            }
        }
    }

    #[test]
    fn twenty_rectangles_have_the_same_key_in_all_eight_orientations() {
        for variant in 0..20 {
            permute(
                (1 + variant % 5, 1 + variant % 4),
                Margin(std::array::from_fn(|side| {
                    if variant & (1 << side) != 0 {
                        0
                    } else {
                        1 + variant % 2
                    }
                })),
                None,
                &[],
            );
        }
    }

    #[test]
    fn ten_irregular_rooms_have_the_same_key_in_all_eight_orientations() {
        for variant in 0..10 {
            let width = 3 + variant / 2;
            let height = 2 + variant % 2;
            let cells: Vec<_> = (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .filter(|&(x, y)| x != 1 || y != 0)
                .collect();
            permute(
                (width, height),
                Margin([variant % 3, 2, (variant / 3) % 3, 1]),
                Some(&cells),
                &[((width - 2, 1), (width - 1, 1))],
            );
        }
    }
}
