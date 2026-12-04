//! HTML overlays (10.4): the in-game HUD, the scene screens and the settings panel.
//!
//! The score and high score are drawn in the vector font by core's `hud_draw_list`; the HTML
//! layer adds what the TUI's `hud.rs` / `screens.rs` add there: lives, wave and FPS, the scene
//! boxes, and a mouse-driven settings panel. Panel text matches the TUI's screens for parity.

use dioxus::prelude::*;
use vectroids_core::{
    Difficulty, HighScores, Scene,
    score::{NAME_LEN, validate_name},
};

use crate::menus::{PanelCursor, PanelEffect, clamp_step, panel_event, panel_focus, panel_key};
use crate::physics_thread::Snapshot;
use crate::view::Glow;

/// The difficulty buttons, left to right (← / → step through them).
const DIFFICULTIES: [(Difficulty, &str); 3] = [
    (Difficulty::Easy, "EASY"),
    (Difficulty::Normal, "NORMAL"),
    (Difficulty::Hard, "HARD"),
];
/// The glow buttons, left to right.
const GLOWS: [(Glow, &str); 3] = [(Glow::Off, "OFF"), (Glow::Low, "LOW"), (Glow::High, "HIGH")];

/// The entry `delta` steps from `current` in `options` (stopping at the ends).
fn step_choice<T: Copy + PartialEq>(options: &[(T, &str)], current: T, delta: isize) -> T {
    let index = options
        .iter()
        .position(|(value, _)| *value == current)
        .unwrap_or(0);
    options
        .get(clamp_step(index, options.len(), delta))
        .map_or(current, |(value, _)| *value)
}

/// Seconds between "PRESS ENTER" flashes, and how long each stays visible (as in the TUI).
const BLINK_PERIOD: f32 = 1.2;
const BLINK_ON: f32 = 0.8;
/// At most this many life icons are drawn; a real count follows beyond that (as in the TUI).
const MAX_LIFE_ICONS: usize = 8;

/// Whether the flashing "PRESS ENTER" line is visible right now (same cycle as the TUI).
#[must_use]
pub fn press_enter_visible(scene_time: f32) -> bool {
    (scene_time % BLINK_PERIOD) < BLINK_ON
}

/// CSS class for the blinking "ENTER" prompt. It stays in the layout while blinked off
/// (`visibility: hidden`), so the centred box never changes height and the text under it
/// doesn't jump up and down with every blink.
#[must_use]
pub fn prompt_class(visible: bool) -> &'static str {
    if visible { "prompt" } else { "prompt off" }
}

/// The lives readout: up to `MAX_LIFE_ICONS` icons, always followed by the real count.
#[must_use]
pub fn lives_line(lives: u32) -> String {
    format!(
        "{} ×{lives}",
        "▲".repeat(lives.min(MAX_LIFE_ICONS as u32) as usize)
    )
}

/// The wave and the time left in it, e.g. `WAVE 2 · 0:07`.
#[must_use]
pub fn wave_line(wave: u32, seconds_left: f32) -> String {
    let secs = seconds_left.max(0.0).ceil() as u32;
    format!("WAVE {wave} · {}:{:02}", secs / 60, secs % 60)
}

/// The high-score table as ranked rows (best first), or the empty-table hint. Names are
/// padded to the longest one, so the scores line up.
#[must_use]
pub fn high_score_rows(scores: &HighScores) -> Vec<String> {
    if scores.entries().is_empty() {
        return vec!["no scores yet".to_string()];
    }
    let width = scores
        .entries()
        .iter()
        .map(|e| e.name.chars().count())
        .fold(3, usize::max);
    scores
        .entries()
        .iter()
        .enumerate()
        .map(|(rank, entry)| {
            format!(
                "{:>2}. {:<width$}  {:0>6}",
                rank + 1,
                entry.name,
                entry.score
            )
        })
        .collect()
}

/// What the name box says under the text: why the name can't be saved yet, or how many
/// characters are left.
pub fn name_hint(typed: &str) -> Result<String, String> {
    let used = typed.trim().chars().count();
    match validate_name(typed.trim()) {
        Ok(()) => Ok(format!("{used}/{NAME_LEN}")),
        Err(err) if used == 0 => Ok(format!("{err} · {used}/{NAME_LEN}")),
        Err(err) => Err(err.to_string()),
    }
}

/// The `vectroids.cfg` text for these settings (glow is a look choice, not a config knob).
#[must_use]
pub fn config_text(difficulty: Difficulty, starfield: bool) -> String {
    let code = match difficulty {
        Difficulty::Easy => 1,
        Difficulty::Normal => 2,
        Difficulty::Hard => 3,
    };
    format!(
        "# Vectroids settings\n\ndifficulty = {code}\nstarfield = {starfield}\ncolor_theme = neon\n"
    )
}

/// Whether the HUD belongs on this scene (up while a game is on, as in the TUI).
#[must_use]
pub fn hud_visible(scene: &Scene) -> bool {
    matches!(
        scene,
        Scene::Playing | Scene::Paused | Scene::LifeLost { .. } | Scene::GameOver { .. }
    )
}

/// The top-right HUD: lives, wave and (toggled with F) a frames-per-second readout.
#[component]
pub fn Hud(snapshot: ReadSignal<Snapshot>, fps: ReadSignal<u32>, show_fps: bool) -> Element {
    let snapshot = snapshot.read();
    if !hud_visible(&snapshot.scene) {
        return rsx! {};
    }
    rsx! {
        div { class: "hud",
            span { class: "lives", "{lives_line(snapshot.lives)}" }
            span { class: "wave", "{wave_line(snapshot.wave, snapshot.wave_time)}" }
            if show_fps {
                span { class: "fps", "{fps()} FPS" }
            }
        }
    }
}

/// The centred overlay boxes for the current scene (title, pause, game over, table).
///
/// The vector-font "VECTROIDS" title and the score already come from `hud_draw_list`; these
/// boxes add the prompt, controls help, table and entries, like the TUI's `screens.rs`.
#[component]
pub fn Screens(snapshot: ReadSignal<Snapshot>, notice: Option<String>) -> Element {
    let snapshot = snapshot.read();
    let flash = press_enter_visible(snapshot.scene_time);
    rsx! {
        div { class: "overlay",
            match &snapshot.scene {
                Scene::Title => rsx! {
                    div { class: "box",
                        div { class: prompt_class(flash), "ENTER" }
                        div { class: "spacing" }
                        for line in TITLE_HELP { div { class: "help", {line} } }
                        div { class: "spacing" }
                        div { class: "dim", "rocks drift by in attract mode" }
                        div { class: "spacing" }
                        div { class: "dim", "the gear button opens the settings" }
                        if let Some(text) = notice {
                            div { class: "notice-text", {text} }
                        }
                    }
                },
                Scene::HighScores => rsx! {
                    div { class: "box",
                        div { class: "prompt", "HIGH SCORES" }
                        div { class: "spacing" }
                        for row in high_score_rows(&snapshot.high_scores) { div { class: "help", {row} } }
                        div { class: "spacing" }
                        div { class: prompt_class(flash), "ENTER" }
                        if let Some(text) = notice {
                            div { class: "notice-text", {text} }
                        }
                    }
                },
                // Clickable boxes: `PauseMenu` and `NameEntry`, mounted by the app.
                Scene::Paused | Scene::GameOver { enter_name: Some(_) } => rsx! {},
                Scene::GameOver { enter_name: None } => rsx! {
                    div { class: "box",
                        div { class: "prompt", "GAME OVER" }
                        div { class: "spacing" }
                        div { class: "help", "FINAL SCORE {snapshot.score}" }
                        div { class: "spacing" }
                        div { class: prompt_class(flash), "ENTER" }
                    }
                },
                Scene::Playing | Scene::LifeLost { .. } => rsx! {},
            }
        }
    }
}

/// The title screen's control help (same controls as the TUI, plus the settings gear).
pub const TITLE_HELP: [&str; 3] = [
    "◀ / ▶  or  A / D : rotate    ▲ / W : thrust    ▼ / S : back",
    "SPACE : fire        SHIFT / H : hyperspace",
    "P / ESC : pause menu     F : FPS     Q : quit",
];

/// The new-high-score box: type a full name (up to [`NAME_LEN`] characters) and press Enter
/// or SAVE. The name is checked here with core's `validate_name`, so a bad one is explained
/// right away instead of being sent to the physics thread.
#[component]
pub fn NameEntry(score: u32, on_submit: Callback<String>) -> Element {
    let mut typed = use_signal(String::new);
    let mut tried = use_signal(|| false);
    let hint = name_hint(&typed.read());
    let mut submit = move || {
        let name = typed.peek().trim().to_string();
        tried.set(true);
        if validate_name(&name).is_ok() {
            on_submit.call(name);
        }
    };
    let (hint_class, hint_text) = match (&hint, tried()) {
        (Err(err), _) => ("name-hint bad", err.clone()),
        (Ok(text), true) if typed.read().trim().is_empty() => ("name-hint bad", text.clone()),
        (Ok(text), _) => ("name-hint", text.clone()),
    };
    rsx! {
        div { class: "overlay",
            div { class: "box menu",
                div { class: "prompt", "NEW HIGH SCORE" }
                div { class: "spacing" }
                div { class: "help", "SCORE {score}" }
                div { class: "spacing" }
                div { class: "dim", "enter your name" }
                input {
                    class: "name-input",
                    r#type: "text",
                    maxlength: "{NAME_LEN}",
                    placeholder: "YOUR NAME",
                    spellcheck: "false",
                    autocomplete: "off",
                    value: "{typed}",
                    onmounted: move |event| async move {
                        let _ = event.data().set_focus(true).await;
                    },
                    oninput: move |event| typed.set(event.value()),
                    onkeydown: move |event| {
                        event.stop_propagation();
                        if event.code() == Code::Enter || event.code() == Code::NumpadEnter {
                            event.prevent_default();
                            submit();
                        }
                    },
                }
                div { class: hint_class, "{hint_text}" }
                div { class: "spacing" }
                button {
                    class: "menu-btn primary",
                    disabled: hint.is_err(),
                    onclick: move |_| submit(),
                    "SAVE"
                    span { class: "key", "ENTER" }
                }
            }
        }
    }
}

/// The little always-visible settings button (⚙, top right).
#[component]
pub fn GearButton(open: bool, on_toggle: Callback) -> Element {
    rsx! {
        button {
            class: if open { "gear open" } else { "gear" },
            title: "Settings",
            onclick: move |_| on_toggle.call(()),
            "⚙"
        }
    }
}

/// The on-screen pause button's icon and tooltip for this scene, or `None` where pausing
/// makes no sense. Same rule as Esc: only a running or paused game (not while respawning).
#[must_use]
pub fn pause_button(scene: &Scene) -> Option<(&'static str, &'static str)> {
    match scene {
        Scene::Playing => Some(("⏸", "Pause (Esc / P)")),
        Scene::Paused => Some(("▶", "Resume (Esc / P)")),
        _ => None,
    }
}

/// The clickable pause / resume button, left of the gear; hidden outside a game.
#[component]
pub fn PauseButton(scene: Scene, on_toggle: Callback) -> Element {
    let Some((icon, tip)) = pause_button(&scene) else {
        return rsx! {};
    };
    rsx! {
        button {
            class: if scene == Scene::Paused { "pause-btn open" } else { "pause-btn" },
            title: tip,
            onclick: move |_| on_toggle.call(()),
            "{icon}"
        }
    }
}

/// What the panel sends when `SAVE` is clicked: the difficulty, the glow and the starfield.
pub type PanelChoice = (Difficulty, Glow, bool);

/// The settings panel: difficulty, glow strength and the starfield, saved to `vectroids.cfg`.
///
/// Rendered as a sibling of the playfield (not inside the focused root), so keys typed while
/// it is open cannot reach the game's handlers.
#[component]
pub fn SettingsPanel(
    difficulty: Difficulty,
    glow: Glow,
    starfield: bool,
    on_apply: Callback<PanelChoice>,
    on_new_game: Callback,
    on_close: Callback,
) -> Element {
    let mut picked_difficulty = use_signal(|| difficulty);
    let mut picked_glow = use_signal(|| glow);
    let mut picked_starfield = use_signal(|| starfield);
    let mut cursor = use_signal(PanelCursor::default);

    let save = move || {
        let choice = (
            *picked_difficulty.peek(),
            *picked_glow.peek(),
            *picked_starfield.peek(),
        );
        // Writing `vectroids.cfg` stays on the caller's side (it also shows any error).
        on_apply.call(choice);
    };
    // The keyboard cursor: the highlighted row gets `.focus`, the footer button `.selected`.
    let row_class = move |row: usize| {
        if cursor().row == row {
            "group focus"
        } else {
            "group"
        }
    };
    let foot_class = move |foot: usize, base: &'static str| {
        let at = cursor();
        match (at.row == 3 && at.foot == foot, base) {
            (true, "close") => "close selected",
            (true, _) => "choice selected",
            (false, base) => base,
        }
    };

    rsx! {
        div {
            class: "panel",
            tabindex: "0",
            style: "outline: none;",
            onmounted: panel_focus,
            onkeydown: move |event| {
                let Some(key) = panel_event(&event) else { return };
                let (next, effect) = panel_key(cursor(), key);
                cursor.set(next);
                match effect {
                    PanelEffect::None => {}
                    PanelEffect::Difficulty(delta) => {
                        let now = picked_difficulty();
                        picked_difficulty.set(step_choice(&DIFFICULTIES, now, delta));
                    }
                    PanelEffect::Glow(delta) => {
                        picked_glow.set(step_choice(&GLOWS, picked_glow(), delta));
                    }
                    PanelEffect::ToggleStars => picked_starfield.toggle(),
                    PanelEffect::Save => save(),
                    PanelEffect::NewGame => on_new_game.call(()),
                    PanelEffect::Close => on_close.call(()),
                }
            },
            div { class: "panel-head",
                span { "SETTINGS" }
                button {
                    class: foot_class(2, "close"),
                    title: "Close (Esc)",
                    tabindex: "-1",
                    onclick: move |_| on_close.call(()),
                    "✕"
                }
            }
            div { class: row_class(0), "DIFFICULTY"
                for (value, label) in DIFFICULTIES {
                    button {
                        class: if picked_difficulty() == value { "choice active" } else { "choice" },
                        tabindex: "-1",
                        onclick: move |_| {
                            picked_difficulty.set(value);
                            cursor.set(PanelCursor { row: 0, ..cursor() });
                        },
                        {label}
                    }
                }
            }
            div { class: row_class(1), "GLOW"
                for (value, label) in GLOWS {
                    button {
                        class: if picked_glow() == value { "choice active" } else { "choice" },
                        tabindex: "-1",
                        onclick: move |_| {
                            picked_glow.set(value);
                            cursor.set(PanelCursor { row: 1, ..cursor() });
                        },
                        {label}
                    }
                }
            }
            div { class: row_class(2), "STARFIELD"
                label { class: "toggle",
                    input {
                        r#type: "checkbox",
                        tabindex: "-1",
                        checked: "{picked_starfield()}",
                        onchange: move |event| picked_starfield.set(event.checked()),
                    }
                    "drawing the drifting stars"
                }
            }
            div { class: "panel-foot",
                button {
                    class: foot_class(0, "choice"),
                    tabindex: "-1",
                    onclick: move |_| save(),
                    "SAVE"
                }
                button {
                    class: foot_class(1, "choice"),
                    tabindex: "-1",
                    onclick: move |_| on_new_game.call(()),
                    "NEW GAME"
                }
            }
            div { class: "dim nav-hint", "↑ ↓ row   ← → change   ENTER select   ESC close" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vectroids_core::config::Config;

    #[test]
    fn the_prompt_blinks_on_the_same_schedule_as_the_tui() {
        assert!(press_enter_visible(0.0));
        assert!(press_enter_visible(BLINK_ON - 0.01));
        assert!(!press_enter_visible(BLINK_ON + 0.01));
        assert!(press_enter_visible(BLINK_PERIOD + 0.01));
    }

    #[test]
    fn a_blinked_off_prompt_keeps_its_place_in_the_layout() {
        assert_eq!(prompt_class(true), "prompt");
        assert_eq!(prompt_class(false), "prompt off");
        let css = include_str!("../assets/style.css");
        assert!(
            css.contains(".overlay .prompt.off"),
            "style.css hides it with visibility"
        );
    }

    #[test]
    fn lives_collapse_to_a_capped_icon_count() {
        assert_eq!(lives_line(3), "▲▲▲ ×3");
        assert_eq!(lives_line(20), "▲▲▲▲▲▲▲▲ ×20");
    }

    #[test]
    fn the_wave_line_counts_down_in_minutes_and_seconds() {
        assert_eq!(wave_line(1, 60.0), "WAVE 1 · 1:00");
        assert_eq!(wave_line(2, 6.2), "WAVE 2 · 0:07");
        assert_eq!(wave_line(3, -1.0), "WAVE 3 · 0:00");
    }

    #[test]
    fn the_table_lists_ranked_zero_padded_rows() {
        let mut scores = HighScores::new();
        assert!(scores.insert("ANN", 300).is_ok());
        assert!(scores.insert("BOB", 50).is_ok());
        assert_eq!(
            high_score_rows(&scores),
            vec![" 1. ANN  000300", " 2. BOB  000050"]
        );
        assert_eq!(high_score_rows(&HighScores::new()), vec!["no scores yet"]);
    }

    #[test]
    fn long_names_widen_the_table_so_scores_line_up() {
        let mut scores = HighScores::new();
        assert!(scores.insert("Ridwan Alam", 900).is_ok());
        assert!(scores.insert("BOB", 50).is_ok());
        assert_eq!(
            high_score_rows(&scores),
            vec![" 1. Ridwan Alam  000900", " 2. BOB          000050"]
        );
    }

    #[test]
    fn the_name_hint_counts_characters_and_explains_bad_names() {
        assert_eq!(name_hint("Ridwan"), Ok(format!("6/{NAME_LEN}")));
        assert_eq!(name_hint("  Ridwan  "), Ok(format!("6/{NAME_LEN}")));
        assert_eq!(
            name_hint(""),
            Ok(format!("type a name first · 0/{NAME_LEN}"))
        );
        assert!(name_hint("A*B").is_err_and(|e| e.contains("letters, digits")));
        assert!(name_hint("this name is far too long").is_err());
    }

    #[test]
    fn the_config_text_round_trips_through_the_core_parser() {
        let cases = [
            (Difficulty::Normal, true),
            (Difficulty::Hard, false),
            (Difficulty::Easy, false),
        ];
        for (difficulty, starfield) in cases {
            let text = config_text(difficulty, starfield);
            assert_eq!(
                Config::try_from(text.as_str()).expect("the panel writes a valid file"),
                Config {
                    difficulty,
                    starfield,
                    ..Config::default()
                }
            );
        }
    }

    #[test]
    fn the_hud_hides_outside_a_game_and_shows_during_one() {
        assert!(!hud_visible(&Scene::Title));
        assert!(!hud_visible(&Scene::HighScores));
        assert!(hud_visible(&Scene::Playing));
        assert!(hud_visible(&Scene::Paused));
        assert!(hud_visible(&Scene::LifeLost { timer: 1.0 }));
        assert!(hud_visible(&Scene::GameOver { enter_name: None }));
    }

    #[test]
    fn arrow_keys_step_through_settings_and_stop_at_the_ends() {
        assert_eq!(
            step_choice(&DIFFICULTIES, Difficulty::Easy, 1),
            Difficulty::Normal
        );
        assert_eq!(
            step_choice(&DIFFICULTIES, Difficulty::Hard, 1),
            Difficulty::Hard
        );
        assert_eq!(step_choice(&GLOWS, Glow::Low, -1), Glow::Off);
        assert_eq!(step_choice(&GLOWS, Glow::Off, -1), Glow::Off);
    }

    #[test]
    fn the_pause_button_shows_only_during_a_game_and_flips_to_resume() {
        assert_eq!(pause_button(&Scene::Playing).map(|b| b.0), Some("⏸"));
        assert_eq!(pause_button(&Scene::Paused).map(|b| b.0), Some("▶"));
        assert_eq!(pause_button(&Scene::Title), None);
        assert_eq!(pause_button(&Scene::HighScores), None);
        assert_eq!(pause_button(&Scene::LifeLost { timer: 1.0 }), None);
        assert_eq!(pause_button(&Scene::GameOver { enter_name: None }), None);
    }
}
