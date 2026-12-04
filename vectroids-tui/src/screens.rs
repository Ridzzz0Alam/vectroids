//! Scene overlays (§3.8): title, pause, game-over / initials entry and the high-score table.

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Padding, Paragraph},
};
use vectroids_core::{HighScores, Scene, score::INITIALS_LEN};

/// Accent colour for headings and prompts on the overlays.
const ACCENT: Color = Color::Cyan;
/// Seconds between "PRESS ENTER" flashes, and how long each stays visible.
const BLINK_PERIOD: f32 = 1.2;
const BLINK_ON: f32 = 0.8;

/// Whether the flashing "PRESS ENTER" line is visible right now (deterministic cycle).
#[must_use]
pub fn press_enter_visible(scene_time: f32) -> bool {
    scene_time % BLINK_PERIOD < BLINK_ON
}

/// The title screen's text: the (flashing) prompt and the controls. The game name itself is
/// drawn above this box in the vector font (core's `hud_draw_list`).
#[must_use]
pub fn title_lines(prompt_visible: bool) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    lines.push(if prompt_visible {
        Line::from("PRESS ENTER".to_string()).style(Style::new().fg(ACCENT))
    } else {
        Line::from("")
    });
    lines.push(Line::from(""));
    for help in [
        "◀ / ▶  or  A / D : rotate    ▲ / W : thrust    ▼ / S : back",
        "SPACE : fire        SHIFT / H : hyperspace",
        "P : pause     F : FPS     Q / ESC : quit",
    ] {
        lines.push(Line::from(help));
    }
    lines.push(Line::from(""));
    lines.push(
        Line::from("rocks drift by in attract mode".to_string())
            .style(Style::new().fg(Color::DarkGray)),
    );
    lines
}

/// The game-over box: the final score and the flashing continue prompt.
#[must_use]
pub fn game_over_lines(score: u32, prompt_visible: bool) -> Vec<Line<'static>> {
    vec![
        heading("GAME OVER"),
        Line::from(""),
        Line::from(format!("FINAL SCORE {score}")),
        Line::from(""),
        if prompt_visible {
            Line::from("PRESS ENTER".to_string()).style(Style::new().fg(ACCENT))
        } else {
            Line::from("")
        },
    ]
}

/// The pause box.
#[must_use]
pub fn pause_lines() -> Vec<Line<'static>> {
    vec![
        heading("PAUSED"),
        Line::from(""),
        Line::from("P : RESUME".to_string()).style(Style::new().fg(Color::White)),
    ]
}

/// The initials-entry box: locked letters, the letter being chosen (blinking) and blanks.
#[must_use]
pub fn name_entry_lines(score: u32, name: &str, cursor_visible: bool) -> Vec<Line<'static>> {
    let mut letters: Vec<char> = name.chars().collect();
    if !cursor_visible && let Some(last) = letters.last_mut() {
        *last = ' ';
    }
    letters.resize(INITIALS_LEN.max(letters.len()), '_');
    let spaced: Vec<String> = letters.iter().map(char::to_string).collect();
    vec![
        heading("NEW HIGH SCORE"),
        Line::from(""),
        Line::from(format!("SCORE {score}")),
        Line::from(""),
        Line::from(spaced.join(" "))
            .style(Style::new().fg(Color::White).add_modifier(Modifier::BOLD)),
        Line::from(""),
        Line::from("◀ / ▶ : letter     SPACE / ENTER : next"),
    ]
}

/// The high-score table, best first, or a hint when it is empty.
#[must_use]
pub fn high_score_lines(scores: &HighScores) -> Vec<Line<'static>> {
    let mut lines = vec![heading("HIGH SCORES"), Line::from("")];
    if scores.entries().is_empty() {
        lines.push(Line::from("no scores yet".to_string()).style(Style::new().fg(Color::DarkGray)));
    }
    // Pad to the longest name (full names come from the GUI) so the scores line up.
    let width = scores
        .entries()
        .iter()
        .map(|e| e.name.chars().count())
        .fold(3, usize::max);
    for (rank, entry) in scores.entries().iter().enumerate() {
        lines.push(Line::from(format!(
            "{:>2}. {:<width$}  {:0>6}",
            rank + 1,
            entry.name,
            entry.score
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from("PRESS ENTER".to_string()).style(Style::new().fg(ACCENT)));
    lines
}

/// Appends `notice` (a score-file problem) in a warning colour.
fn with_notice(mut lines: Vec<Line<'static>>, notice: Option<&str>) -> Vec<Line<'static>> {
    if let Some(text) = notice {
        lines.push(Line::from(""));
        lines.push(Line::from(text.to_string()).style(Style::new().fg(Color::Yellow)));
    }
    lines
}

/// Draws the overlay belonging to the snapshot's current scene, if any. `notice`
/// reports a score-file problem on the title and high-score screens.
pub fn render(frame: &mut Frame, snapshot: &crate::physics::Snapshot, notice: Option<&str>) {
    let blink = press_enter_visible(snapshot.scene_time);
    match &snapshot.scene {
        Scene::Title => overlay(frame, with_notice(title_lines(blink), notice)),
        Scene::HighScores => overlay(
            frame,
            with_notice(high_score_lines(&snapshot.high_scores), notice),
        ),
        Scene::Paused => overlay(frame, pause_lines()),
        Scene::GameOver {
            enter_name: Some(name),
        } => overlay(frame, name_entry_lines(snapshot.score, name, blink)),
        Scene::GameOver { enter_name: None } => overlay(
            frame,
            game_over_lines(snapshot.score, press_enter_visible(snapshot.scene_time)),
        ),
        Scene::Playing | Scene::LifeLost { .. } => {}
    }
}

fn overlay(frame: &mut Frame, lines: Vec<Line<'static>>) {
    let area = frame.area();
    let height = lines.len() as u16 + 2; // plus the border
    let width = lines
        .iter()
        .map(|line| (line.width().min(60)) as u16)
        .fold(0u16, u16::max)
        + 4; // border plus one space of padding on each side
    let box_area = centre(area, width, height);

    frame.render_widget(Clear, box_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .padding(Padding::horizontal(1))
        .style(Style::new().fg(ACCENT));
    let text = Paragraph::new(lines)
        .block(block)
        .alignment(Alignment::Center);
    frame.render_widget(text, box_area);
}

fn heading(text: &str) -> Line<'static> {
    Line::from(text.to_string()).style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD))
}

/// A centred rectangle of the given size, clipped to the terminal.
fn centre(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_box_lists_the_controls_under_the_vector_title() {
        let title = title_lines(true)
            .iter()
            .map(|line| line.to_string())
            .collect::<String>();

        // The name is drawn in the vector font now; the box must not repeat it.
        assert!(!title.contains("VECTROIDS"));
        assert!(title.contains("PRESS ENTER"));
        assert!(title.contains("thrust"));
        assert!(title.contains("hyperspace"));
        assert!(title.contains("FPS"));
        assert!(title.contains("attract"));
    }

    #[test]
    fn the_title_prompt_blinks_away_between_flashes() {
        let on = title_lines(true)
            .iter()
            .map(|line| line.to_string())
            .collect::<String>();
        let off = title_lines(false)
            .iter()
            .map(|line| line.to_string())
            .collect::<String>();

        assert_ne!(on, off);
        assert!(!off.contains("PRESS ENTER"));
    }

    #[test]
    fn the_prompt_blinks_on_a_cyclical_schedule() {
        assert!(press_enter_visible(0.0));
        assert!(press_enter_visible(BLINK_ON - 0.01));
        assert!(!press_enter_visible(BLINK_ON + 0.01));
        assert!(!press_enter_visible(BLINK_PERIOD - 0.01));
        assert!(press_enter_visible(BLINK_PERIOD + 0.01));
    }

    #[test]
    fn the_game_over_box_shows_the_final_score() {
        let lines = game_over_lines(123_456, true)
            .iter()
            .map(|line| line.to_string())
            .collect::<String>();

        assert!(lines.contains("GAME OVER"));
        assert!(lines.contains("FINAL SCORE 123456"));
        assert!(lines.contains("PRESS ENTER"));
    }

    #[test]
    fn the_pause_box_offers_the_resume_key() {
        let lines = pause_lines()
            .iter()
            .map(|line| line.to_string())
            .collect::<String>();

        assert!(lines.contains("PAUSED"));
        assert!(lines.contains("P : RESUME"));
    }

    fn text(lines: &[Line<'static>]) -> String {
        lines
            .iter()
            .map(|line| {
                line.to_string()
                    + "
"
            })
            .collect()
    }

    #[test]
    fn name_entry_shows_locked_letters_the_cursor_and_blanks() {
        assert!(text(&name_entry_lines(500, "ZC", true)).contains("Z C _"));
        assert!(text(&name_entry_lines(500, "ZC", false)).contains("Z   _"));
        assert!(text(&name_entry_lines(500, "ZC", true)).contains("SCORE 500"));
    }

    #[test]
    fn the_high_score_box_lists_ranked_rows() {
        let mut scores = HighScores::new();
        scores.insert("ANN", 300).unwrap();
        scores.insert("BOB", 50).unwrap();
        let lines = text(&high_score_lines(&scores));
        assert!(lines.contains(" 1. ANN  000300"));
        assert!(lines.contains(" 2. BOB  000050"));
        assert!(text(&high_score_lines(&HighScores::new())).contains("no scores yet"));
    }

    #[test]
    fn a_notice_is_appended_only_when_present() {
        let base = title_lines(true);
        assert_eq!(with_notice(base.clone(), None), base);
        assert!(text(&with_notice(base, Some("corrupt"))).contains("corrupt"));
    }

    #[test]
    fn a_centred_box_stays_inside_the_terminal() {
        let area = Rect::new(0, 0, 20, 6);
        assert_eq!(centre(area, 40, 10), area, "oversized boxes clip");
        assert_eq!(
            centre(area, 8, 2),
            Rect::new(6, 2, 8, 2),
            "smaller boxes centre"
        );
    }
}
