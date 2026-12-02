//! Wrap-aware circle collision. Detection only: it reports index pairs or calls a closure,
//! and the caller applies responses (removing, splitting, scoring) afterwards.

use crate::{
    entity::Entity,
    math::{Vec2, World, wrapped_delta},
};

/// True if two circles overlap, measuring the shortest distance across the world edges.
pub fn circles_overlap(a: Vec2<World>, ra: f32, b: Vec2<World>, rb: f32) -> bool {
    let d = wrapped_delta(a, b);
    let reach = ra + rb;
    d.dot(d) < reach * reach
}

/// True if the collision circles of two entities overlap.
pub fn collides<A: Entity, B: Entity>(a: &A, b: &B) -> bool {
    circles_overlap(a.transform().pos, a.radius(), b.transform().pos, b.radius())
}

/// Every `(i, j)` where `a[i]` touches `b[j]`, in ascending `i` then `j` order.
pub fn collision_pairs<A: Entity, B: Entity>(a: &[A], b: &[B]) -> Vec<(usize, usize)> {
    a.iter()
        .enumerate()
        .flat_map(|(i, ea)| {
            b.iter()
                .enumerate()
                .filter(move |(_, eb)| collides(ea, *eb))
                .map(move |(j, _)| (i, j))
        })
        .collect()
}

/// Calls `on_hit` for every touching pair. Pairs are found first, then visited, so the
/// closure may freely mutate both entities.
pub fn for_each_collision<A: Entity, B: Entity>(
    a: &mut [A],
    b: &mut [B],
    mut on_hit: impl FnMut(&mut A, &mut B),
) {
    for (i, j) in collision_pairs(a, b) {
        on_hit(&mut a[i], &mut b[j]);
    }
}

/// Keeps only the first pair for each `i` and each `j`, so one bullet destroys at most one
/// rock and one rock is destroyed at most once.
pub fn first_hits(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut used_a = Vec::new();
    let mut used_b = Vec::new();
    pairs
        .iter()
        .copied()
        .filter(|(i, j)| {
            let fresh = !used_a.contains(i) && !used_b.contains(j);
            if fresh {
                used_a.push(*i);
                used_b.push(*j);
            }
            fresh
        })
        .collect()
}

/// Removes the items at `indices` (any order, duplicates allowed) with `swap_remove`,
/// working from the highest index down so earlier indices stay valid.
pub fn remove_indices<T>(items: &mut Vec<T>, mut indices: Vec<usize>) {
    indices.sort_unstable_by(|a, b| b.cmp(a));
    indices.dedup();
    for i in indices {
        if i < items.len() {
            items.swap_remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entity::{Asteroid, AsteroidSize, Bullet},
        math::{Rng, WORLD_W},
    };

    fn rock_at(x: f32, y: f32, size: AsteroidSize) -> Asteroid {
        let mut rock = Asteroid::spawn(&mut Rng::new(42), size, Vec2::new(0.0, 0.0));
        rock.pos = Vec2::new(x, y);
        rock
    }

    fn bullet_at(x: f32, y: f32) -> Bullet {
        Bullet::new(Vec2::new(x, y), Vec2::new(0.0, 0.0), true)
    }

    #[test]
    fn circles_overlap_only_when_closer_than_the_summed_radii() {
        let a = Vec2::new(10.0, 10.0);
        assert!(circles_overlap(a, 2.0, Vec2::new(13.9, 10.0), 2.0));
        assert!(!circles_overlap(a, 2.0, Vec2::new(14.1, 10.0), 2.0));
    }

    #[test]
    fn circles_overlap_across_the_world_edge() {
        let left = Vec2::new(1.0, 50.0);
        let right = Vec2::new(WORLD_W - 1.0, 50.0);
        assert!(circles_overlap(left, 1.5, right, 1.5));
    }

    #[test]
    fn collision_pairs_lists_every_touching_pair() {
        let bullets = [bullet_at(50.0, 50.0), bullet_at(5.0, 5.0)];
        let rocks = [
            rock_at(100.0, 80.0, AsteroidSize::Large),
            rock_at(52.0, 50.0, AsteroidSize::Small),
            rock_at(48.0, 50.0, AsteroidSize::Large),
        ];
        assert_eq!(collision_pairs(&bullets, &rocks), vec![(0, 1), (0, 2)]);
    }

    #[test]
    fn for_each_collision_lets_the_closure_mutate_both_sides() {
        let mut bullets = vec![bullet_at(50.0, 50.0)];
        let mut rocks = vec![rock_at(50.0, 50.0, AsteroidSize::Large)];
        let mut hits = 0;
        for_each_collision(&mut bullets, &mut rocks, |b, r| {
            b.ttl = 0.0;
            r.spin = 9.0;
            hits += 1;
        });
        assert_eq!(hits, 1);
        assert!(!bullets[0].is_alive());
        assert_eq!(rocks[0].spin, 9.0);
    }

    #[test]
    fn first_hits_uses_each_side_once() {
        let pairs = [(0, 1), (0, 2), (1, 1), (1, 2), (2, 0)];
        assert_eq!(first_hits(&pairs), vec![(0, 1), (1, 2), (2, 0)]);
    }

    #[test]
    fn remove_indices_handles_any_order_and_duplicates() {
        let mut items = vec!['a', 'b', 'c', 'd', 'e'];
        remove_indices(&mut items, vec![1, 4, 1, 0, 99]);
        items.sort_unstable();
        assert_eq!(items, vec!['c', 'd']);
    }
}
