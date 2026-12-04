# vectroids

An Asteroids-style arcade game rendered the way the originals looked: bright wireframes
on a black screen. Written in Rust for a university course, hand-writing everything an
engine would normally own — there is **no game engine and no physics crate**: maths,
collision, splitting and the game loop are in the assignment.

- **Assignment 1:** the game as a terminal UI — a Ratatui **Braille canvas** where each
  character cell is a 2×4 dot grid, so wireframes look smooth like a vector monitor.
- **Assignment 2:** the same game core reused by a **Dioxus desktop GUI** drawing the same
  draw list as SVG with a neon glow, scanlines and a CRT vignette — with the physics
  running on its **own thread** ([`Arc`], `while let`), real key-down/up handling, an HTML
  HUD + settings panel and synthesized retro sound (rodio).
- `macro_rules!` (`polygon!`, `shapes!`, `glyphs!`) builds all shape tables and the vector
  font both front-ends draw their score and title with.

![GIF placeholder](https://example.com/gif-placeholder)

> **GIF:** record a minute of play for this slot with
> [asciinema](https://asciinema.org/) + [agg](https://github.com/asciinema/agg):
> `asciinema rec vectroids.cast` then `agg vectroids.cast vectroids.gif`,
> or use any screen recorder.
> **GUI screenshot:** a second slot for the desktop version — capture the window title bar
> showing the neon glow (a plain screenshot, or the same GIF pipeline on the window).

## Build & run

```bash
rustup update stable            # edition 2024; needs Rust 1.89 or newer
cargo run -p vectroids-tui --release   # Assignment 1: the terminal game
cargo run -p vectroids-gui --release   # Assignment 2: the desktop game
```

For development checks:

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo doc --no-deps
```

### Moving the project to another PC (e.g. on a USB stick)

- **Copy everything except `target/`.** It is only build output (several GB, specific to
  this PC) and is rebuilt on the new machine. `scores.txt` / `vectroids.cfg` are optional.
- The new PC needs **Rust 1.89+** (`rustc --version`; install from <https://rustup.rs>) and
  **internet access for the first build**, which downloads the crates pinned in `Cargo.lock`.
  The first release build takes several minutes.
- **Windows:** the GUI uses the Microsoft Edge **WebView2** runtime (built into
  Windows 10/11) and needs the MSVC build tools that the Rust installer offers.
- **Linux:** install the WebView and audio libraries first, e.g. on Debian/Ubuntu:
  `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev libasound2-dev pkg-config`.
- The CSS and the sound samples are compiled into the executable, so the built
  `vectroids-gui` runs from any folder. A PC without speakers just plays silently.
- High scores and settings are saved in the folder you start the game from.

## Recommended terminals (for the TUI)

The terminal game needs a real terminal that renders Braille patterns (`U+2800`–`U+28FF`)
well:

- **Windows Terminal** (tested) or **WezTerm**,
- Kitty or Alacritty also work.
- A smaller font size (or fullscreen) gives higher resolution, and the terminal
  **must be at least ~40×12 cells**.

Resize any time — the game letterboxes and keeps its aspect ratio. The GUI needs no
terminal at all; it opens its own 1280×800 window.

## Controls

| Key | Action |
|---|---|
| `←` / `→` or `A` / `D` | rotate |
| `↑` or `W` | thrust |
| `↓` or `S` | reverse (fly backwards) |
| `Space` | fire (at most 4 shots on screen) |
| `Shift` or `H` | hyperspace (random spot, ~10 % chance you blow up) |
| `P` | pause |
| `F` | toggle the FPS readout |
| `Enter` | confirm (start game, continue) |
| `Esc` | GUI: pause menu during a game (Esc again resumes), quit elsewhere; TUI: quit |
| `Q` | quit (GUI: opens the pause menu during a game, Q there quits) |

Keys are matched by **physical position** in the GUI, so `WASD` stays where your hands
expect it on any layout. The GUI's **pause menu** (Esc or P) has RESUME, NEW GAME, MAIN MENU,
SETTINGS and QUIT; MAIN MENU asks first, since the running game is lost. Every GUI menu and
the settings panel work with the mouse **or the keyboard**: ↑ / ↓ (W / S) move, ← / → (A / D)
change a setting, Enter / Space choose, Esc goes back. A new high score in the GUI asks for your **full name** in a text
box (up to 16 characters: letters, digits, spaces and `- _ . '`; a bad name is explained
under the box). The terminal keeps arcade-style initials: rotate to the letter, fire to
lock each of the three positions.

The **GUI adds mouse affordances**: during a game a ⏸ button (left of the gear) pauses and
opens the pause menu, turning into ▶ to resume; the ⚙ gear opens a settings panel — difficulty,
glow strength (session setting; the config file's format is owned by core) and the
starfield, `SAVE`d to `vectroids.cfg` — plus a `NEW GAME` button. Closing the panel (or starting a new game) hands the
keyboard straight back to the game.

## What you play

- Rocks spawn on the edges, drift and tumble. **Wave 1** is a warm-up: slow rocks that
  vanish when shot. **Wave 2** eases you in: large rocks split into two medium, which
  vanish. From **wave 3** on, large split into two medium, medium into two small, small
  vanish — scoring **20 / 50 / 100**.
- Each wave lasts **45 seconds** (the HUD counts it down). Clear the rocks early and a
  fresh batch of the same wave arrives; when the time is up the next wave starts —
  more rocks (4, then 5, … capped at 11) and faster ones (full speed by wave 3, then
  5 % per wave up to 1.3×).
- The ship **brakes on its own** when you let go of thrust, so it stops instead of
  drifting; the title screen stays put until you press Enter.
- A flying **saucer** crosses the screen and shoots at you: the large one fires randomly,
  the small one *aims* — it appears once you reach 10,000 points. 200 / 1000 points to
  shoot it down.
- Hits are exact: a quick circle test rules out far-apart pairs, then the real
  wireframe outlines are checked (edges crossing, one shape inside the other), so a
  bullet that passes the ship's nose or a rock grazing its notch is a near-miss, not a death.
- The ship leaves a fading trail of its last positions and every shot has a short
  streak, both drawn dim underneath the solid shapes.
- Three lives, one extra life per 10,000 points, 3 seconds of blinking invulnerability
  after a respawn.
- Top-10 high scores persist in `scores.txt` next to the game; `vectroids.cfg`
  (`difficulty = 2`, `starfield = true`, `color_theme = neon`) is loaded at startup —
  a missing file means defaults, a broken file shows a warning on the title screen and
  the game keeps running. Nothing ever crashes over a bad file, and the settings panel
  writes the same file.
- **Sound** (GUI): laser, rock break, ship crash, saucer hit, the engine rumble and the
  classic two-tone heartbeat that speeds up as the rocks thin out. Synthesized samples
  live in `assets/sound/` and are compiled into the executable; without a sound device the game plays silently instead of
  failing.

## Architecture in one picture

```
                    vectroids-core                    (no dependencies)
     phantom-typed maths · entities · collision · effects · starfield
              game flow · draw_list(state) -> Vec<DrawCmd> (+hud text)
                       │                                ▲
        Vec<DrawCmd>   │                                │  Cmd::Input(Action, bool)
                       ▼                            (an mpsc channel)
          ┌────────────────────────┐          ┌────────────────────────┐
          │ vectroids-tui (A1)     │          │ vectroids-gui (A2)     │
          │ Ratatui Braille canvas │          │ Dioxus desktop, SVG    │
          │ 2×4 dots per cell      │          │ viewBox = world size,  │
          │ + vector-font HUD text │          │ neon glow + HTML boxes │
          └───────────┬────────────┘          └───────────┬────────────┘
                      ▼                                   ▼
        physics thread, the same design in both (TUI since 9.2):
        ONE thread owns the GameState and steps it at a fixed 120 Hz
        (`GameState::step(dt, &InputState)`, pure and deterministic),
        `while let`-drains commands, then swaps whole snapshots into
        an `Arc<RwLock<Snapshot>>` — the write lock is held only for
        the swap, never during `step`. The renderer copies a snapshot
        out under a short read lock and translates only the commands.
```

- `vectroids-core` is a **dependency-free library**. It outputs a renderer-agnostic
  `Vec<DrawCmd>` ([render.rs](vectroids-core/src/render.rs)); each front-end only
  translates commands into dots, braille or SVG elements and input into `Action`s.
- Coordinates are **phantom-typed**: `Vec2<Local>`, `Vec2<World>`, `Vec2<Screen>` do not
  mix; the only bridges are `Transform::apply` and `Viewport::to_screen`
  ([math/vec2.rs](vectroids-core/src/math/vec2.rs), [math/space.rs](vectroids-core/src/math/space.rs)).
  A `compile_fail` doc test proves mixing `World` + `Screen` does not compile.
- Physics runs at a fixed 120 Hz step (`DT`) behind a frame-separator accumulator,
  on the front-end's own thread; rendering targets ~60 FPS. Nothing depends on
  the frame rate ([vectroids-tui/src/physics.rs](vectroids-tui/src/physics.rs),
  [vectroids-gui/src/physics_thread.rs](vectroids-gui/src/physics_thread.rs)).
- The whole screen wraps like a torus: distances, collisions (circle broad phase, then
  outline narrow phase in [collision.rs](vectroids-core/src/collision.rs)), trails and
  drawing are all wrap-aware, with ghost copies drawn across the edges.

## Techniques used

| Technique | Assignment | Where |
|---|---|---|
| **Phantom type parameters** | A1 | [`Vec2<U>` with `Local`/`World`/`Screen`](vectroids-core/src/math/vec2.rs), [`Transform` / `Viewport` / `wrap`](vectroids-core/src/math/space.rs) |
| **TryFrom / TryInto** | A1+A2 | [`Action: TryFrom<Key>` in the TUI](vectroids-tui/src/keys.rs) and [in the GUI](vectroids-gui/src/keys.rs), [`Difficulty: TryFrom<u8>`, `Config: TryFrom<&str>`, `ColourTheme`](vectroids-core/src/config.rs), [`AsteroidSize: TryFrom<u8>`](vectroids-core/src/entity/asteroid.rs), [`HighScores: TryFrom<&str>`](vectroids-core/src/score.rs) |
| **Error handling** | A1+A2 | hand-written [`ConfigError`](vectroids-core/src/config.rs), [`ScoreError`](vectroids-core/src/score.rs), `UnknownSize`/`UnknownDifficulty`/`UnknownTheme`/`UnboundKey` — all with `Display` + `std::error::Error` + `From`, used with `?`; bad files never crash either front-end |
| **Closures / higher-order functions** | A1+A2 | [`Canvas::paint(\|ctx\| …)`](vectroids-tui/src/draw.rs), [`retain_mut(\|b\| …)` pipelines](vectroids-core/src/game/world.rs), [`for_each_collision(a, b, \|x, y\| …)`](vectroids-core/src/collision.rs), [emitter factories returning `impl FnMut`](vectroids-core/src/particles.rs), the [`SYSTEMS` list of stage functions](vectroids-core/src/game/mod.rs), the GUI's [`shapes.iter().map(shape_node)`](vectroids-gui/src/view.rs) |
| **`Arc`** | A2 | [`Arc<RwLock<Snapshot>>` between the physics thread and the SVG view](vectroids-gui/src/physics_thread.rs), the same model [in the TUI](vectroids-tui/src/physics.rs); stopping via `Arc<AtomicBool>` |
| **`while let`** | A2 | [`while let Ok(cmd) = rx.try_recv()` draining commands in the physics loop](vectroids-gui/src/physics_thread.rs), the [TUI's twin](vectroids-tui/src/physics.rs), `while let Ok(scores) = …try_recv()` on the saver channel |
| **`macro_rules!`** | A2 | [`polygon!` / `shapes!` / `glyphs!` for const shape and vector-font tables](vectroids-core/src/macros.rs), consumed by [shapes.rs](vectroids-core/src/shapes.rs) and [font.rs](vectroids-core/src/font.rs) |

A1 rests on the first four techniques (the plan wants at least two); Assignment 2
adds the last three — and both run on the same core with the same draw list.

## Project layout

```
vectroids-core/            no dependencies; all game logic
├── src/math/              Vec2 with phantom units, transforms, wrap, RNG
├── src/entity/            ship, asteroid, bullet, saucer + the Entity trait
├── src/…                  shapes, particles, collision, effects, starfield, trails,
│                          render (draw list), config, score, game/ (scenes & waves)
└── tests/                 gameplay + settings (file) integration tests
vectroids-tui/             Ratatui terminal front-end
├── src/{app,keys,hud,draw,screens}.rs
└── src/physics.rs         the game on its own thread (front-end agnostic proof)
vectroids-gui/             Dioxus desktop front-end
├── assets/                style.css + synthesized sound samples
└── src/{main,physics_thread,view,keys,overlay,sound}.rs
```

## Notes

- `#![forbid(unsafe_code)]` in core, no `unwrap()`/`expect()` outside tests, no
  third-party crates in `vectroids-core` — including `rand`, whose job is done by
  `math/rng.rs`.
- The TUI always restores the terminal on exit (even on panic); the GUI stops and joins
  its physics thread on exit (also on alt-tab-induced blur, which releases held keys).
- Sound is optional and best-effort: a missing device or an undecodable sample means silence,
  never a failure.
- Randomness is a tiny deterministic xorshift (`math/rng.rs`), so every test can pin a
  seed; the games themselves seed from the clock, core never reads it.
- 346 tests pass (`cargo test --workspace`), including a `compile_fail` doc test for
  unit mixing, both `macro_rules!` failure cases, and file-level tests using real
  temporary files.
