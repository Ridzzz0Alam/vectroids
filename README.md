# Vectroids

Vectroids is an Asteroids-style arcade game built in Rust for a university course. It renders bright wireframe shapes on a black background just like classic vector arcade monitors. Everything is written from scratch without a game engine or a physics library, so all the math, collision checks, asteroid splitting, and game loop logic live right inside this project.

The workspace includes two playable versions that share the exact same game logic.

- **Assignment 1** runs in your terminal using Ratatui and a Braille dot canvas, where every character cell holds a 2×4 grid of dots for smooth diagonal lines.
- **Assignment 2** reuses the same core library in a Dioxus desktop window with glowing SVG graphics, CRT scanlines, a settings panel, menus, and retro sound effects.
- **Compile-time macros** (`polygon!`, `shapes!`, and `glyphs!`) generate all ship and rock outlines along with the vector font used for the title and score in both versions.

| Assignment 1 (Terminal with Ratatui) | Assignment 2 (Desktop with Dioxus) |
|---|---|
| ![The terminal game: rocks drawn in Braille dots](docs/screenshots/tui-play.png) | ![The desktop game: neon wireframes with sparks and dust](docs/screenshots/gui-play.png) |

If you are new to this repo, read the [Assignment 1 walkthrough](docs/assignment-1.md) or the [Assignment 2 walkthrough](docs/assignment-2.md) for a screenshot tour of how each Rust feature works in the game. You can also check [What Was Left Out](#what-was-left-out) for features that were intentionally skipped.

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

## The Two Assignments

Both assignments live in this one workspace and share the same game logic in `vectroids-core`. Each front-end is its own crate, so you can build and run them separately.

| | Assignment 1 (Terminal Game) | Assignment 2 (Desktop Game) |
|---|---|---|
| **Front-end** | Ratatui Braille canvas in the terminal | Dioxus desktop window with SVG graphics |
| **Folder** | [vectroids-tui/](vectroids-tui/src/) | [vectroids-gui/](vectroids-gui/src/) |
| **Run** | `cargo run -p vectroids-tui --release` | `cargo run -p vectroids-gui --release` |
| **Techniques** | Phantom type parameters, `TryFrom` and `TryInto`, error handling, closures and higher-order functions | `Arc`, `while let`, and `macro_rules!` |
| **Walkthrough** | [docs/assignment-1.md](docs/assignment-1.md) | [docs/assignment-2.md](docs/assignment-2.md) |

Each walkthrough shows every part of the game on a screenshot, explains the Rust technique behind it, and ends with a requirements checklist.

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
docs/assignment-{1,2}.md   Screenshot walkthroughs of the two assignments
docs/screenshots/          Screenshots used in the README and walkthroughs
docs/diagrams/             Excalidraw diagrams (.svg images + editable .excalidraw sources)
```

## Technical Notes

- Core enforces `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, zero third-party dependencies, and zero `unwrap()` or `expect()` calls outside tests.
- The terminal app always restores your terminal cleanly on exit or panic, and the desktop app stops and joins its physics thread on exit while releasing held keys if the window loses focus.
- All **346 tests** pass with `cargo test --workspace`, including `compile_fail` doc tests for mixing coordinate units and invalid macro inputs, plus file-level persistence tests.
