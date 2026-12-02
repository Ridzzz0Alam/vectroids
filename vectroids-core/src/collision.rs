//! Wrap-aware collision in two phases: a cheap circle test (broad phase), then an exact test
//! on the wireframe outlines (narrow phase). Detection only: it reports index pairs or calls a
//! closure, and the caller applies responses (removing, splitting, scoring) afterwards.

use crate::{
    entity::Entity,
    math::{Transform, Vec2, World, wrapped_delta},
};

/// True if two circles overlap, measuring the shortest distance across the world edges.
pub fn circles_overlap(a: Vec2<World>, ra: f32, b: Vec2<World>, rb: f32) -> bool {
    let d = wrapped_delta(a, b);
    let reach = ra + rb;
    d.dot(d) < reach * reach
}

/// True if two entities touch: their bounding circles overlap and so do their outlines.
pub fn collides<A: Entity, B: Entity>(a: &A, b: &B) -> bool {
    circles_overlap(a.transform().pos, bound(a), b.transform().pos, bound(b))
        && outlines_touch(a, b)
}

/// Exact test on the outlines. An entity without an outline (a bullet) counts as its
/// collision circle. Wrap-aware: `b` is placed at its shortest offset from `a`.
pub fn outlines_touch<A: Entity, B: Entity>(a: &A, b: &B) -> bool {
    let offset = wrapped_delta(a.transform().pos, b.transform().pos);
    let origin = Vec2::new(0.0, 0.0);
    let pa = outline(a, origin);
    let pb = outline(b, offset);
    match (pa.is_empty(), pb.is_empty()) {
        (true, true) => circles_overlap(origin, a.radius(), offset, b.radius()),
        (true, false) => circle_touches_polygon(origin, a.radius(), &pb),
        (false, true) => circle_touches_polygon(offset, b.radius(), &pa),
        (false, false) => polygons_touch(&pa, &pb),
    }
}

/// Radius of a circle around the entity that holds its whole outline (vertices may poke a
/// little past the collision radius on jagged rocks).
fn bound<E: Entity>(e: &E) -> f32 {
    let scale = e.transform().scale;
    e.shape()
        .iter()
        .map(|v| v.length() * scale)
        .fold(e.radius(), f32::max)
}

/// The entity's outline in world units, rotated and scaled, centred on `pos`.
fn outline<E: Entity>(e: &E, pos: Vec2<World>) -> Vec<Vec2<World>> {
    let placed = Transform {
        pos,
        ..e.transform()
    };
    e.shape().iter().map(|&v| placed.apply(v)).collect()
}

/// The closed polygon's edges, including the one from the last vertex back to the first.
fn edges(poly: &[Vec2<World>]) -> impl Iterator<Item = (Vec2<World>, Vec2<World>)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

fn cross(a: Vec2<World>, b: Vec2<World>) -> f32 {
    a.x * b.y - a.y * b.x
}

/// True if segments `p1-p2` and `q1-q2` cross or touch.
pub fn segments_intersect(
    p1: Vec2<World>,
    p2: Vec2<World>,
    q1: Vec2<World>,
    q2: Vec2<World>,
) -> bool {
    let d1 = cross(q2 - q1, p1 - q1);
    let d2 = cross(q2 - q1, p2 - q1);
    let d3 = cross(p2 - p1, q1 - p1);
    let d4 = cross(p2 - p1, q2 - p1);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    // Collinear or touching at an end point.
    (d1 == 0.0 && on_segment(q1, q2, p1))
        || (d2 == 0.0 && on_segment(q1, q2, p2))
        || (d3 == 0.0 && on_segment(p1, p2, q1))
        || (d4 == 0.0 && on_segment(p1, p2, q2))
}

/// For a point already known to be collinear with `a-b`: whether it lies between them.
fn on_segment(a: Vec2<World>, b: Vec2<World>, p: Vec2<World>) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

/// Even-odd ray cast: true if `p` is inside the closed polygon.
pub fn point_in_polygon(p: Vec2<World>, poly: &[Vec2<World>]) -> bool {
    edges(poly)
        .filter(|&(a, b)| {
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        })
        .count()
        % 2
        == 1
}

/// Squared distance from `p` to the segment `a-b`.
fn segment_distance_sq(p: Vec2<World>, a: Vec2<World>, b: Vec2<World>) -> f32 {
    let ab = b - a;
    let len_sq = ab.dot(ab);
    let t = if len_sq > 0.0 {
        ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let d = p - (a + ab * t);
    d.dot(d)
}

/// True if a circle touches a closed polygon: its centre is inside, or an edge comes within `r`.
pub fn circle_touches_polygon(c: Vec2<World>, r: f32, poly: &[Vec2<World>]) -> bool {
    point_in_polygon(c, poly) || edges(poly).any(|(a, b)| segment_distance_sq(c, a, b) <= r * r)
}

/// True if two closed polygons touch: two edges cross, or one lies wholly inside the other.
pub fn polygons_touch(pa: &[Vec2<World>], pb: &[Vec2<World>]) -> bool {
    edges(pa).any(|(a1, a2)| edges(pb).any(|(b1, b2)| segments_intersect(a1, a2, b1, b2)))
        || pa.first().is_some_and(|&v| point_in_polygon(v, pb))
        || pb.first().is_some_and(|&v| point_in_polygon(v, pa))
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
    use std::f32::consts::PI;

    use crate::{
        entity::{Asteroid, AsteroidSize, Bullet, Ship},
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

    fn ship_at(x: f32, y: f32, angle: f32) -> Ship {
        let mut ship = Ship::new(Vec2::new(x, y));
        ship.angle = angle;
        ship
    }

    #[test]
    fn a_bullet_beside_the_ship_s_nose_misses_although_the_circles_overlap() {
        let ship = ship_at(50.0, 50.0, 0.0);
        let bullet = bullet_at(52.0, 51.5);
        assert!(circles_overlap(
            ship.pos,
            ship.radius(),
            bullet.pos,
            bullet.radius()
        ));
        assert!(!collides(&ship, &bullet));
        assert!(collides(&ship, &bullet_at(50.0, 51.0)));
    }

    #[test]
    fn two_outlines_collide_only_once_their_edges_cross() {
        let ship = ship_at(50.0, 50.0, 0.0);
        let far = ship_at(54.5, 50.0, PI);
        let near = ship_at(52.0, 50.0, PI);
        assert!(circles_overlap(ship.pos, 3.0, far.pos, 3.0));
        assert!(!collides(&ship, &far));
        assert!(collides(&ship, &near));
    }

    #[test]
    fn outlines_collide_across_the_world_edge() {
        let ship = ship_at(0.5, 50.0, 0.0);
        assert!(collides(&ship, &bullet_at(WORLD_W - 1.0, 49.0)));
        assert!(!collides(&ship, &bullet_at(WORLD_W - 2.5, 52.0)));
    }

    #[test]
    fn a_small_outline_inside_a_large_one_still_collides() {
        let big = rock_at(50.0, 50.0, AsteroidSize::Large);
        let small = rock_at(50.5, 50.0, AsteroidSize::Small);
        assert!(collides(&big, &small));
    }

    #[test]
    fn segments_intersect_when_crossing_or_touching_but_not_when_parallel() {
        let p = |x, y| Vec2::<World>::new(x, y);
        assert!(segments_intersect(
            p(0.0, 0.0),
            p(2.0, 2.0),
            p(0.0, 2.0),
            p(2.0, 0.0)
        ));
        assert!(segments_intersect(
            p(0.0, 0.0),
            p(2.0, 0.0),
            p(2.0, 0.0),
            p(3.0, 1.0)
        ));
        assert!(!segments_intersect(
            p(0.0, 0.0),
            p(2.0, 0.0),
            p(0.0, 1.0),
            p(2.0, 1.0)
        ));
    }

    #[test]
    fn point_in_polygon_handles_a_concave_notch() {
        let p = |x, y| Vec2::<World>::new(x, y);
        // A "V" with its notch at the top centre.
        let v = [
            p(0.0, 0.0),
            p(4.0, 0.0),
            p(4.0, 4.0),
            p(2.0, 1.0),
            p(0.0, 4.0),
        ];
        assert!(point_in_polygon(p(1.0, 1.0), &v));
        assert!(!point_in_polygon(p(2.0, 3.0), &v));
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
