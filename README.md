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

| Assignment 1: terminal (Ratatui Braille canvas) | Assignment 2: desktop (Dioxus, SVG) |
|---|---|
| ![The terminal game: rocks drawn in Braille dots](docs/screenshots/tui-play.png) | ![The desktop game: neon wireframes with sparks and dust](docs/screenshots/gui-play.png) |

**New here?** The guided tours [Assignment 1: the terminal game](#assignment-1-the-terminal-game-ratatui)
and [Assignment 2: the desktop game](#assignment-2-the-desktop-game-dioxus) show each part
of the game on a screenshot and name the Rust technique behind it. They also list which
requirements are met, and [What is not implemented](#what-is-not-implemented) lists what was left out.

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

## Assignment 1: the terminal game (Ratatui)

```bash
cargo run -p vectroids-tui --release
```

**The task:** a console-only game that uses at least **two** of the course techniques.
**Delivered:** a complete Asteroids-style game that uses **four** of them: phantom type
parameters, `TryFrom` / `TryInto`, error handling, and closures / higher-order functions.

### Title screen: drawing on a Braille canvas

![Terminal title screen: VECTROIDS in dotted vector letters, rocks drifting behind the help box](docs/screenshots/tui-title.png)

The game does not use ordinary text characters for its graphics. It draws onto a Ratatui
**Braille canvas**, where every terminal character cell is a grid of 2×4 dots
(Unicode `U+2800`–`U+28FF`). That gives smooth diagonal wireframes inside a terminal. The
title, the score digits and every outline are made of lines, like on an old vector
monitor. Rocks drift behind the title in "attract mode" until you press Enter.

The close-up below is the top-left corner of the gameplay screenshot, enlarged 3×. You can
see the separate Braille dots that make up a rock, the ship and the flying debris:

![Close-up of the Braille dots: a rock outline, the ship and debris](docs/screenshots/tui-braille-zoom.png)

### Flying around: phantom type parameters

![Terminal gameplay in wave 2: split rocks, ship debris and rocks wrapping across the edges](docs/screenshots/tui-play.png)

The ship rotates, moves, wraps across the edges of the arena (rocks cut by an edge show up
on the opposite side) and keeps its shape when the terminal is resized. All of this is
protected by **phantom type parameters**. Every 2D point is a `Vec2<U>`, where the unit
`U` is checked at compile time:

| Unit | Meaning |
|---|---|
| `Vec2<Local>` | a corner of a shape, relative to the shape's centre (the ship's outline) |
| `Vec2<World>` | a position in the game arena (where the ship is) |
| `Vec2<Screen>` | a dot on the terminal or a pixel in the window |

The only ways to convert between units are `Transform::apply` (Local → World) and
`Viewport::to_screen` (World → Screen). Mixing units by accident does not compile, and a
`compile_fail` doc test proves it:

```rust
let a: Vec2<World> = Vec2::new(1.0, 2.0);
let b: Vec2<Screen> = Vec2::new(3.0, 4.0);
let c = a + b; // error[E0308]: mismatched types: World and Screen don't mix
```

Code: [math/vec2.rs](vectroids-core/src/math/vec2.rs), [math/space.rs](vectroids-core/src/math/space.rs).

### Controls: `TryFrom` / `TryInto`

Every key press (arrows, WASD, Space, Shift/H, P…) is turned into a game `Action` with
`Action::try_from(Key)` ([keys.rs](vectroids-tui/src/keys.rs)). A key that is not bound
returns an `UnboundKey` error and is simply ignored. `TryFrom` is also used to read the
settings file (`Config: TryFrom<&str>`), the high-score file (`HighScores: TryFrom<&str>`),
difficulty levels (`Difficulty: TryFrom<u8>`) and asteroid sizes (`AsteroidSize: TryFrom<u8>`).

### Shooting and crashing: higher-order functions and closures

Shooting a rock in wave 2 or later splits it into smaller rocks and makes a cloud of dust
and sparks; when a rock hits the ship, the ship breaks into tumbling pieces (both are
visible in the screenshot above).

- **Higher-order functions:** each update runs through a list of stage functions (the
  `SYSTEMS` list in [game/mod.rs](vectroids-core/src/game/mod.rs)). Hits are found by
  `for_each_collision(a, b, |x, y| …)` ([collision.rs](vectroids-core/src/collision.rs)),
  which finds every bullet-rock or ship-rock pair that touches and calls the closure it
  is given to apply the response.
- **Closures:** sparks, dust and ship debris come from emitter functions that return
  `impl FnMut` closures ([particles.rs](vectroids-core/src/particles.rs)). Every frame,
  `retain_mut(|p| …)` closures move each particle and bullet and remove it once it has
  expired, so nothing piles up ([game/world.rs](vectroids-core/src/game/world.rs)).
  The Ratatui drawing itself is a closure too: `Canvas::paint(|ctx| …)`
  ([draw.rs](vectroids-tui/src/draw.rs)).

### Game over and high scores

| Entering arcade initials | The top-10 table |
|---|---|
| ![Terminal: new high score, entering initials](docs/screenshots/tui-initials.png) | ![Terminal: high-score table](docs/screenshots/tui-scores.png) |

The terminal version keeps arcade-style three-letter initials. Scores are saved to
`scores.txt`, the same file the desktop version uses, so the table above contains names
from both versions.

### Error handling

![Terminal title screen with the warning: config: "difficulty" got "7", which is not a valid value](docs/screenshots/tui-config-warning.png)

For this screenshot, `vectroids.cfg` contained the invalid line `difficulty = 7`. The game
did not crash: it showed what was wrong on the title screen and ran with the default
settings. Loading the settings, saving high scores and mapping keys all return hand-written
error types (`ConfigError`, `ScoreError`, `UnboundKey`, …) that implement `Display`,
`std::error::Error` and `From`, and are passed up with `?`. The core library has no
`unwrap()` or `expect()` outside its tests.

### Assignment 1 checklist

| Requirement | Status | Where |
|---|---|---|
| Console-only game (Ratatui) | ✅ done | [vectroids-tui/](vectroids-tui/src/) |
| At least 2 techniques | ✅ 4 used | see the sections above |
| Phantom type parameters | ✅ | `Vec2<Local / World / Screen>`, `compile_fail` doc test |
| `TryFrom` / `TryInto` | ✅ | keys, settings file, score file, difficulty, asteroid size |
| Error handling | ✅ | `ConfigError`, `ScoreError`, `UnboundKey`; bad files never crash |
| Closures / higher-order functions | ✅ | `for_each_collision`, emitter closures, `retain_mut`, `SYSTEMS` |
| No game engine or physics crate | ✅ | maths, collision and the game loop are hand-written |

## Assignment 2: the desktop game (Dioxus)

```bash
cargo run -p vectroids-gui --release
```

**The task:** a GUI version of the program that uses at least **two more** techniques.
**Delivered:** the same game core, **without changes to the game logic**, drawn by a
Dioxus desktop app. It adds three new techniques: `Arc`, `while let` and `macro_rules!`.

### Title screen: the same game, drawn as glowing SVG

![Desktop title screen: neon VECTROIDS title, help box and drifting rocks](docs/screenshots/gui-title.png)

The core produces the same list of draw commands (`Vec<DrawCmd>`) as in Assignment 1.
The terminal draws them as Braille dots; the GUI draws them as SVG lines with a neon glow
filter, CRT scanlines and a vignette. On top of that the GUI has an HTML HUD (lives, wave,
countdown), clickable buttons, a settings panel and synthesized retro sound (laser, rock
explosions, the engine, and the two-note heartbeat that speeds up as fewer rocks remain).

### `macro_rules!`: shapes and letters built at compile time

All vector shapes (the ship, the 5 rock outlines, the saucer) and the vector font used
for the title and the score digits are built at compile time by three macros in
[macros.rs](vectroids-core/src/macros.rs):

- `polygon![(x, y), …]` makes one shape and refuses to compile if it has fewer than 3 corners,
- `shapes! { SHIP = …; SAUCER = …; }` makes a whole table of named shapes,
- `glyphs! { 'A' => …, }` makes the font and refuses to compile if a letter is defined twice.

The terminal version uses the same tables, so the dotted title in the Assignment 1
screenshots comes from these macros too.

### Gameplay: `Arc` and a separate physics thread

![Desktop gameplay in wave 2: rocks, dust clouds, orange sparks and the ship's thrust flame](docs/screenshots/gui-play.png)

The physics always runs at a fixed **120 updates per second**, whatever the GUI is doing.
It runs on its own background thread ([physics_thread.rs](vectroids-gui/src/physics_thread.rs)),
and the two threads share data through `Arc`:

- `Arc<RwLock<Snapshot>>` holds the latest finished frame. The physics thread swaps a new
  snapshot in (the write lock is held only for the swap, never during an update), and the
  window reads it about 60 times per second to draw it.
- `Arc<AtomicBool>` is the "keep running" flag. Closing the window clears it, and the
  thread is joined before the program exits.

### Settings and menus: `while let`

| Settings panel (⚙), with the game still running behind it | Pause menu (Esc / P or the ⏸ button) |
|---|---|
| ![Desktop settings panel: difficulty, glow, starfield, SAVE and NEW GAME](docs/screenshots/gui-settings.png) | ![Desktop pause menu: RESUME, NEW GAME, MAIN MENU, SETTINGS, QUIT](docs/screenshots/gui-pause-menu.png) |

Key presses, settings changes (difficulty, starfield) and menu choices are sent to the
physics thread as `Cmd` messages over a channel. Before every update, the physics loop
reads all waiting messages with
`while let Ok(cmd) = rx.try_recv() { … }`. The settings panel saves to `vectroids.cfg`.
Every menu works with the mouse or the keyboard (arrows / WASD, Enter, Esc).

### Game over: full-name high scores

| Entering a name (up to 16 characters) | The top-10 table |
|---|---|
| ![Desktop: new high score, typing "Demo Pilot"](docs/screenshots/gui-name-entry.png) | ![Desktop: high-score table with Demo Pilot first](docs/screenshots/gui-scores.png) |

The GUI asks for a full name in a text box. Names are checked by `validate_name`: letters,
digits, spaces and `- _ . '` are allowed, and an invalid name is explained under the box.

### Error handling (in the GUI too)

![Desktop title screen showing the same config warning in yellow](docs/screenshots/gui-config-warning.png)

The same invalid `vectroids.cfg` gives the same message in the GUI, and the game runs on
defaults. If the computer has no sound device, the game plays silently instead of failing.

### Assignment 2 checklist

| Requirement | Status | Where |
|---|---|---|
| GUI version of the program | ✅ done | [vectroids-gui/](vectroids-gui/src/) (Dioxus desktop) |
| Same core reused, game logic unchanged | ✅ | both front-ends draw the same `Vec<DrawCmd>` |
| At least 2 new techniques | ✅ 3 added | `Arc`, `while let`, `macro_rules!` |
| `Arc` | ✅ | `Arc<RwLock<Snapshot>>`, `Arc<AtomicBool>` |
| `while let` | ✅ | `while let Ok(cmd) = rx.try_recv()` in the physics loop |
| `macro_rules!` | ✅ | `polygon!`, `shapes!`, `glyphs!` with compile-time checks |
| Extras | ✅ | sound, settings panel, pause menu, mouse support, full-name scores |

## What is not implemented

- **Planned extras that were not built:** two-player co-op on one keyboard, power-ups
  (shield, spread shot, slow motion) and replays (recording the inputs and playing them
  back). Replays and co-op were dropped on purpose; the other two optional extras in the
  plan, exact outline collision and motion trails, were built.
- **The terminal version stays the Assignment 1 prototype.** The GUI is the finished
  version. The terminal game has no sound, no mouse, no settings panel and no pause menu
  (P just pauses), and it uses three-letter initials instead of full names. Its settings
  can only be changed by editing `vectroids.cfg`.
- **Glow strength is not saved.** The GUI's glow setting lasts only for the current
  session, because the `vectroids.cfg` format (owned by the core) has no key for it.
- **Terminals without key-release events:** some terminals only report key presses. There
  the terminal game treats a key as held for about 120 ms after its last press or repeat,
  so holding thrust can feel slightly less precise than in the GUI.
- **Deliberately not used:** no game engine or physics crate, no `rand` (the core has its
  own small random generator), and no `unsafe` code (`#![forbid(unsafe_code)]` in core).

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
docs/screenshots/          the README's screenshots of both versions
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
