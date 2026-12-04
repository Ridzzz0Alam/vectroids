//! Vectroids desktop: a Dioxus window with the physics thread's snapshots (Phase 10).
//!
//! The playfield is the SVG in [`view`](vectroids_gui::view); on top of it, this file wires the
//! HTML layer (10.4: HUD boxes in `overlay`, the settings panel) and the audio (10.5: `sound`).
//! The game itself runs on the physics thread; the render loop only polls snapshots.

use std::{
    rc::Rc,
    sync::atomic::Ordering,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use dioxus::{
    desktop::{Config, LogicalSize, WindowBuilder},
    prelude::*,
};
use vectroids_core::{Action, GameState, HighScores, Scene, config};
use vectroids_gui::{
    keys::{HeldKeys, Key, QuitKey, quit_key},
    menus::{ConfirmMainMenu, PauseItem, PauseMenu},
    overlay::{
        GearButton, Hud, NameEntry, PanelChoice, PauseButton, Screens, SettingsPanel, config_text,
    },
    physics_thread::{Cmd, PhysicsThread},
    sound,
    view::{Glow, Playfield},
};

/// The CRT look, compiled in. `asset!()` only resolves under the `dx` CLI; with plain
/// `cargo run` it links a placeholder URL and no CSS loads, so the stylesheet goes into `<head>`.
const STYLE: &str = include_str!("../assets/style.css");
/// How often the render loop looks for a new snapshot (~60 Hz).
const FRAME: Duration = Duration::from_micros(16_667);
/// The high-score table, next to where the game is started (shared with the TUI).
const SCORES_FILE: &str = "scores.txt";

fn main() {
    let window = WindowBuilder::new()
        .with_title("Vectroids")
        .with_inner_size(LogicalSize::new(1280.0, 800.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_background_color((0, 0, 0, 255))
                .with_custom_head(format!("<style>{STYLE}</style>"))
                .with_menu(None),
        )
        .launch(App);
}

/// Starts the physics thread on the title screen with the saved scores and configured settings.
/// Returns the thread, any message worth showing (unreadable config or score file) and the
/// settings the settings panel starts from.
fn start_physics() -> Result<(Physics, Option<String>, config::Config), String> {
    let mut game = GameState::title(clock_seed());
    let (settings, config_error) = config::load(config::CONFIG_FILE);
    game.difficulty = settings.difficulty;
    if !settings.starfield {
        game.stars.clear();
    }
    let mut notices = Vec::new();
    if let Some(err) = config_error {
        notices.push(format!("config: {err}"));
    }
    match HighScores::load(SCORES_FILE) {
        Ok(scores) => game.high_scores = scores,
        Err(err) => notices.push(format!("{err}; starting a fresh table")),
    }
    let notice = (!notices.is_empty()).then(|| notices.join("  "));
    PhysicsThread::spawn(game)
        .map(|physics| (Physics(Rc::new(physics)), notice, settings))
        .map_err(|err| format!("could not start the physics thread: {err}"))
}

/// A different seed each run; the front-end may read the clock, the core may not.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

/// Shared handle to the physics thread, for component props (equal when it's the same thread).
#[derive(Clone)]
struct Physics(Rc<PhysicsThread>);

impl PartialEq for Physics {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn App() -> Element {
    let started = use_hook(start_physics);
    rsx! {
        {match started {
            Ok((physics, notice, settings)) => rsx! { Game { physics, notice, settings } },
            Err(message) => rsx! {
                div {
                    style: "color: #ff6060; font-family: monospace; padding: 2em; z-index: 2;",
                    "{message}"
                }
            },
        }}
    }
}

/// The running game: polls the physics thread at ~60 Hz, applies audio cues and redraws when a
/// new snapshot arrives.
#[component]
fn Game(physics: Physics, notice: Option<String>, settings: config::Config) -> Element {
    let initial = physics.0.snapshot().clone();
    let mut frame = use_signal(|| initial);
    let mut notice = use_signal(|| notice);
    let mut show_fps = use_signal(|| false);
    let fps = use_signal(|| 0u32);
    let mut panel_open = use_signal(|| false);
    let mut glow = use_signal(|| Glow::High);
    let live_settings = use_signal(|| settings);
    let audio = use_hook(|| Rc::new(sound::Audio::probe()));

    let poller = physics.0.clone();
    let sound_sink = audio.clone();
    let mut fps_writer = fps;
    use_future(move || {
        let physics = poller.clone();
        let audio = sound_sink.clone();
        async move {
            let mut last_beat = Instant::now();
            let mut fps_frames = 0u32;
            let mut fps_window = Instant::now();
            // A fixed-rate ticker, not `sleep(FRAME)` per loop: Windows timers round each sleep up
            // to ~15.6 ms steps, so 16.7 ms sleeps often took ~31 ms (~38 FPS). The interval
            // keeps its own schedule, so the rounding averages out to 60 Hz.
            let mut ticker = tokio::time::interval(FRAME);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                if let Some(scores) = physics.take_scores_to_save()
                    && let Err(err) = scores.save(SCORES_FILE)
                {
                    notice.set(Some(format!("could not save scores: {err}")));
                }
                // Cues come over their own channel, so none is lost between two polls.
                audio.apply_cues(physics.take_sound_cues());
                // Copy out under the read lock, then let go of it before touching the UI.
                let latest = {
                    let snapshot = physics.snapshot();
                    (snapshot.tick != frame.peek().tick).then(|| snapshot.clone())
                };
                if let Some(latest) = latest {
                    audio.set_thrust(latest.thrusting);
                    if matches!(latest.scene, Scene::Playing | Scene::LifeLost { .. }) {
                        let period = Duration::from_secs_f32(sound::heartbeat_period(
                            latest.rocks,
                            latest.wave,
                        ));
                        if last_beat.elapsed() >= period {
                            audio.beat();
                            last_beat += period;
                            // After a stall (window hidden, slow frame) resync instead of
                            // firing every missed beat at once.
                            if last_beat.elapsed() >= period {
                                last_beat = Instant::now();
                            }
                        }
                    } else {
                        last_beat = Instant::now();
                    }
                    frame.set(latest);
                    fps_frames += 1;
                    let measured = fps_window.elapsed().as_secs_f32();
                    if measured >= 1.0 {
                        fps_writer.set((fps_frames as f32 / measured) as u32);
                        fps_frames = 0;
                        fps_window = Instant::now();
                    }
                }
            }
        }
    });

    // Stop stepping as soon as the window goes away; the last `Rc` joins the thread on drop.
    // A table finished in the last frame before closing is still written out.
    let stopper = physics.0.clone();
    use_drop(move || {
        stopper.shared().running.store(false, Ordering::Release);
        if let Some(scores) = stopper.take_scores_to_save() {
            let _ = scores.save(SCORES_FILE); // the window is gone: nowhere left to report it
        }
    });

    // Keyboard: real key-down/up events from the focused root become `Cmd::Input` edges.
    let mut held = use_signal(HeldKeys::new);
    // The root element, so closing the settings panel can hand the keyboard back to the game.
    let mut root = use_signal(|| None::<Rc<MountedData>>);
    let focus_game = move || {
        if let Some(element) = root.peek().clone() {
            spawn(async move {
                let _ = element.set_focus(true).await;
            });
        }
    };
    // After the settings panel: back to the game, unless the pause menu (which focuses
    // itself when it reappears) is what the panel was opened from.
    let refocus = move || {
        if frame.peek().scene != Scene::Paused {
            focus_game();
        }
    };
    let on_down = physics.0.clone();
    let on_quit_key = physics.0.clone();
    let on_up = physics.0.clone();
    let on_blur = physics.0.clone();

    // Settings panel wiring: the panel is read-only about side effects; saving the
    // `vectroids.cfg` file and sending the live commands happens here.
    let apply_physics = physics.0.clone();
    let mut apply_open = panel_open;
    let mut apply_notice = notice;
    let mut apply_settings = live_settings;
    let on_apply = move |choice: PanelChoice| {
        let (difficulty, glow_choice, starfield) = choice;
        glow.set(glow_choice);
        match std::fs::write(config::CONFIG_FILE, config_text(difficulty, starfield)) {
            Err(err) => {
                apply_notice.set(Some(format!(
                    "could not save {}: {err}",
                    config::CONFIG_FILE
                )));
            }
            Ok(()) => {
                // The glow strength is a look choice, not a `vectroids.cfg` key, so core's
                // file format would reject it; it stays a session setting.
                let _ = apply_physics.send(Cmd::Difficulty(difficulty));
                let _ = apply_physics.send(Cmd::Starfield(starfield));
                apply_settings.set(config::Config {
                    difficulty,
                    starfield,
                    ..config::Config::default()
                });
            }
        }
        apply_open.set(false);
        refocus();
    };
    let on_new_game = physics.0.clone();
    let new_game_sender = move |_| {
        let _ = on_new_game.send(Cmd::NewGame);
        panel_open.set(false); // straight into the new game, keyboard on the playfield
        focus_game();
    };
    let on_toggle = move |_| {
        panel_open.toggle();
        if !panel_open() {
            refocus();
        }
    };
    let on_close = move |_| {
        panel_open.set(false);
        refocus();
    };

    // Pause menu (Esc / P during a game, arrows + Enter or the mouse). Leaving it hands the
    // keyboard back to the game; SETTINGS and MAIN MENU swap it for the panel / the question.
    let mut confirm_open = use_signal(|| false);
    let pause_physics = physics.0.clone();
    let on_pause_choice = move |item: PauseItem| match item {
        PauseItem::Resume => {
            let _ = pause_physics.send(Cmd::Pause);
            focus_game();
        }
        PauseItem::NewGame => {
            let _ = pause_physics.send(Cmd::NewGame);
            panel_open.set(false);
            focus_game();
        }
        PauseItem::MainMenu => confirm_open.set(true),
        PauseItem::Settings => panel_open.set(true),
        PauseItem::Quit => dioxus::desktop::window().close(),
    };
    // "Your progress will be lost": YES goes to the title, NO back to the pause menu.
    // On YES the question stays up until the title arrives (no flash of the pause menu).
    let confirm_physics = physics.0.clone();
    let on_confirm = move |yes: bool| {
        if yes {
            let _ = confirm_physics.send(Cmd::MainMenu);
        } else {
            confirm_open.set(false);
        }
    };
    // Whenever the game stops being paused (resume, new game, main menu), the menus are gone:
    // clear the question and give the keyboard back to the playfield.
    let paused = use_memo(move || frame.read().scene == Scene::Paused);
    use_effect(move || {
        if !paused() {
            confirm_open.set(false);
            if !*panel_open.peek() {
                focus_game();
            }
        }
    });
    // The on-screen ⏸ / ▶ button does what Esc does, then gives the keyboard back.
    let click_physics = physics.0.clone();
    let on_pause_click = move |_| {
        let _ = click_physics.send(Cmd::Pause);
        confirm_open.set(false);
        panel_open.set(false);
        focus_game();
    };

    // New high score: the name box sends the checked name, then the table takes the keys.
    let name_physics = physics.0.clone();
    let on_name = move |name: String| {
        let _ = name_physics.send(Cmd::SubmitName(name));
        refocus();
    };
    let scene = frame.read().scene.clone();
    let score = frame.read().score;

    // New game starts wave 1 with the current difficulty (the panel's only other action).
    rsx! {
        div {
            class: "screen",
            // Focusable and focused at start, so key events reach it without a click first.
            tabindex: "0",
            autofocus: true,
            style: "outline: none;",
            onmounted: move |event| async move {
                let element = event.data();
                root.set(Some(element.clone()));
                let _ = element.set_focus(true).await;
            },
            onkeydown: move |event| {
                let code = event.code();
                if Action::try_from(Key(code)).is_ok() {
                    event.prevent_default(); // no page scrolling on Space / arrows
                }
                match held.write().press(code) {
                    // F is view-only: the GUI shows its own FPS readout now.
                    Some(Action::ToggleFps) => show_fps.toggle(),
                    // Esc / Q open the pause menu mid-game; they only quit outside a game.
                    Some(Action::Quit) => match quit_key(&frame.peek().scene, code) {
                        QuitKey::TogglePause => {
                            on_quit_key.send(Cmd::Pause);
                        }
                        QuitKey::Quit => dioxus::desktop::window().close(),
                        QuitKey::Ignore => {}
                    },
                    Some(action) => {
                        on_down.send(Cmd::Input(action, true));
                    }
                    None => {}
                }
            },
            onkeyup: move |event| {
                if let Some(action) = held.write().release(event.code()) {
                    on_up.send(Cmd::Input(action, false));
                }
            },
            // Focus gone (alt-tab): key-ups won't arrive, so let go of everything now.
            onblur: move |_| {
                for action in held.write().release_all() {
                    on_blur.send(Cmd::Input(action, false));
                }
            },
            Playfield { snapshot: frame, glow: glow() }
        }
        Screens { snapshot: frame, notice: notice() }
        // One menu at a time, so the one on screen owns the keyboard.
        if scene == Scene::Paused && confirm_open() {
            ConfirmMainMenu { on_answer: on_confirm }
        } else if scene == Scene::Paused && !panel_open() {
            PauseMenu { on_choose: on_pause_choice }
        }
        if matches!(scene, Scene::GameOver { enter_name: Some(_) }) {
            NameEntry { score, on_submit: on_name }
        }
        PauseButton { scene: scene.clone(), on_toggle: on_pause_click }
        GearButton { open: panel_open(), on_toggle }
        if panel_open() {
            SettingsPanel {
                difficulty: live_settings().difficulty,
                glow: glow(),
                starfield: live_settings().starfield,
                on_apply,
                on_new_game: new_game_sender,
                on_close,
            }
        }
        Hud { snapshot: frame, fps: fps, show_fps: show_fps() }
        if let Some(text) = notice() {
            div {
                class: "notice",
                style: "position: absolute; left: 1em; bottom: 1em; color: #ffd060; font-family: monospace;",
                "{text}"
            }
        }
    }
}
