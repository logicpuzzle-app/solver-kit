//! 探索を動かさず、探索の入口と同じ局面の格子点と辺の組を取り出す。
use super::{AnswerModel, Board, Listing, RoomSearch, OUTSIDE, UNDECIDED};

pub(crate) struct RoomLedger {
    pub room: usize,
    pub black: usize,
    pub needed: usize,
    pub cells: Vec<usize>,
    pub available: Vec<bool>,
    pub corners: Vec<Vec<usize>>,
    pub groups: Vec<Vec<(usize, usize)>>,
    pub slack: Option<i64>,
}

pub(crate) fn penalty_rooms(
    board: &Board,
    answer: &AnswerModel,
    mut visit: impl FnMut(RoomLedger),
) -> Result<usize, ()> {
    let mut listing = Listing::new(board, answer)?;
    let mut unavailable = 0;
    for (room, want) in board.clue_rooms() {
        if crate::work::cut() {
            break;
        }
        let search = RoomSearch::new(
            board,
            answer,
            &mut listing.earth,
            &mut listing.black,
            room,
            want,
            OUTSIDE,
        );
        let Ok(Some(mut search)) = search else {
            unavailable += 1;
            continue;
        };
        let available: Vec<_> = search.state[..search.cells.len()]
            .iter()
            .map(|&s| s == UNDECIDED)
            .collect();
        let mut groups = Vec::new();
        let mut used = vec![false; search.cells.len()];
        for (at, &cell) in search.cells.iter().enumerate() {
            let saving = 4 - search.corners[at].len();
            if !available[at] || used[at] || saving == 0 {
                continue;
            }
            let (x, y) = board.position(cell);
            let mut group = vec![(at, saving)];
            for point in [(x + 1, y), (x, y + 1)] {
                let Some(other) = board
                    .neighbours(cell)
                    .iter()
                    .copied()
                    .find(|&other| board.position(other) == point)
                    .and_then(|other| search.cells.binary_search(&other).ok())
                else {
                    continue;
                };
                let saving = 4 - search.corners[other].len();
                if available[other] && !used[other] && saving > 0 {
                    used[other] = true;
                    group.push((other, saving));
                    break;
                }
            }
            groups.push(group);
        }
        let slack = search.corner_slack(0, search.need);
        visit(RoomLedger {
            room,
            black: want as usize,
            needed: search.need,
            cells: search.cells,
            available,
            corners: search.corners,
            groups,
            slack,
        });
    }
    Ok(unavailable)
}
