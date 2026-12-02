//! The colour table: every colour the game draws with lives here.

use crate::{entity::AsteroidSize, render::Rgb};

/// The player ship outline.
pub const SHIP: Rgb = Rgb::new(0, 255, 255);
/// The thrust flame.
pub const FLAME: Rgb = Rgb::new(255, 160, 40);
/// Player bullets.
pub const BULLET: Rgb = Rgb::new(255, 255, 255);
/// Flying saucers.
pub const SAUCER: Rgb = Rgb::new(255, 90, 210);
/// Bullets fired by a saucer, kept visibly apart from the player's white ones.
pub const SAUCER_BULLET: Rgb = Rgb::new(255, 70, 70);
/// Large asteroid outlines: the dim grey end of the rock scale.
pub const ROCK_LARGE: Rgb = Rgb::new(120, 120, 120);
/// Medium asteroid outlines.
pub const ROCK_MEDIUM: Rgb = Rgb::new(150, 150, 150);
/// Small asteroid outlines: the white end of the rock scale.
pub const ROCK_SMALL: Rgb = Rgb::new(195, 195, 195);
/// Sparks thrown where bullets strike or ships explode.
pub const SPARK: Rgb = Rgb::new(255, 180, 60);
/// The far starfield layer: barely visible against the black.
pub const STAR_FAR: Rgb = Rgb::new(35, 35, 55);
/// The near starfield layer: dim, but brighter than the far stars.
pub const STAR_NEAR: Rgb = Rgb::new(60, 60, 90);

/// The "VECTROIDS" title in vector type.
pub const TITLE: Rgb = Rgb::new(0, 255, 255);
/// HUD text in vector type: the player's score.
pub const TEXT: Rgb = Rgb::new(235, 235, 235);
/// Secondary HUD text in vector type: the high score.
pub const TEXT_DIM: Rgb = Rgb::new(140, 140, 160);

/// The rock shade for an asteroid size: bigger rocks are greyer, smaller whiter.
#[must_use]
pub const fn rock(size: AsteroidSize) -> Rgb {
    match size {
        AsteroidSize::Large => ROCK_LARGE,
        AsteroidSize::Medium => ROCK_MEDIUM,
        AsteroidSize::Small => ROCK_SMALL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rock_shades_brighten_as_rocks_get_smaller() {
        let large = rock(AsteroidSize::Large);
        let medium = rock(AsteroidSize::Medium);
        let small = rock(AsteroidSize::Small);

        assert_ne!(large, medium);
        assert_ne!(medium, small);
        assert!(small.r > medium.r && medium.r > large.r);
    }
}
