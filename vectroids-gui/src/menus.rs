//! Keyboard-driven menus: the pause menu, the "back to the main menu?" confirmation and the
//! settings panel's cursor. Every menu works with the mouse *and* the keys:
//! ↑ / ↓ (or W / S) move, ← / → (or A / D) change a setting, Enter / Space choose, Esc goes back.
//!
//! The key handling is plain functions over small cursor values, so it is unit-tested without
//! a window; the components only draw the cursor and call back.

use dioxus::prelude::*;

/// What a key means inside a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    /// Move up (↑ / W).
    Prev,
    /// Move down (↓ / S).
    Next,
    /// Change a value down / move left (← / A).
    Left,
    /// Change a value up / move right (→ / D).
    Right,
    /// Choose the highlighted item (Enter / Space).
    Activate,
    /// Leave the menu (Esc / P).
    Back,
    /// Quit the game (Q, pause menu only).
    Quit,
}

/// Maps a key to its menu meaning; `None` for keys menus ignore.
#[must_use]
pub fn menu_key(code: Code) -> Option<MenuKey> {
    let key = match code {
        Code::ArrowUp | Code::KeyW => MenuKey::Prev,
        Code::ArrowDown | Code::KeyS => MenuKey::Next,
        Code::ArrowLeft | Code::KeyA => MenuKey::Left,
        Code::ArrowRight | Code::KeyD => MenuKey::Right,
        Code::Enter | Code::NumpadEnter | Code::Space => MenuKey::Activate,
        Code::Escape | Code::KeyP => MenuKey::Back,
        Code::KeyQ => MenuKey::Quit,
        _ => return None,
    };
    Some(key)
}

/// `index` moved by `delta` places in a list of `len`, wrapping around both ends.
#[must_use]
pub fn wrap_step(index: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let len = len as isize;
    ((index as isize + delta).rem_euclid(len)) as usize
}

/// `index` moved by `delta` places, stopping at the ends (for setting values).
#[must_use]
pub fn clamp_step(index: usize, len: usize, delta: isize) -> usize {
    let last = len.saturating_sub(1) as isize;
    (index as isize + delta).clamp(0, last) as usize
}

/// One pause-menu entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseItem {
    /// Back to the game.
    Resume,
    /// Throw this game away and start a fresh one.
    NewGame,
    /// Back to the title screen (asks first: the game is lost).
    MainMenu,
    /// Open the settings panel.
    Settings,
    /// Close the window.
    Quit,
}

/// The pause menu's entries, top to bottom.
pub const PAUSE_ITEMS: [PauseItem; 5] = [
    PauseItem::Resume,
    PauseItem::NewGame,
    PauseItem::MainMenu,
    PauseItem::Settings,
    PauseItem::Quit,
];

/// What a key does in the pause menu: move the highlight, or choose an entry.
/// Returns the new highlight and the chosen entry, if any.
#[must_use]
pub fn pause_menu_key(selected: usize, key: MenuKey) -> (usize, Option<PauseItem>) {
    let len = PAUSE_ITEMS.len();
    match key {
        MenuKey::Prev => (wrap_step(selected, len, -1), None),
        MenuKey::Next => (wrap_step(selected, len, 1), None),
        MenuKey::Activate => (selected, PAUSE_ITEMS.get(selected).copied()),
        MenuKey::Back => (selected, Some(PauseItem::Resume)),
        MenuKey::Quit => (selected, Some(PauseItem::Quit)),
        MenuKey::Left | MenuKey::Right => (selected, None),
    }
}

/// What a key does in the yes/no confirmation (0 = NO, 1 = YES; NO is the safe default).
/// Returns the new highlight and the answer, if one was given.
#[must_use]
pub fn confirm_key(selected: usize, key: MenuKey) -> (usize, Option<bool>) {
    match key {
        MenuKey::Prev | MenuKey::Next | MenuKey::Left | MenuKey::Right => {
            (1 - selected.min(1), None)
        }
        MenuKey::Activate => (selected, Some(selected == 1)),
        MenuKey::Back => (selected, Some(false)),
        MenuKey::Quit => (selected, None),
    }
}

/// Focuses a menu box as soon as it appears, so its keys work without a click.
async fn grab_focus(event: Event<MountedData>) {
    let _ = event.data().set_focus(true).await;
}

/// Handles one keydown in a menu box: the key never reaches the game behind it.
fn menu_event(event: &Event<KeyboardData>) -> Option<MenuKey> {
    event.stop_propagation();
    let key = menu_key(event.code());
    if key.is_some() {
        event.prevent_default(); // no native button click or page scroll on top of ours
    }
    key
}

/// The pause menu: resume, start over, go back to the title, open the settings or quit.
#[component]
pub fn PauseMenu(on_choose: Callback<PauseItem>) -> Element {
    let mut selected = use_signal(|| 0_usize);
    rsx! {
        div { class: "overlay",
            div {
                class: "box menu",
                tabindex: "0",
                style: "outline: none;",
                onmounted: grab_focus,
                onkeydown: move |event| {
                    if let Some(key) = menu_event(&event) {
                        let (next, chosen) = pause_menu_key(selected(), key);
                        selected.set(next);
                        if let Some(item) = chosen {
                            on_choose.call(item);
                        }
                    }
                },
                div { class: "prompt", "PAUSED" }
                div { class: "spacing" }
                for (index, item) in PAUSE_ITEMS.into_iter().enumerate() {
                    button {
                        class: pause_class(item, index == selected()),
                        tabindex: "-1",
                        onmouseenter: move |_| selected.set(index),
                        onclick: move |_| on_choose.call(item),
                        {pause_label(item)}
                        if let Some(hint) = pause_hint(item) {
                            span { class: "key", "{hint}" }
                        }
                    }
                }
                div { class: "dim nav-hint", "↑ ↓ move   ENTER choose" }
            }
        }
    }
}

/// The button text of a pause-menu entry.
#[must_use]
pub fn pause_label(item: PauseItem) -> &'static str {
    match item {
        PauseItem::Resume => "RESUME",
        PauseItem::NewGame => "NEW GAME",
        PauseItem::MainMenu => "MAIN MENU",
        PauseItem::Settings => "SETTINGS",
        PauseItem::Quit => "QUIT",
    }
}

fn pause_hint(item: PauseItem) -> Option<&'static str> {
    match item {
        PauseItem::Resume => Some("ESC / P"),
        PauseItem::Quit => Some("Q"),
        _ => None,
    }
}

fn pause_class(item: PauseItem, selected: bool) -> &'static str {
    match (item, selected) {
        (PauseItem::Quit, true) => "menu-btn danger selected",
        (PauseItem::Quit, false) => "menu-btn danger",
        (_, true) => "menu-btn selected",
        (_, false) => "menu-btn",
    }
}

/// "Back to the main menu?": NO keeps playing (the default), YES ends the game.
#[component]
pub fn ConfirmMainMenu(on_answer: Callback<bool>) -> Element {
    let mut selected = use_signal(|| 0_usize);
    let class = move |index: usize| match (index, selected() == index) {
        (1, true) => "menu-btn danger selected",
        (1, false) => "menu-btn danger",
        (_, true) => "menu-btn selected",
        (_, false) => "menu-btn",
    };
    rsx! {
        div { class: "overlay",
            div {
                class: "box menu",
                tabindex: "0",
                style: "outline: none;",
                onmounted: grab_focus,
                onkeydown: move |event| {
                    if let Some(key) = menu_event(&event) {
                        let (next, answer) = confirm_key(selected(), key);
                        selected.set(next);
                        if let Some(yes) = answer {
                            on_answer.call(yes);
                        }
                    }
                },
                div { class: "prompt", "RETURN TO MAIN MENU?" }
                div { class: "spacing" }
                div { class: "help", "Are you sure you want to close this game?" }
                div { class: "help", "Your progress will be lost." }
                div { class: "spacing" }
                button {
                    class: class(0),
                    tabindex: "-1",
                    onmouseenter: move |_| selected.set(0),
                    onclick: move |_| on_answer.call(false),
                    "NO, KEEP PLAYING"
                    span { class: "key", "ESC" }
                }
                button {
                    class: class(1),
                    tabindex: "-1",
                    onmouseenter: move |_| selected.set(1),
                    onclick: move |_| on_answer.call(true),
                    "YES, MAIN MENU"
                }
            }
        }
    }
}

/// The settings panel's rows, top to bottom.
pub const PANEL_ROWS: usize = 4;
/// The footer row's buttons, left to right: SAVE, NEW GAME, CLOSE.
pub const PANEL_FOOT: usize = 3;

/// Where the keyboard is in the settings panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelCursor {
    /// 0 difficulty, 1 glow, 2 starfield, 3 the footer buttons.
    pub row: usize,
    /// Which footer button (0 SAVE, 1 NEW GAME, 2 CLOSE) while on the footer row.
    pub foot: usize,
}

/// What a key asks the settings panel to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelEffect {
    /// Nothing besides (maybe) moving the cursor.
    None,
    /// Pick the previous (-1) or next (+1) difficulty.
    Difficulty(isize),
    /// Pick the previous (-1) or next (+1) glow strength.
    Glow(isize),
    /// Flip the starfield checkbox.
    ToggleStars,
    /// Press SAVE.
    Save,
    /// Press NEW GAME.
    NewGame,
    /// Close the panel without saving.
    Close,
}

/// Moves the panel cursor for `key` and says what, if anything, to change.
#[must_use]
pub fn panel_key(cursor: PanelCursor, key: MenuKey) -> (PanelCursor, PanelEffect) {
    let PanelCursor { row, foot } = cursor;
    let moved = |row| PanelCursor { row, foot };
    let effect = |delta| match row {
        0 => PanelEffect::Difficulty(delta),
        1 => PanelEffect::Glow(delta),
        2 => PanelEffect::ToggleStars,
        _ => PanelEffect::None,
    };
    match key {
        MenuKey::Prev => (moved(wrap_step(row, PANEL_ROWS, -1)), PanelEffect::None),
        MenuKey::Next => (moved(wrap_step(row, PANEL_ROWS, 1)), PanelEffect::None),
        MenuKey::Left if row == 3 => (
            PanelCursor {
                row,
                foot: clamp_step(foot, PANEL_FOOT, -1),
            },
            PanelEffect::None,
        ),
        MenuKey::Right if row == 3 => (
            PanelCursor {
                row,
                foot: clamp_step(foot, PANEL_FOOT, 1),
            },
            PanelEffect::None,
        ),
        MenuKey::Left => (cursor, effect(-1)),
        MenuKey::Right => (cursor, effect(1)),
        MenuKey::Activate => match (row, foot) {
            (3, 0) => (cursor, PanelEffect::Save),
            (3, 1) => (cursor, PanelEffect::NewGame),
            (3, _) => (cursor, PanelEffect::Close),
            (2, _) => (cursor, PanelEffect::ToggleStars),
            // On a choice row Enter just moves on, so ↓-free "Enter, Enter, …" reaches SAVE.
            _ => (moved(row + 1), PanelEffect::None),
        },
        MenuKey::Back => (cursor, PanelEffect::Close),
        MenuKey::Quit => (cursor, PanelEffect::None),
    }
}

/// Handles one keydown in the settings panel (same rules as the menus).
#[must_use]
pub fn panel_event(event: &Event<KeyboardData>) -> Option<MenuKey> {
    menu_event(event)
}

/// Focuses the settings panel when it opens.
pub async fn panel_focus(event: Event<MountedData>) {
    grab_focus(event).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wasd_enter_and_escape_have_menu_meanings() {
        assert_eq!(menu_key(Code::ArrowUp), Some(MenuKey::Prev));
        assert_eq!(menu_key(Code::KeyS), Some(MenuKey::Next));
        assert_eq!(menu_key(Code::ArrowLeft), Some(MenuKey::Left));
        assert_eq!(menu_key(Code::KeyD), Some(MenuKey::Right));
        assert_eq!(menu_key(Code::Enter), Some(MenuKey::Activate));
        assert_eq!(menu_key(Code::Space), Some(MenuKey::Activate));
        assert_eq!(menu_key(Code::Escape), Some(MenuKey::Back));
        assert_eq!(menu_key(Code::KeyQ), Some(MenuKey::Quit));
        assert_eq!(menu_key(Code::KeyX), None);
    }

    #[test]
    fn stepping_wraps_round_lists_and_stops_at_value_ends() {
        assert_eq!(wrap_step(0, 5, -1), 4);
        assert_eq!(wrap_step(4, 5, 1), 0);
        assert_eq!(wrap_step(0, 0, 1), 0);
        assert_eq!(clamp_step(0, 3, -1), 0);
        assert_eq!(clamp_step(2, 3, 1), 2);
        assert_eq!(clamp_step(1, 3, 1), 2);
    }

    #[test]
    fn the_pause_menu_moves_with_arrows_and_chooses_with_enter() {
        let (down, none) = pause_menu_key(0, MenuKey::Next);
        assert_eq!((down, none), (1, None));
        let (down, _) = pause_menu_key(down, MenuKey::Next);
        assert_eq!(
            pause_menu_key(down, MenuKey::Activate).1,
            Some(PauseItem::MainMenu)
        );
        assert_eq!(pause_menu_key(0, MenuKey::Prev).0, PAUSE_ITEMS.len() - 1);
        assert_eq!(pause_menu_key(3, MenuKey::Back).1, Some(PauseItem::Resume));
        assert_eq!(pause_menu_key(0, MenuKey::Quit).1, Some(PauseItem::Quit));
        assert_eq!(pause_menu_key(2, MenuKey::Left), (2, None));
    }

    #[test]
    fn the_confirmation_defaults_to_no_and_escape_means_no() {
        assert_eq!(confirm_key(0, MenuKey::Activate), (0, Some(false)));
        let (yes, _) = confirm_key(0, MenuKey::Right);
        assert_eq!(confirm_key(yes, MenuKey::Activate), (1, Some(true)));
        assert_eq!(confirm_key(1, MenuKey::Next), (0, None));
        assert_eq!(confirm_key(1, MenuKey::Back).1, Some(false));
        assert_eq!(confirm_key(0, MenuKey::Quit), (0, None));
    }

    #[test]
    fn the_settings_cursor_changes_values_and_presses_footer_buttons() {
        let start = PanelCursor::default();
        assert_eq!(
            panel_key(start, MenuKey::Right).1,
            PanelEffect::Difficulty(1)
        );
        let (glow_row, _) = panel_key(start, MenuKey::Next);
        assert_eq!(panel_key(glow_row, MenuKey::Left).1, PanelEffect::Glow(-1));
        let (stars, _) = panel_key(glow_row, MenuKey::Activate);
        assert_eq!(stars.row, 2, "Enter on a choice row moves down");
        assert_eq!(
            panel_key(stars, MenuKey::Activate).1,
            PanelEffect::ToggleStars
        );
        let (foot, _) = panel_key(stars, MenuKey::Next);
        assert_eq!(panel_key(foot, MenuKey::Activate).1, PanelEffect::Save);
        let (new_game, _) = panel_key(foot, MenuKey::Right);
        assert_eq!(
            panel_key(new_game, MenuKey::Activate).1,
            PanelEffect::NewGame
        );
        let (close, _) = panel_key(new_game, MenuKey::Right);
        let (still_close, _) = panel_key(close, MenuKey::Right);
        assert_eq!(
            panel_key(still_close, MenuKey::Activate).1,
            PanelEffect::Close
        );
        assert_eq!(
            panel_key(start, MenuKey::Prev).0.row,
            3,
            "up from the top wraps"
        );
        assert_eq!(panel_key(start, MenuKey::Back).1, PanelEffect::Close);
    }
}
