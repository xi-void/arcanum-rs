//! Bounded A* over the same original collision edges used by direct movement.

use super::Tile;
use crate::content::collision::{self, Cell};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashSet, VecDeque},
};

const NODE_LIMIT: usize = 8192;
const STRAIGHT: u64 = 10;
const DIAGONAL: u64 = 14;

#[cfg(test)]
thread_local! {
    static SEARCH_PEAK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::content) fn take_search_peak() -> usize {
    SEARCH_PEAK.replace(0)
}

fn estimate(from: Tile, to: Tile) -> u64 {
    let x = u64::from(from.0.abs_diff(to.0));
    let y = u64::from(from.1.abs_diff(to.1));
    DIAGONAL * x.min(y) + STRAIGHT * x.abs_diff(y)
}

// A closed room can be a tiny island in a large loaded city. Once a forward
// search grows, check whether *any* of its discovered tiles can enter the
// goal's island. Ask about the original directed edge, including door policy
// and the special final interaction edge. Only exhaustion proves failure.
fn goal_is_isolated(
    target: Tile,
    reached: impl Fn(&Tile) -> bool,
    step: &impl Fn(Tile, u8) -> Option<(Tile, u64)>,
) -> bool {
    let mut seen = HashSet::from([target]);
    let mut pending = VecDeque::from([target]);
    while let Some(tile) = pending.pop_front() {
        for (dir, &(dx, dy)) in collision::DIRECTIONS.iter().enumerate() {
            let (Some(x), Some(y)) = (
                tile.0.checked_add_signed(-dx),
                tile.1.checked_add_signed(-dy),
            ) else {
                continue;
            };
            let previous = (x, y);
            if seen.contains(&previous)
                || step(previous, dir as u8).is_none_or(|(to, _)| to != tile)
            {
                continue;
            }
            if reached(&previous) || seen.len() >= 256 {
                return false;
            }
            seen.insert(previous);
            pending.push_back(previous);
        }
    }
    true
}

pub(in crate::content) fn find(
    from: Tile,
    target: Tile,
    cell: impl Fn(Tile) -> Option<Cell>,
) -> Option<VecDeque<u8>> {
    if !collision::can_stand(cell(target)) {
        return None;
    }
    find_with(from, target, |tile, direction| {
        collision::step(tile, direction, &cell).map(|to| (to, 0))
    })
}

pub(in crate::content) fn find_with(
    from: Tile,
    target: Tile,
    step: impl Fn(Tile, u8) -> Option<(Tile, u64)>,
) -> Option<VecDeque<u8>> {
    let mut nodes = BTreeMap::from([(from, (0, None))]);
    let direct = estimate(from, target);
    let mut open = BinaryHeap::from([Reverse((direct, 0, from))]);
    let mut checked_goal = false;
    while let Some(Reverse((score, cost, tile))) = open.pop() {
        #[cfg(test)]
        SEARCH_PEAK.set(SEARCH_PEAK.get().max(nodes.len()));
        if nodes[&tile].0 != cost {
            continue;
        }
        if tile == target {
            let mut path = VecDeque::new();
            let mut back = tile;
            while let Some((parent, direction)) = nodes[&back].1 {
                path.push_front(direction);
                back = parent;
            }
            return Some(path);
        }
        if !checked_goal && score > direct && nodes.len() >= 128 && !nodes.contains_key(&target) {
            checked_goal = true;
            if goal_is_isolated(target, |tile| nodes.contains_key(tile), &step) {
                return None;
            }
        }
        for direction in 0..8 {
            let Some((to, extra)) = step(tile, direction) else {
                continue;
            };
            let next = cost
                + extra
                + if direction & 1 == 0 {
                    DIAGONAL
                } else {
                    STRAIGHT
                };
            if nodes.get(&to).is_some_and(|&(prior, _)| prior <= next) {
                continue;
            }
            if nodes.len() == NODE_LIMIT && !nodes.contains_key(&to) {
                #[cfg(test)]
                SEARCH_PEAK.set(NODE_LIMIT);
                return None;
            }
            nodes.insert(to, (next, Some((tile, direction))));
            open.push(Reverse((next + estimate(to, target), next, to)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::collision::test_cell;

    #[test]
    fn click_detours_around_a_cell_without_cutting_corners() {
        let cell = |(x, y)| (x < 5 && y < 5).then(|| test_cell((x, y) == (2, 2)));
        let mut tile = (1, 2);
        let target = (3, 2);
        let path = find(tile, target, cell).unwrap();
        assert_eq!(path.len(), 4);
        for direction in path {
            tile = collision::step(tile, direction, cell).unwrap();
        }
        assert_eq!(tile, target);
        assert!(find(tile, (2, 2), cell).is_none());
        assert!(find(tile, (5, 2), cell).is_none());
    }

    #[test]
    fn diagonal_is_cheaper_than_two_cardinal_steps() {
        assert_eq!(
            find((0, 0), (1, 1), |_| Some(test_cell(false))).unwrap(),
            VecDeque::from([4])
        );
    }

    #[test]
    fn closed_room_ends_a_search_early_and_opening_its_one_way_door_allows_entry() {
        let probes = std::cell::Cell::new(0);
        let target = (96, 10);
        let route = |entrance| {
            find_with((2, 10), target, |tile, direction| {
                probes.set(probes.get() + 1);
                let (dx, dy) = collision::DIRECTIONS[usize::from(direction)];
                let to = (
                    tile.0.checked_add_signed(dx)?,
                    tile.1.checked_add_signed(dy)?,
                );
                let room = |(x, y)| (95..=98).contains(&x) && (9..=12).contains(&y);
                (to.0 < 200
                    && to.1 < 100
                    && (!room(to) || room(tile) || (entrance == Some(tile) && to == (95, tile.1))))
                    .then_some((to, 0))
            })
        };
        assert!(route(None).is_none());
        assert!(probes.get() < NODE_LIMIT, "{} edge probes", probes.get());
        probes.set(0);
        assert_eq!(route(Some((94, 10))).unwrap(), VecDeque::from(vec![5; 94]));
        assert_eq!(probes.get(), 94 * 8);
        probes.set(0);
        let detour = route(Some((94, 12))).expect("one-way entrance off the direct route");
        assert!(probes.get() > 94 * 8);
        let mut tile = (2_u32, 10_u32);
        let mut entered = false;
        for dir in detour {
            let (dx, dy) = collision::DIRECTIONS[usize::from(dir)];
            let next = (
                tile.0.checked_add_signed(dx).unwrap(),
                tile.1.checked_add_signed(dy).unwrap(),
            );
            entered |= (tile, next) == ((94, 12), (95, 12));
            tile = next;
        }
        assert!(entered);
        assert_eq!(tile, target);
    }
}
