# vectroids

An Asteroids-style arcade game rendered the way the originals looked: bright wireframes
on a black screen, drawn as **Braille dots** in your terminal. Written in Rust for a
university course.

- **Assignment 1 (this):** the game runs as a terminal UI on a Ratatui **Braille canvas**,
  with a hand-written engine — phantom-typed coordinate maths, a fixed-timestep physics
  loop, wrap-aware collisions, particles, debris, screen shake, a parallax starfield,
  flying saucers, waves, lives and arcade-style high scores.
- **Assignment 2 (planned, Phases 8–11):** the same game core reused by a Dioxus desktop
  GUI (SVG with neon glow), physics on its own thread (`Arc`, `while let`) and
  `macro_rules!` shape/font tables.

There is **no game engine and no physics crate**: movement, collision, splitting and the
game loop are hand-written — that is the assignment.

![GIF placeholder](https://example.com/gif-placeholder)

> **GIF:** record a minute of play for this slot with
> [asciinema](https://asciinema.org/) + [agg](https://github.com/asciinema/agg):
> `asciinema rec vectroids.cast` then `agg vectroids.cast vectroids.gif`,
> or use any screen recorder.

## Build & run

```bash
rustup update stable            # edition 2024, any recent stable toolchain
cargo run -p vectroids-tui --release
```

For development checks:

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo doc --no-deps
```

## Recommended terminals

The game needs a real terminal that renders Braille patterns (`U+2800`–`U+28FF`) well:

- **Windows Terminal** (tested) or **WezTerm**,
- Kitty or Alacritty also work.
- A smaller font size (or fullscreen) gives higher resolution, and the terminal
  **must be at least ~40×12 cells**.

Resize any time — the game letterboxes and keeps its aspect ratio.

## Controls

| Key | Action |
|---|---|
| `←` / `→` or `A` / `D` | rotate |
| `↑` or `W` | thrust |
| `Space` | fire (at most 4 shots on screen) |
| `Shift` or `H` | hyperspace (random spot, ~10 % chance you blow up) |
| `P` | pause |
| `F` | toggle the FPS readout |
| `Enter` | confirm (start game, continue) |
| `Esc` / `Q` | quit |

During game over you enter three letters of initials the arcade way:
rotate to the letter, fire to lock each position.

## What you play

- Rocks spawn on the edges, drift and tumble; large rocks split into two medium,
  medium into two small, small vanish — scoring **20 / 50 / 100**.
- Clearing a wave summons a bigger one (starts at 4, caps at 11 large rocks).
- A flying **saucer** crosses the screen and shoots at you: the large one fires randomly,
  the small one *aims* — it appears once you reach 10,000 points. 200 / 1000 points to
  shoot it down.
- Three lives, one extra life per 10,000 points, 3 seconds of blinking invulnerability
  after a respawn.
- Top-10 high scores persist in `scores.txt` next to the game; `vectroids.cfg`
  (`difficulty = 2`, `starfield = true`, `color_theme = neon`) is loaded at startup —
  a missing file means defaults, a broken file shows a warning on the title screen and
  the game keeps running. Nothing ever crashes over a bad file.

## Architecture in one picture

```
vectroids-tui (Ratatui Braille canvas)
        ▲  DrawCmd list            │  keys → Action
        │                          ▼
   vectroids-core ─────────────── pure, deterministic
   (phantom-typed maths, entities,   GameState::step(dt, &InputState)
    collisions, particles, game)
```

- `vectroids-core` is a **dependency-free library**. It outputs a renderer-agnostic
  `Vec<DrawCmd>` (`render.rs`); each front-end only translates commands into dots,
  pixels or SVG elements and input into `Action`s.
- Coordinates are **phantom-typed**: `Vec2<Local>`, `Vec2<World>`, `Vec2<Screen>` do not
  mix; the only bridges are `Transform::apply` and `Viewport::to_screen`
  ([math/vec2.rs](vectroids-core/src/math/vec2.rs), [math/space.rs](vectroids-core/src/math/space.rs)).
  A `compile_fail` doc test proves mixing `World` + `Screen` does not compile.
- Physics runs at a fixed 120 Hz step (`DT`) behind a frame-separator accumulator;
  rendering targets ~60 FPS. Nothing depends on the frame rate
  ([vectroids-tui/src/app.rs](vectroids-tui/src/app.rs)).
- The whole screen wraps like a torus: distances, collisions and drawing all
  wrap-aware, with ghost copies drawn across the edges.

## Techniques used

| Technique | Assignment | Where |
|---|---|---|
| **Phantom type parameters** | A1 | [`Vec2<U>` with `Local`/`World`/`Screen`](vectroids-core/src/math/vec2.rs), [`Transform` / `Viewport` / `wrap`](vectroids-core/src/math/space.rs) |
| **TryFrom / TryInto** | A1 | [`Action: TryFrom<Key>`](vectroids-tui/src/keys.rs), [`Difficulty: TryFrom<u8>`, `Config: TryFrom<&str>`, `ColourTheme`](vectroids-core/src/config.rs), [`AsteroidSize: TryFrom<u8>`](vectroids-core/src/entity/asteroid.rs), [`HighScores: TryFrom<&str>`](vectroids-core/src/score.rs) |
| **Error handling** | A1 | hand-written [`ConfigError`](vectroids-core/src/config.rs), [`ScoreError`](vectroids-core/src/score.rs), `UnknownSize`/`UnknownDifficulty`/`UnknownTheme`/`UnboundKey` — all with `Display` + `std::error::Error` + `From`, used with `?`; bad files never crash the game |
| **Closures / higher-order functions** | A1 | [`Canvas::paint(\|ctx\| …)`](vectroids-tui/src/draw.rs), [`retain_mut(\|b\| …)` pipelines](vectroids-core/src/game/world.rs), [`for_each_collision(a, b, \|x, y\| …)`](vectroids-core/src/collision.rs), [emitter factories returning `impl FnMut`](vectroids-core/src/particles.rs), the [`SYSTEMS` list of stage functions](vectroids-core/src/game/mod.rs) |
| **`Arc`** | A2 | Phase 9: physics thread sharing a `Arc<RwLock<Snapshot>>` |
| **`while let`** | A2 | Phase 9: `while let Ok(cmd) = rx.try_recv()` command loop |
| **`macro_rules!`** | A2 | Phase 8: `polygon!` / `shapes!` / `glyphs!` for const shape + vector-font tables |

A1 rests on the first four techniques (the plan wants at least two); Assignment 2
adds the last three.

## Project layout

```
vectroids-core/            no dependencies; all game logic
├── src/math/              Vec2 with phantom units, transforms, wrap, RNG
├── src/entity/            ship, asteroid, bullet, saucer + the Entity trait
├── src/…                  shapes, particles, collision, effects, starfield,
│                          render (draw list), config, score, game/ (scenes & waves)
└── tests/                 gameplay + settings (file) integration tests
vectroids-tui/             Ratatui terminal front-end
└── src/{app,keys,draw,hud,screens}.rs
vectroids-gui/             Assignment 2 target (empty for now)
```

## Notes

- `#![forbid(unsafe_code)]` in core, no `unwrap()`/`expect()` outside tests, and the
  terminal is always restored on exit (even on panic).
- Randomness is a tiny deterministic xorshift (`math/rng.rs`), so every test can pin a
  seed; the game itself seeds from the clock (`app.rs`), core never reads it.
- 221 tests pass (`cargo test --workspace`), including a `compile_fail` doc test for
  unit mixing, and file-level tests using real temporary files.
