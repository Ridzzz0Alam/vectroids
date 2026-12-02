//! The in-game text HUD, top right: lives, wave, and an optional FPS readout.
//!
//! Score and high score are drawn in the vector font by core's `hud_draw_list` (Phase 8.3).

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use vectroids_core::Scene;

/// The glyph for one remaining life.
const LIFE_ICON: &str = "▲";
/// Highest number of life icons drawn before it collapses to a bare count.
const MAX_LIFE_ICONS: usize = 8;

/// The HUD's first line: one icon per remaining life and the count (empty with no lives).
#[must_use]
pub fn lives_line(lives: u32) -> Line<'static> {
    if lives == 0 {
        return Line::default();
    }
    let icons = LIFE_ICON.repeat(lives.min(MAX_LIFE_ICONS as u32) as usize);
    Line::from(Span::styled(
        format!("{icons} ×{lives}"),
        Style::new().fg(Color::Cyan),
    ))
}

/// The HUD's second line: the wave number, and the FPS readout when enabled.
#[must_use]
pub fn status_line(wave: u32, fps: f32, show_fps: bool) -> Line<'static> {
    if show_fps {
        Line::from(format!("WAVE {wave}          FPS {fps:.1}"))
    } else {
        Line::from(format!("WAVE {wave}"))
    }
}

/// Renders the text HUD in the top-right corner while a game is going on.
pub fn render(frame: &mut Frame, snapshot: &crate::physics::Snapshot, fps: f32, show_fps: bool) {
    if matches!(snapshot.scene, Scene::Title | Scene::HighScores) {
        return;
    }
    let lives = if matches!(snapshot.scene, Scene::GameOver { .. }) {
        0
    } else {
        snapshot.lives
    };
    let lines = vec![lives_line(lives), status_line(snapshot.wave, fps, show_fps)];
    let area = Rect::new(0, 0, frame.area().width, 2);
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Right), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lives_line_shows_one_icon_per_life() {
        let line = lives_line(3);

        assert_eq!(line.to_string(), "▲▲▲ ×3");
    }

    #[test]
    fn extra_lives_collapse_to_a_capped_icon_count() {
        let line = lives_line(20);

        assert_eq!(
            line.to_string(),
            format!("{} ×20", "▲".repeat(MAX_LIFE_ICONS))
        );
    }

    #[test]
    fn a_dead_game_shows_no_life_icons() {
        assert_eq!(lives_line(0).to_string(), "");
    }

    #[test]
    fn the_status_line_hides_the_fps_when_toggled_off() {
        assert_eq!(
            status_line(4, 61.5, true).to_string(),
            "WAVE 4          FPS 61.5"
        );
        assert_eq!(status_line(4, 61.5, false).to_string(), "WAVE 4");
    }
}
