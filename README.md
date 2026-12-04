# Vectroids

Vectroids is an Asteroids-style arcade game built in Rust for a university course. It renders bright wireframe shapes on a black background just like classic vector arcade monitors. Everything is written from scratch without a game engine or a physics library, so all the math, collision checks, asteroid splitting, and game loop logic live right inside this project.

The workspace includes two playable versions that share the exact same game logic.

- **Assignment 1** runs in your terminal using Ratatui and a Braille dot canvas, where every character cell holds a 2×4 grid of dots for smooth diagonal lines.
- **Assignment 2** reuses the same core library in a Dioxus desktop window with glowing SVG graphics, CRT scanlines, a settings panel, menus, and retro sound effects.
- **Compile-time macros** (`polygon!`, `shapes!`, and `glyphs!`) generate all ship and rock outlines along with the vector font used for the title and score in both versions.

| Assignment 1 (Terminal with Ratatui) | Assignment 2 (Desktop with Dioxus) |
|---|---|
| ![The terminal game: rocks drawn in Braille dots](docs/screenshots/tui-play.png) | ![The desktop game: neon wireframes with sparks and dust](docs/screenshots/gui-play.png) |

If you are new to this repo, jump to [Assignment 1 (Terminal Game)](#assignment-1-terminal-game) or [Assignment 2 (Desktop Game)](#assignment-2-desktop-game) for a screenshot walkthrough of how each Rust feature works in the game. You can also check [What Was Left Out](#what-was-left-out) for features that were intentionally skipped.

## How to Build and Run

Make sure you have Rust 1.89 or newer installed (Edition 2024).

```bash
rustup update stable
cargo run -p vectroids-tui --release   # Terminal version (Assignment 1)
cargo run -p vectroids-gui --release   # Desktop version (Assignment 2)
```

To run the full test and quality suite, use these commands.

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo doc --no-deps
```

### Moving the Project to Another PC

- **Skip the `target/` folder** when copying to a USB stick or another machine because it only holds local build files and will be rebuilt automatically. Copying `scores.txt` and `vectroids.cfg` is optional.
- **Install Rust 1.89+** from <https://rustup.rs> and make sure the new PC has internet access for the first build so Cargo can download the dependencies pinned in `Cargo.lock`.
- **On Windows**, the desktop app uses Microsoft Edge WebView2 (already included in Windows 10 and 11) and the MSVC build tools offered by the Rust installer.
- **On Linux**, install the WebView and audio development libraries before building. On Debian or Ubuntu, run `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev libasound2-dev pkg-config`.
- **Standalone assets** mean the CSS and sound files are compiled right into the desktop executable, so it runs from any folder. If a computer has no speakers, the game simply plays silently.
- **Save files** (`scores.txt` and `vectroids.cfg`) are read from and written to the folder where you launch the game.

### Best Terminals for the Terminal Version

The terminal game draws with Unicode Braille characters (`U+2800` to `U+28FF`), so it looks best in a modern terminal.

- **Windows Terminal** (tested) or **WezTerm** work great, and **Kitty** or **Alacritty** work well too.
- A smaller font size or fullscreen mode gives you sharper resolution, and the window should be at least 40×12 cells.
- You can resize the terminal at any time and the game will scale cleanly while keeping its proportions. The desktop version opens its own 1280×800 window and does not need a terminal.

## Assignment 1 (Terminal Game)

```bash
cargo run -p vectroids-tui --release
```

The goal for Assignment 1 was to build a console-only game using at least two course techniques. This terminal version delivers a full Asteroids game using **four** of them, namely phantom type parameters, `TryFrom` and `TryInto`, custom error handling, and closures with higher-order functions.

### Title Screen and Braille Graphics

![Terminal title screen: VECTROIDS in dotted vector letters, rocks drifting behind the help box](docs/screenshots/tui-title.png)

Instead of using plain letters or ASCII art, the game draws on a Ratatui Braille canvas. Each terminal cell acts as a tiny 2×4 dot grid, which makes diagonal lines look smooth like an old arcade screen. The `"VECTROIDS"` title, the score numbers, and every ship or rock outline are drawn from line segments while rocks drift in the background until you press Enter.

Here is a 3× zoom of the top-left corner during gameplay, where you can clearly see the individual Braille dots forming a rock, the ship, and flying wreckage.

![Close-up of the Braille dots: a rock outline, the ship and debris](docs/screenshots/tui-braille-zoom.png)

### Flying Around with Phantom Type Parameters

![Terminal gameplay in wave 2: split rocks, ship debris and rocks wrapping across the edges](docs/screenshots/tui-play.png)

As you fly around, the ship rotates smoothly, wraps from one edge of the screen to the other, and stays properly scaled when you resize the window. All of this math is protected at compile time by **phantom type parameters**. Every 2D point is a `Vec2<U>` tagged with a coordinate space so different spaces can never be mixed up.

| Coordinate Type | What It Represents |
|---|---|
| `Vec2<Local>` | A corner of a shape relative to its own center, such as the tip of the ship |
| `Vec2<World>` | A position inside the 160×100 game arena |
| `Vec2<Screen>` | A final dot in the terminal or pixel in the desktop window |

![Phantom types: Vec2<Local> goes through Transform::apply to Vec2<World>, then through Viewport::to_screen to Vec2<Screen>; adding World and Screen is a compile error](docs/diagrams/phantom.svg)

You can only convert between spaces through `Transform::apply` (Local to World) and `Viewport::to_screen` (World to Screen). Accidentally adding a world position to a screen position will not compile, which is verified by a `compile_fail` test.

```rust
let a: Vec2<World> = Vec2::new(1.0, 2.0);
let b: Vec2<Screen> = Vec2::new(3.0, 4.0);
let c = a + b; // Compile error because World and Screen cannot be mixed
```

See [math/vec2.rs](vectroids-core/src/math/vec2.rs) and [math/space.rs](vectroids-core/src/math/space.rs).

### Controls and File Parsing with `TryFrom`

Every key you press (arrows, WASD, Space, Shift, H, P, and so on) is converted into a game `Action` using `Action::try_from(Key)` in [keys.rs](vectroids-tui/src/keys.rs). Any key that is not bound simply returns an `UnboundKey` error and is ignored. The game also uses `TryFrom` to parse the settings file (`Config`), the high-score file (`HighScores`), difficulty levels (`Difficulty`), and asteroid sizes (`AsteroidSize`).

### Collisions and Explosions with Higher-Order Functions and Closures

Shooting a rock in wave 2 or later splits it into smaller pieces and bursts into dust and sparks, while crashing into a rock shatters your ship into tumbling wireframe edges.

![One physics step: GameState::step runs the SYSTEMS list of functions in order (move, collide, effects, game flow) and the result is drawn by draw_list](docs/diagrams/step.svg)

- **Higher-order functions** power the game loop and hit detection. Each physics step runs through a `SYSTEMS` list of stage functions in [game/mod.rs](vectroids-core/src/game/mod.rs), and `for_each_collision` in [collision.rs](vectroids-core/src/collision.rs) finds every touching pair and runs the hit handler you pass to it.
- **Closures** create and clean up visual effects. Emitter functions in [particles.rs](vectroids-core/src/particles.rs) return closures that spawn sparks, dust, and debris. Every step, `retain_mut` closures in [game/world.rs](vectroids-core/src/game/world.rs) update bullets and particles and remove expired ones so nothing leaks memory. Ratatui's `Canvas::paint` in [draw.rs](vectroids-tui/src/draw.rs) also renders through a closure.

### Game Over and High Scores

| Entering Arcade Initials | Top-10 High-Score Table |
|---|---|
| ![Terminal: new high score, entering initials](docs/screenshots/tui-initials.png) | ![Terminal: high-score table](docs/screenshots/tui-scores.png) |

The terminal version uses classic three-letter arcade initials. Both the terminal and desktop games save to the same `scores.txt` file, so scores from either version show up together.

### Custom Error Handling

![Terminal title screen with the warning: config: "difficulty" got "7", which is not a valid value](docs/screenshots/tui-config-warning.png)

In the screenshot above, `vectroids.cfg` contained an invalid line (`difficulty = 7`). Instead of crashing, the game displays a clear yellow warning on the title screen and continues running with default settings. Config parsing, score loading, and key mapping all use hand-written error types (`ConfigError`, `ScoreError`, `UnboundKey`, and others) that implement `Display`, `std::error::Error`, and `From`, propagated with `?`. There are no `unwrap()` or `expect()` calls anywhere in non-test core code.

### Assignment 1 Checklist

| Requirement | Status | Where It Lives |
|---|---|---|
| Console-only game (Ratatui) | ✅ Done | [vectroids-tui/](vectroids-tui/src/) |
| At least 2 techniques | ✅ 4 used | Covered in the sections above |
| Phantom type parameters | ✅ Done | `Vec2<Local / World / Screen>` with a `compile_fail` test |
| `TryFrom` and `TryInto` | ✅ Done | Keyboard input, config file, score file, difficulty, and rock sizes |
| Error handling | ✅ Done | Custom error types with safe fallbacks and no crashes |
| Closures and higher-order functions | ✅ Done | `for_each_collision`, particle emitters, `retain_mut`, and `SYSTEMS` |
| No game engine or physics crate | ✅ Done | Hand-written math, collision, and game loop |

## Assignment 2 (Desktop Game)

```bash
cargo run -p vectroids-gui --release
```

The goal for Assignment 2 was to build a GUI version of the game that adds at least two more techniques. The desktop version reuses `vectroids-core` without changing its game logic and adds **three** new techniques, namely `Arc`, `while let`, and `macro_rules!`.

### Title Screen with Glowing SVG Graphics

![Desktop title screen: neon VECTROIDS title, help box and drifting rocks](docs/screenshots/gui-title.png)

The core library outputs the exact same list of draw commands (`Vec<DrawCmd>`) for both front-ends. While the terminal turns those commands into Braille dots, the Dioxus desktop app renders them as crisp SVG lines with a neon glow filter, faint CRT scanlines, and a dark vignette around the edges. It also adds an HTML HUD for lives and wave timers, clickable buttons, a settings panel, and synthesized retro sound effects (lasers, rock explosions, ship crashes, engine rumble, and a two-tone heartbeat that speeds up as you clear rocks).

### Compile-Time Shapes and Vector Font with `macro_rules!`

Every polygon outline (the ship, thrust flame, five asteroid shapes, and flying saucer) and the entire 4×6 vector font for `0-9` and `A-Z` are generated at compile time by three macros in [macros.rs](vectroids-core/src/macros.rs).

- **`polygon!`** builds a single shape from `(x, y)` pairs and refuses to compile if there are fewer than 3 corners.
- **`shapes!`** generates all named wireframe tables in [shapes.rs](vectroids-core/src/shapes.rs).
- **`glyphs!`** builds the vector font in [font.rs](vectroids-core/src/font.rs) and refuses to compile if a point sits outside the grid or if a letter is defined twice.

Both front-ends share these tables, so the dotted title in the terminal version comes from the exact same macros.

### Smooth Gameplay with `Arc` and a Background Physics Thread

![Desktop gameplay in wave 2: rocks, dust clouds, orange sparks and the ship's thrust flame](docs/screenshots/gui-play.png)

Game physics always runs at a steady **120 updates per second** on its own background thread in [physics_thread.rs](vectroids-gui/src/physics_thread.rs), completely separate from the 60 FPS window renderer. The two threads share state safely using `Arc`.

- **`Arc<RwLock<Snapshot>>`** holds the latest rendered frame. The physics thread builds each new snapshot outside the lock and holds the write lock only for the brief swap, while the GUI reads snapshots about 60 times per second.
- **`Arc<AtomicBool>`** acts as the running flag. When you close the window, the flag is cleared and the physics thread finishes and joins cleanly.

### Settings and Pause Menus with `while let`

| Settings Panel (Game Keeps Running Behind It) | Pause Menu (Esc, P, or the ⏸ Button) |
|---|---|
| ![Desktop settings panel: difficulty, glow, starfield, SAVE and NEW GAME](docs/screenshots/gui-settings.png) | ![Desktop pause menu: RESUME, NEW GAME, MAIN MENU, SETTINGS, QUIT](docs/screenshots/gui-pause-menu.png) |

Every key press, menu click, and settings change (difficulty or starfield) is sent to the physics thread as a `Cmd` message over an `mpsc` channel. Before each physics update, the worker drains all waiting commands using `while let Ok(cmd) = rx.try_recv()`. The GUI also uses `while let` to drain incoming sound cues and high-score save requests so nothing is dropped between frames. Every menu works with both the mouse and the keyboard, and saving the settings panel writes straight to `vectroids.cfg`.

### Full-Name High Scores

| Entering a Name (Up to 16 Characters) | Top-10 High-Score Table |
|---|---|
| ![Desktop: new high score, typing "Demo Pilot"](docs/screenshots/gui-name-entry.png) | ![Desktop: high-score table with Demo Pilot first](docs/screenshots/gui-scores.png) |

When you set a high score in the desktop app, you can type a full name of up to 16 characters using letters, digits, spaces, and `- _ . '`. If you enter an invalid name, `validate_name` explains why right below the text box.

### Error Handling in the Desktop Version

![Desktop title screen showing the same config warning in yellow](docs/screenshots/gui-config-warning.png)

Just like the terminal version, a broken `vectroids.cfg` shows a yellow warning on the title screen and falls back to defaults. If the computer has no audio device, sound silently disables itself instead of crashing.

### Assignment 2 Checklist

| Requirement | Status | Where It Lives |
|---|---|---|
| Desktop GUI version (Dioxus) | ✅ Done | [vectroids-gui/](vectroids-gui/src/) |
| Same core reused with unchanged logic | ✅ Done | Both front-ends render the same `Vec<DrawCmd>` |
| At least 2 new techniques | ✅ 3 added | `Arc`, `while let`, and `macro_rules!` |
| `Arc` | ✅ Done | `Arc<RwLock<Snapshot>>` and `Arc<AtomicBool>` |
| `while let` | ✅ Done | Draining command, sound, and save channels |
| `macro_rules!` | ✅ Done | `polygon!`, `shapes!`, and `glyphs!` with compile-time checks |
| Extra polish | ✅ Done | Retro sound, settings panel, pause menu, mouse support, and full-name scores |

## What Was Left Out

- **Dropped stretch goals** include two-player local co-op, power-ups (shields, spread shot, slow motion), and input replays. The other two stretch goals, exact polygon collision and motion trails, were built.
- **The terminal app stays focused on Assignment 1**, so it does not have sound, mouse controls, a settings panel, a pause menu, or full-name entry. You can still configure it by editing `vectroids.cfg` directly.
- **Glow strength is session-only** because `vectroids.cfg` is owned by the core library and does not include a glow setting.
- **Older terminals without key-release events** fall back to holding a key for about 120 ms after each press or repeat, which can feel slightly less crisp than the desktop version.
- **No shortcuts were taken** with third-party engines, physics crates, `rand`, or `unsafe` code (`#![forbid(unsafe_code)]` is enforced in core).

## Controls

| Key | Action |
|---|---|
| `←` / `→` or `A` / `D` | Rotate left or right |
| `↑` or `W` | Thrust forward |
| `↓` or `S` | Reverse thrust (fly backwards) |
| `Space` | Fire (up to 4 bullets on screen at once) |
| `Shift` or `H` | Hyperspace jump (random spot with a 10% chance of exploding) |
| `P` | Pause or resume |
| `F` | Toggle the FPS counter |
| `Enter` | Start game or confirm selection |
| `Esc` | Open or close the pause menu in the GUI, or quit in the TUI |
| `Q` | Open the pause menu during a GUI game (press `Q` again to quit), or quit immediately in the TUI |

- **Physical key matching** in the desktop version ensures `WASD` stays in the same hand position on any keyboard layout.
- **Menu navigation** in the desktop version supports both mouse clicks and keyboard keys (`↑`/`↓` or `W`/`S` to move, `←`/`→` or `A`/`D` to change values, `Enter`/`Space` to select, and `Esc` to go back).
- **Top-right buttons** in the desktop version include a clickable pause/resume button (`⏸`/`▶`) and a settings gear (`⚙`). Closing a menu automatically returns keyboard focus to the game.

## How the Game Plays

- **Waves and splitting** start gently and ramp up over time. Wave 1 has slow rocks that vanish in one shot. Wave 2 splits large rocks into two medium rocks that vanish when hit. From wave 3 onward, large rocks split into two medium rocks and medium rocks split into two small rocks, scoring **20, 50, and 100 points**.
- **Timed waves** last 45 seconds each. Clearing the screen early brings a fresh batch of rocks for the current wave, and when the timer runs out the next wave begins with more rocks (4 up to 11) and faster speeds (up to 1.3×).
- **Auto-braking** slows the ship to a stop when you release thrust instead of drifting endlessly.
- **Flying saucers** cross the screen and shoot at you. Large saucers fire randomly (200 points), while small saucers appear once you reach 10,000 points and aim directly at you (1,000 points).
- **Exact hit detection** runs a quick circle check first and then tests the actual wireframe edges, so near-misses past the ship's nose do not count as hits.
- **Visual feedback** includes a fading ship trail, bullet streaks, particle bursts, screen shake, three starting lives, an extra life every 10,000 points, and 3 seconds of blinking invulnerability after respawning.

## Architecture Overview

![Architecture: vectroids-core feeds a 120 Hz physics thread that drains Cmd messages with while let, steps the game and swaps a Snapshot into Arc<RwLock<Snapshot>>, which the terminal and desktop front-ends read about 60 times per second](docs/diagrams/architecture.svg)

<details>
<summary>Text version of the diagram</summary>

```text
                    vectroids-core                    (no dependencies)
     phantom-typed math · entities · collision · effects · starfield
              game flow · draw_list(state) -> Vec<DrawCmd> (+hud text)
                       │                                ▲
        Vec<DrawCmd>   │                                │  Cmd::Input(Action, bool)
                       ▼                            (an mpsc channel)
          ┌────────────────────────┐          ┌────────────────────────┐
          │ vectroids-tui (A1)     │          │ vectroids-gui (A2)     │
          │ Ratatui Braille canvas │          │ Dioxus desktop SVG     │
          │ 2×4 dots per cell      │          │ neon glow + HTML UI    │
          │ + vector-font HUD text │          │ + synthesized sound    │
          └───────────┬────────────┘          └───────────┬────────────┘
                      ▼                                   ▼
        Shared threading model in both front-ends
        One thread owns GameState and steps it at a fixed 120 Hz.
        It drains commands with `while let`, builds a fresh Snapshot,
        and swaps it into `Arc<RwLock<Snapshot>>` under a brief write lock.
        The renderer copies the snapshot under a short read lock and draws it.
```

</details>

The diagrams were made with [Excalidraw](https://excalidraw.com). The editable sources are next to the images in [docs/diagrams/](docs/diagrams/): open a `.excalidraw` file at excalidraw.com to change it, then export it as SVG over the old image.

- **`vectroids-core`** has zero third-party dependencies and outputs renderer-agnostic `DrawCmd` instructions in [render.rs](vectroids-core/src/render.rs).
- **Wrap-around world math** treats the 160×100 arena like a seamless loop for movement, distances, collisions, trails, and edge ghost copies.
- **Deterministic simulation** uses a fixed `1/120 s` timestep and a custom xorshift64 RNG ([math/rng.rs](vectroids-core/src/math/rng.rs)), so physics never depends on frame rate and every test is reproducible.

## Rust Techniques Summary

| Technique | Assignment | Where to Find It |
|---|---|---|
| **Phantom type parameters** | A1 | [`Vec2<U>` (`Local`/`World`/`Screen`)](vectroids-core/src/math/vec2.rs) and [`Transform` / `Viewport` / `wrap`](vectroids-core/src/math/space.rs) |
| **`TryFrom` and `TryInto`** | A1 and A2 | [TUI keys](vectroids-tui/src/keys.rs), [GUI keys](vectroids-gui/src/keys.rs), [config parsing](vectroids-core/src/config.rs), [asteroid sizes](vectroids-core/src/entity/asteroid.rs), and [high scores](vectroids-core/src/score.rs) |
| **Error handling** | A1 and A2 | Hand-written [`ConfigError`](vectroids-core/src/config.rs), [`ScoreError`](vectroids-core/src/score.rs), `UnknownSize`, `UnknownDifficulty`, `UnknownTheme`, and `UnboundKey` |
| **Closures and higher-order functions** | A1 and A2 | [`Canvas::paint`](vectroids-tui/src/draw.rs), [`retain_mut` loops](vectroids-core/src/game/world.rs), [`for_each_collision`](vectroids-core/src/collision.rs), [particle emitters](vectroids-core/src/particles.rs), [`SYSTEMS` pipeline](vectroids-core/src/game/mod.rs), and [SVG node mapping](vectroids-gui/src/view.rs) |
| **`Arc`** | A2 | `Arc<RwLock<Snapshot>>` and `Arc<AtomicBool>` in [physics_thread.rs](vectroids-gui/src/physics_thread.rs) and [physics.rs](vectroids-tui/src/physics.rs) |
| **`while let`** | A2 | Draining `mpsc` command, sound, and save channels in [physics_thread.rs](vectroids-gui/src/physics_thread.rs) and [physics.rs](vectroids-tui/src/physics.rs) |
| **`macro_rules!`** | A2 | [`polygon!`, `shapes!`, and `glyphs!`](vectroids-core/src/macros.rs) used by [shapes.rs](vectroids-core/src/shapes.rs) and [font.rs](vectroids-core/src/font.rs) |

## Project Layout

```text
vectroids-core/            Zero-dependency game logic library
├── src/math/              Phantom-typed Vec2, transforms, wrap, and RNG
├── src/entity/            Ship, asteroid, bullet, saucer, and Entity trait
├── src/game/              Scene flow, waves, saucers, and world systems
├── src/…                  Shapes, font, HUD, particles, collision, trails, render, config, score
└── tests/                 Gameplay and file-based settings integration tests
vectroids-tui/             Ratatui terminal front-end
├── src/{app,keys,hud,draw,screens}.rs
└── src/physics.rs         Background physics thread for the terminal
vectroids-gui/             Dioxus desktop front-end
├── assets/                style.css and synthesized WAV sound effects
└── src/{main,physics_thread,view,keys,overlay,menus,sound}.rs
docs/screenshots/          Screenshots shown in this README
docs/diagrams/             Excalidraw diagrams (.svg images + editable .excalidraw sources)
```

## Technical Notes

- Core enforces `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, zero third-party dependencies, and zero `unwrap()` or `expect()` calls outside tests.
- The terminal app always restores your terminal cleanly on exit or panic, and the desktop app stops and joins its physics thread on exit while releasing held keys if the window loses focus.
- All **346 tests** pass with `cargo test --workspace`, including `compile_fail` doc tests for mixing coordinate units and invalid macro inputs, plus file-level persistence tests.
