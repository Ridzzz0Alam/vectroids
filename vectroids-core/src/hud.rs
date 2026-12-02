//! Vector-font HUD text shared by every front-end: the score, the high score and the title.
//!
//! [`hud_draw_list`] is a separate list from [`draw_list`](crate::draw_list), so a front-end
//! draws it last (on top) and can still mix in its own widgets for everything else.

use crate::{
    font::push_text,
    font::push_text_centred,
    game::{GameState, Scene},
    math::{Vec2, WORLD_H, WORLD_W},
    render::DrawCmd,
    theme,
};

/// Distance of the HUD text from the top and left edges of the world.
const MARGIN: f32 = 3.0;
/// Height of the player's score.
pub const SCORE_HEIGHT: f32 = 5.0;
/// Height of the high score, top centre.
pub const HIGH_SCORE_HEIGHT: f32 = 3.5;
/// Height of the "VECTROIDS" title.
pub const TITLE_HEIGHT: f32 = 10.0;
/// The title's baseline, as a fraction of the world height.
const TITLE_BASELINE: f32 = 0.76;
/// Scores are zero-padded to this many digits, arcade style.
const SCORE_DIGITS: usize = 6;

/// Score text with the arcade zero padding: `120` → `"000120"`.
#[must_use]
pub fn score_text(score: u32) -> String {
    format!("{score:0>SCORE_DIGITS$}")
}

/// The vector-font HUD for this frame: the title in attract mode, score and high score in a game.
#[must_use]
pub fn hud_draw_list(state: &GameState) -> Vec<DrawCmd> {
    let mut cmds = Vec::new();
    match state.scene {
        Scene::Title => push_text_centred(
            &mut cmds,
            "VECTROIDS",
            Vec2::new(WORLD_W / 2.0, WORLD_H * TITLE_BASELINE),
            TITLE_HEIGHT,
            theme::TITLE,
        ),
        Scene::HighScores => {}
        Scene::Playing | Scene::Paused | Scene::LifeLost { .. } | Scene::GameOver { .. } => {
            push_text(
                &mut cmds,
                &score_text(state.score),
                Vec2::new(MARGIN, WORLD_H - MARGIN - SCORE_HEIGHT),
                SCORE_HEIGHT,
                theme::TEXT,
            );
            push_text_centred(
                &mut cmds,
                &score_text(state.high_score()),
                Vec2::new(WORLD_W / 2.0, WORLD_H - MARGIN - HIGH_SCORE_HEIGHT),
                HIGH_SCORE_HEIGHT,
                theme::TEXT_DIM,
            );
        }
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{font::text_width, render::Rgb};

    fn in_scene(scene: Scene) -> GameState {
        let mut state = GameState::new(42);
        state.scene = scene;
        state
    }

    fn lines_in(cmds: &[DrawCmd], color: Rgb) -> Vec<(Vec2<crate::World>, Vec2<crate::World>)> {
        cmds.iter()
            .filter_map(|cmd| match cmd {
                DrawCmd::Line { a, b, color: c } if *c == color => Some((*a, *b)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn scores_are_zero_padded_to_six_digits() {
        assert_eq!(score_text(0), "000000");
        assert_eq!(score_text(1_250), "001250");
        assert_eq!(score_text(12_345_678), "12345678");
    }

    #[test]
    fn the_title_screen_shows_only_the_centred_title() {
        let cmds = hud_draw_list(&in_scene(Scene::Title));
        let title = lines_in(&cmds, theme::TITLE);
        assert_eq!(title.len(), cmds.len());
        let xs: Vec<f32> = title.iter().flat_map(|(a, b)| [a.x, b.x]).collect();
        let left = xs.iter().copied().fold(f32::MAX, f32::min);
        let right = xs.iter().copied().fold(f32::MIN, f32::max);
        assert!((left + right - WORLD_W).abs() < 1e-3, "title not centred");
        assert!((right - left - text_width("VECTROIDS", TITLE_HEIGHT)).abs() < 1e-3);
    }

    #[test]
    fn a_game_shows_the_score_top_left_and_the_high_score_top_centre() {
        let mut state = in_scene(Scene::Playing);
        state.score = 1_230;
        let cmds = hud_draw_list(&state);

        let score = lines_in(&cmds, theme::TEXT);
        let mut expected = Vec::new();
        push_text(
            &mut expected,
            "001230",
            Vec2::new(MARGIN, WORLD_H - MARGIN - SCORE_HEIGHT),
            SCORE_HEIGHT,
            theme::TEXT,
        );
        assert_eq!(score, lines_in(&expected, theme::TEXT));
        assert!(score.iter().all(|(a, b)| a.y.max(b.y) <= WORLD_H - MARGIN));

        let high = lines_in(&cmds, theme::TEXT_DIM);
        assert!(!high.is_empty());
        assert_eq!(score.len() + high.len(), cmds.len());
    }

    #[test]
    fn the_high_score_screen_leaves_text_to_the_front_end() {
        assert!(hud_draw_list(&in_scene(Scene::HighScores)).is_empty());
    }

    #[test]
    fn the_score_stays_up_while_paused_and_after_game_over() {
        for scene in [Scene::Paused, Scene::GameOver { enter_name: None }] {
            assert!(!lines_in(&hud_draw_list(&in_scene(scene)), theme::TEXT).is_empty());
        }
    }
}
