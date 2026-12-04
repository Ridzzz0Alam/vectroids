# PLAN.md — vectroids: Vector Asteroids in Rust with Braille Graphics

> An Asteroids-style arcade game in Rust with a **vector-display look**: wireframe ships and rocks,
> rocks that split, debris and sparks flying everywhere, screen wrap-around.
>
> - **Assignment 1:** terminal game (Ratatui). Graphics are drawn on a **Braille canvas**, where every
>   character cell is a 2×4 dot grid, so lines look smooth like an old arcade vector monitor. RGB colours, 60 FPS.
> - **Assignment 2:** the same game core with a **GUI** (Dioxus desktop, SVG with neon glow), physics
>   on a **separate thread** shared via `Arc`, and **`macro_rules!`** for polygon shapes.
>
> The headline type-system feature is **phantom unit types**: `Vec2<Local>`, `Vec2<World>`, `Vec2<Screen>`.
> The compiler refuses to add a screen coordinate to a world coordinate; the only way between spaces is
> an explicit transform.

---

## 0. How to use this file (for AI agents)

- Work **one phase at a time, top to bottom**. Don't start a phase until the previous phase's acceptance criteria pass.
- Every task has a tag:
  - **[Hard]**: design-heavy or tricky (type-level APIs, game loop timing, input handling, collision, threading, GUI wiring). For **Claude Code or Kimi Code**.
  - **[Light]**: mechanical and well specified (boilerplate, Display impls, tests from given data, shape data, docs, colour tweaks). Any model, including GLM / DeepSeek.
- When you finish a task, tick its checkbox `[x]` and add one line to the **Progress Log** at the bottom.
- Don't change the public API of `vectroids-core` in a [Light] task. If it seems necessary, stop and write a note in the Progress Log instead.

---

## 1. Assignment requirements → where they live

### Required techniques (need ≥2 in A1, +2 more in A2)

| Technique | Assignment | Where in the code |
|---|---|---|
| **Phantom type parameters** | A1 | `Vec2<U>` / `Point<U>` with `PhantomData<U>`; unit markers `Local`, `World`, `Screen`. Arithmetic only between same units; conversions only via `Transform` / `Viewport` (`core/src/math/vec2.rs`, `math/space.rs`) |
| **TryFrom / TryInto** | A1 | `Action: TryFrom<Key>` (keyboard → game action), `Difficulty: TryFrom<u8>`, `Config: TryFrom<&str>` (settings file), `AsteroidSize: TryFrom<u8>` |
| **Error handling** | A1 | Hand-written `ConfigError`, `ScoreError`, `AppError` enums with `Display` + `std::error::Error` + `From` conversions, used with `?`. Missing/corrupt files never crash the game |
| **Closures / Higher-order functions** | A1 | Ratatui `Canvas::paint(\|ctx\| …)`; `particles.retain_mut(\|p\| …)`; `for_each_collision(a, b, \|x, y\| …)`; emitter factories returning `impl FnMut(&mut Rng) -> Particle`; update pipeline `Vec<fn(&mut GameState, f32)>` |
| **Arc** | A2 | Physics thread at fixed 120 Hz: `Arc<RwLock<Snapshot>>` read by the renderer, `Arc<AtomicBool>` running flag, input sent over `mpsc` |
| **while let** | A2 | `while let Ok(cmd) = rx.try_recv()` in the physics loop; `while let Some(ev) = input_queue.pop_front()` in the input layer |
| **macro_rules!** | A2 | `polygon![(0.0, 1.0), (-0.7, -0.7), …]` → `&'static [Point<Local>]`; `shapes! { SHIP = …; SAUCER = …; }`; `glyphs!` for the vector font |

A1 uses 4 techniques (more than the 2 required). A2 adds 3 new ones. Closures/HOF are a bonus in A1, so A2 is safely "+2" even if a grader doesn't count them.

### Course topics coverage (for the report / defence)

| Course topic | Where it shows up |
|---|---|
| Primitives, Custom types | `f32` maths, `Ship`, `Asteroid`, `Bullet`, `Particle`, `Saucer` structs; `AsteroidSize`, `Action`, `Scene` enums |
| Variable bindings, Types, Conversion | `From`/`TryFrom` impls, `as` casts in viewport maths |
| Expressions, Flow of control | `match` on scenes/actions, loops in the fixed-timestep accumulator |
| Functions, Modules | Modules per concern: `math`, `entity`, `physics`, `collision`, `particles`, `game`, `render`, `config`, `score` |
| Crates, Cargo | Cargo **workspace**: `vectroids-core` (lib, no dependencies), `vectroids-tui` (bin), `vectroids-gui` (bin, A2) |
| Attributes, Generics | `#[derive]`, `#[cfg(test)]`, `#[must_use]`, generic `Vec2<U>` + `impl<U> Add for Vec2<U>` |
| Scoping rules, Traits | Ownership of entities in `Vec`s, `&mut` borrows during collision; traits `Entity` (`position`, `radius`, `shape`) and `Draw` |
| macro_rules!, Error handling | See table above |
| Std library types / misc | `Vec`, `VecDeque`, `Option`/`Result`, `Instant`/`Duration`, threads, channels, `Arc`, `RwLock`, atomics, file I/O |
| Testing | Unit tests (maths, wrap, collisions, splitting), doc tests, a `compile_fail` doc test for unit mixing, integration tests in `tests/` |
| Unsafe | Not needed. `#![forbid(unsafe_code)]` in core; explain why in the report |
| Compatibility, Meta | Edition 2024, `cargo doc`, `cargo clippy`, `cargo fmt`, rustdoc comments |

---

## 2. Tech stack & setup

- Rust stable, **edition 2024** (`rustup update stable`).
- VS Code extensions: `rust-analyzer`, `CodeLLDB`, `Even Better TOML`.
- **Run the TUI in a real terminal**, not only the VS Code panel: Windows Terminal, WezTerm, Kitty or Alacritty. A smaller font or fullscreen gives more Braille resolution.
- Crates (add with `cargo add`; do not hand-pin versions):
  - `vectroids-core`: **no dependencies.** Own tiny RNG (xorshift) so tests are deterministic.
  - `vectroids-tui`: `ratatui` (with its bundled `crossterm` backend)
  - `vectroids-gui` (A2): `dioxus` with the `desktop` feature
  - Optional (A2 stretch): `rodio` for sound
- **No game engines** (Bevy, macroquad, ggez…) and no physics crates. The game loop, physics and collision are hand-written; that's the assignment.
- **No `thiserror` / `anyhow` in `vectroids-core`.** Errors are hand-written.

### Workspace layout

```
vectroids/
├── Cargo.toml                 # [workspace] members = ["vectroids-core", "vectroids-tui", "vectroids-gui"]
├── PLAN.md  CLAUDE.md  AGENTS.md  README.md
├── vectroids-core/
│   ├── src/
│   │   ├── lib.rs             # #![forbid(unsafe_code)], public re-exports
│   │   ├── math/
│   │   │   ├── mod.rs
│   │   │   ├── vec2.rs        # Vec2<U>, Point<U>, unit markers, ops
│   │   │   ├── space.rs       # Transform (Local→World), Viewport (World→Screen), wrap()
│   │   │   └── rng.rs         # xorshift Rng: f32 range, bool, seedable
│   │   ├── shapes.rs          # polygon data (consts in A1, macro in A2)
│   │   ├── entity/            # ship.rs, asteroid.rs, bullet.rs, saucer.rs, mod.rs (Entity trait)
│   │   ├── particles.rs       # Particle, Debris (line segment), emitters
│   │   ├── collision.rs       # circle tests, for_each_collision HOF
│   │   ├── input.rs           # Action enum, InputState (held keys)
│   │   ├── game.rs            # GameState, Scene, step(dt), waves, scoring, lives
│   │   ├── render.rs          # draw_list(&GameState) -> Vec<DrawCmd>  (renderer-agnostic)
│   │   ├── config.rs          # Config, Difficulty, TryFrom<&str>, ConfigError
│   │   ├── score.rs           # HighScores load/save, ScoreError
│   │   └── macros.rs          # (A2) polygon!, shapes!, glyphs!
│   └── tests/
│       ├── gameplay.rs        # splitting, scoring, lives, waves
│       └── units.rs           # space conversions
├── vectroids-tui/
│   └── src/ main.rs, app.rs, keys.rs, draw.rs, hud.rs
└── vectroids-gui/             # (A2)
    ├── assets/                 # style.css + sound/*.wav (synthesized)
    └── src/ main.rs, physics_thread.rs, view.rs, keys.rs, overlay.rs, sound.rs
```

---

## 3. Core design (read before writing code)

### 3.1 Phantom unit types (headline feature)
```rust
use std::marker::PhantomData;

/// Model space: shape vertices, centred on (0,0), radius ≈ 1.0, +y = "forward".
pub enum Local {}
/// Game world: 0..WORLD_W × 0..WORLD_H, wraps at edges. y grows upward.
pub enum World {}
/// Canvas space: what the renderer draws in (Braille dots for TUI, pixels for GUI).
pub enum Screen {}

#[derive(Debug, PartialEq)]
pub struct Vec2<U> { pub x: f32, pub y: f32, _unit: PhantomData<U> }
// Manually impl Clone + Copy for all U (derive would require U: Copy).

impl<U> Vec2<U> {
    pub const fn new(x: f32, y: f32) -> Self;
    pub fn length(self) -> f32;
    pub fn normalized(self) -> Self;
    pub fn rotated(self, radians: f32) -> Self;
    pub fn dot(self, other: Self) -> f32;
}
impl<U> Add for Vec2<U> { type Output = Vec2<U>; … }      // same unit only
impl<U> Sub, Neg, Mul<f32>, AddAssign, SubAssign for Vec2<U>
```
- **Conversions are explicit and the only bridge between spaces:**
  ```rust
  pub struct Transform { pub pos: Vec2<World>, pub angle: f32, pub scale: f32 }
  impl Transform { pub fn apply(&self, p: Vec2<Local>) -> Vec2<World>; }

  pub struct Viewport { pub world: (f32, f32), pub screen: (f32, f32) }
  impl Viewport { pub fn to_screen(&self, p: Vec2<World>) -> Vec2<Screen>; }
  ```
- `wrap(p: Vec2<World>) -> Vec2<World>` keeps everything inside the world (`rem_euclid`).
- Add a **`compile_fail` doc test** showing `Vec2::<World>::new(1.,1.) + Vec2::<Screen>::new(1.,1.)` doesn't compile. This proves the feature to the examiner.
- World size is fixed (e.g. `WORLD_W = 160.0`, `WORLD_H = 100.0`). The viewport stretches it to whatever the terminal or window size is, keeping the aspect ratio with letterboxing.

### 3.2 Entities
```rust
pub trait Entity {
    fn transform(&self) -> Transform;
    fn radius(&self) -> f32;              // collision circle in World units
    fn shape(&self) -> &[Vec2<Local>];    // closed polyline
}
pub struct Ship     { pos, vel: Vec2<World>, angle, thrusting: bool, invulnerable: f32, hyperspace_cd: f32 }
pub struct Asteroid { pos, vel, angle, spin, size: AsteroidSize, shape_id: u8 }
pub struct Bullet   { pos, vel, ttl: f32, from_player: bool }
pub struct Saucer   { pos, vel, kind: SaucerKind, fire_cd: f32, turn_cd: f32 }   // Phase 6
pub enum AsteroidSize { Large, Medium, Small }   // radius 8 / 4 / 2, score 20 / 50 / 100
```
- Asteroid shapes: 4–6 pre-made jagged polygons; `shape_id` picks one so they don't all look the same.

### 3.3 Physics & game loop
- Fixed timestep: `const DT: f32 = 1.0 / 120.0`. Accumulator loop: render as often as the terminal allows (target 60 FPS), step physics in whole `DT` slices. Physics must never depend on frame rate.
- Ship: rotate ~4.5 rad/s, thrust ~60 units/s², drag `vel *= 0.99^(dt*60)`, max speed cap. Bullets: speed ~90, ttl ~1.1 s, max 4 alive.
- `GameState::step(&mut self, dt: f32, input: &InputState)` is **pure game logic**: no I/O, no time reads, randomness only through `self.rng`. That makes it testable and lets A2 move it onto a thread unchanged.
- Update pipeline as a list of functions (HOF technique):
  ```rust
  const SYSTEMS: &[fn(&mut GameState, f32)] =
      &[update_ship, update_bullets, update_asteroids, update_saucer, handle_collisions, update_particles, check_wave];
  ```

### 3.4 Collision
- Circle vs circle on wrapped distance (shortest distance across the edges).
- HOF helper so collision *detection* is separate from the *response*:
  ```rust
  pub fn for_each_collision<A: Entity, B: Entity>(
      a: &mut [A], b: &mut [B], mut on_hit: impl FnMut(&mut A, &mut B));
  ```
  Because of the borrow checker, collect hits as `(i, j)` index pairs first, then apply responses (removing, splitting, spawning). Removal via `swap_remove` in descending index order or `retain`.
- Splitting: Large → 2 Medium, Medium → 2 Small, Small → gone. Children inherit velocity + random spread, ±rand angle.

### 3.5 Particles & juice (this is what makes it look amazing)
- `Particle { pos, vel, ttl, max_ttl, color: Rgb }`: a dot that fades (colour lerps to dark as `ttl` drops).
- `Debris { pos, vel, angle, spin, a: Vec2<Local>, b: Vec2<Local>, ttl }`: a **line segment** that tumbles. When the ship dies, each edge of its polygon becomes a Debris piece: the classic "ship breaks apart" effect.
- Emitters are HOFs: `fn spark_burst(color: Rgb, speed: f32) -> impl FnMut(&mut Rng, Vec2<World>) -> Particle`.
- Effects: thrust flame (flickering triangle), hit sparks, asteroid break dust, **screen shake** (decaying offset applied in `Viewport`), wave-start text, invulnerability blink, a slow parallax starfield background.
- `particles.retain_mut(|p| { p.update(dt); p.ttl > 0.0 })`.

### 3.6 Renderer-agnostic draw list
```rust
pub enum DrawCmd {
    Line  { a: Vec2<World>, b: Vec2<World>, color: Rgb },
    Point { p: Vec2<World>, color: Rgb },
    Text  { at: Vec2<World>, text: String, color: Rgb, size: f32 },
}
pub fn draw_list(state: &GameState) -> Vec<DrawCmd>;
```
- Core produces `DrawCmd`s; the TUI and GUI only translate them. **No rendering code in core**, and no game logic in front-ends.
- **Wrap-around drawing:** an object overlapping an edge is drawn a second time on the opposite side, so it slides smoothly across the border.

### 3.7 Input (important terminal gotcha)
- Core: `enum Action { RotateLeft, RotateRight, Thrust, Fire, Hyperspace, Pause, Quit, Confirm }` and `InputState { held: [bool; N], pressed_this_frame: … }`.
- TUI: a local newtype `struct Key(crossterm::event::KeyCode)` in `vectroids-tui` with `impl TryFrom<Key> for Action` (returns `Err(UnboundKey)` for unknown keys). The newtype is needed because of Rust's orphan rule.
- **Many terminals don't send key-release events**, so "hold to thrust" needs care:
  1. At startup, if `crossterm::terminal::supports_keyboard_enhancement()` is true, push `KeyboardEnhancementFlags::REPORT_EVENT_TYPES` and use real press/release events.
  2. Otherwise fall back: a key counts as "held" for ~120 ms after its last press/repeat event.
  Pop the flags again on exit.
- Default keys: ←/→ or A/D rotate, ↑ or W thrust, Space fire, Shift/H hyperspace, P pause, Esc/Q quit, Enter confirm.

### 3.8 Scenes
`enum Scene { Title, Playing, Paused, LifeLost { timer }, GameOver { enter_name: Option<String> }, HighScores }`.
The title screen has asteroids drifting in the background (attract mode).

### 3.9 Errors
```rust
pub enum ConfigError { Io(io::Error), BadLine { line: usize, text: String }, UnknownKey(String), BadValue { key: String, value: String } }
pub enum ScoreError  { Io(io::Error), Corrupt { line: usize }, NameTooLong }
```
`Display` + `std::error::Error` + `From<io::Error>`. A missing config means defaults; a corrupt score file gets a status message and a fresh table, never a panic.
Config file format: simple `key = value` lines (`difficulty = 2`, `starfield = true`, `color_theme = neon`). Parsed by `impl TryFrom<&str> for Config`.

---

## 4. Phases — Assignment 1 (TUI)

### Phase 1 — Workspace & maths
- [x] [Light] Create the workspace with three member crates (`vectroids-gui` as an empty bin for now), `#![forbid(unsafe_code)]` in core, `.gitignore`.
- [x] [Hard] `math/vec2.rs`: `Vec2<U>` with unit markers, manual `Clone`/`Copy`/`Debug`/`PartialEq`, ops traits, `length`, `normalized`, `rotated`, `dot`, `from_angle`.
- [x] [Hard] `math/space.rs`: `Transform::apply`, `Viewport::to_screen` (with aspect-ratio letterboxing + shake offset), `wrap`, `wrapped_delta` (shortest vector across edges).
- [x] [Light] `math/rng.rs`: xorshift64 `Rng::new(seed)`, `next_u32`, `range_f32(lo, hi)`, `chance(p)`.
- [x] [Light] Extend unit tests in `math/{vec2,space,rng}.rs`: `Vec2::rotated(π/2)`, `length`/`normalized`; `wrap` on all 4 edges + negatives; `wrapped_delta(from, to)` across an edge; `Viewport::new(world, screen).to_screen` corners (including letterboxing); `Rng::new(42)` determinism for the same seed.
- [x] [Light] `compile_fail` doc test for mixing `World` + `Screen`.

**Acceptance:** `cargo test -p vectroids-core` green (including the `compile_fail` doc test); clippy clean.

### Phase 2 — Hello Braille (prove the rendering early)
- [x] [Hard] `vectroids-tui`: Ratatui app skeleton (`ratatui::init()` / `ratatui::restore()`), fixed-timestep loop (§3.3), FPS counter.
- [x] [Light] `draw.rs`: `Canvas` with `Marker::Braille`, map `DrawCmd::Line`/`Point` to canvas shapes, `Color::Rgb`.
- [x] [Light] Temporary demo: a spinning ship polygon and 3 drifting rocks that wrap. Delete it in Phase 3.

**Acceptance:** smooth spinning wireframe at ~60 FPS in Windows Terminal/WezTerm; resizing the terminal rescales correctly.

### Phase 3 — Ship, bullets, asteroids
- [x] [Light] `shapes.rs`: ship polygon, thrust flame triangle, 5 jagged asteroid polygons (8–12 vertices each, radius ~1), as `const` arrays of `Vec2<Local>`.
- [x] [Hard] `input.rs` (core) + `keys.rs` (TUI): `Action`, `InputState`, `TryFrom<Key>`, keyboard-enhancement detection with fallback (§3.7).
- [x] [Hard] Ship physics: rotate, thrust, drag, speed cap, wrap; firing with cooldown and 4-bullet limit; hyperspace (random spot, small chance to explode).
- [x] [Light] Asteroids: spawn at the edges away from the ship, random velocity/spin/shape.
  - *Notes from 3.3:* add `vectroids-core/src/entity/asteroid.rs` with `pub enum AsteroidSize { Large, Medium, Small }` (`radius()` 8/4/2, `score()` 20/50/100) and `pub struct Asteroid { pos, vel, angle, spin, size, shape_id: u8 }` with `update(&mut self, dt)` (move + `wrap`, spin) and `impl Entity` (shape = `shapes::ROCK_1..ROCK_5` by `shape_id`). Copy the style of `entity/bullet.rs`. Add `pub asteroids: Vec<Asteroid>` to `GameState` (`game.rs`), an `update_asteroids` fn in `SYSTEMS` (signature `fn(&mut GameState, f32, &InputState)`), and a `pub fn spawn_asteroids(&mut self, count: usize)` that uses only `self.rng` and keeps spawns ≥ 20 units (wrapped distance via `wrapped_delta`) from the ship. Draw them in `render::draw_list` with `push_outline` and a new `theme::ROCK` colour. Then delete `vectroids-tui/src/demo.rs` and its use in `app.rs`. Tests: spawns are ≥ 20 from the ship, same seed → same asteroids, asteroids wrap.
- [x] [Hard] `collision.rs`: wrapped circle tests, `for_each_collision`, bullet↔asteroid (split + score), ship↔asteroid (lose life).
- [x] [Light] `tests/gameplay.rs`: Large splits into exactly 2 Medium; Small disappears; scores 20/50/100; bullets expire after ttl; at most 4 bullets.
  - *Notes from 3.5:* integration test file, so use only the public API (`use vectroids_core::{GameState, DT, Action, InputState, Asteroid, AsteroidSize, Bullet, Vec2, ...}`). Build scenes by editing `GameState`'s pub fields: `GameState::new(42)`, then `state.asteroids.clear()` and push rocks (`Asteroid::spawn(&mut Rng::new(1), size, pos)` then set `.pos`/`.vel`), push `Bullet::new(pos, vel, true)` straight onto a rock, call `state.step(DT, &InputState::new())`, then check `state.asteroids`, `state.score`, `state.lives`, `state.is_game_over()`. Score values come from `AsteroidSize::score()`. Similar unit tests already exist in `game.rs`; these are end-to-end scenarios, so don't copy them line for line. `game.rs` (457 lines) and `entity/asteroid.rs` (408) are a bit over the ~400 guide, mostly tests, so put new tests here rather than in those files.

**Acceptance:** you can fly, shoot and split rocks; physics is the same at 30 and 60 FPS.

### Phase 4 — Juice: particles, debris, effects
- [x] [Hard] `particles.rs`: `Particle`, `Debris`, emitter HOFs (§3.5).
- [x] [Light] Asteroid break: dust burst (count by size); bullet hit sparks; thrust flame flicker.
  - *Notes from 4.1:* edit only `effects.rs`, `render.rs` and `theme.rs`, not `game.rs`. In `effects.rs`, fill in `on_asteroid_broken(state, pos, size)` with `emit(&mut state.particles, &mut state.rng, n, pos, dust_burst(theme::DUST, speed))`, choosing `n` by size (e.g. 24/14/8). Fill in `on_bullet_hit(state, pos)` with `spark_burst(theme::SPARK, 40.0)`, about 6 sparks. Add `theme::DUST` and `theme::SPARK`. Flicker: in `render::draw_list`, draw the flame only when `(state.elapsed * 30.0) as u32 % 3 != 0`, or scale its `Transform` by `0.8 + 0.2 * (state.elapsed * 40.0).sin()`. You may also emit exhaust with `particles::cone(theme::FLAME, 25.0, ship.angle + PI, 0.3)` from a new branch in `spawn_effects` while `state.ship` is thrusting. Tests: a broken Large rock adds more particles than a Small one; a bullet hit adds sparks; the particle count returns to 0 after 2 s.
- [x] [Hard] Ship death: polygon edges → tumbling `Debris`; respawn after delay with 3 s invulnerability (blinking); respawn only when the centre is clear.
- [x] [Light] Screen shake on ship death and large-asteroid break.
  - *Notes from 4.1:* `GameState.shake` already exists and decays by 1 per second. In `effects.rs`, set `state.shake = state.shake.max(0.6)` in `on_ship_lost` and `.max(0.3)` for a Large rock in `on_asteroid_broken`. Add `pub fn shake_offset(state: &GameState) -> (f32, f32)` to `render.rs`, giving amplitude `state.shake * 2.0` world units and a direction from `state.elapsed` (e.g. `sin(elapsed*53)`, `cos(elapsed*41)`), deterministic with no RNG. The TUI sets `Viewport.shake` from it (convert world → screen units with the viewport scale in `draw.rs`). Tests: zero shake gives `(0, 0)`; the offset never exceeds the amplitude.
- [x] [Light] Starfield: ~60 dim points, two parallax layers, slow drift.
- [x] [Light] Colour theme: cyan ship, white/grey rocks by size, orange sparks, colour-fading particles. Keep colours in one `theme.rs` table.
  - *Notes from 4.1:* fading is already done (`Particle::current_color` / `Debris::current_color` use `Rgb::scaled`). The remaining work is per-size rock colours (`theme::rock(size) -> Rgb`, used in `render::draw_list`) and moving any leftover inline `Rgb::new` in non-test code into `theme.rs`.

**Acceptance:** breaking rocks and dying look dramatic; there are no particle leaks (count returns to ~0 after effects end).

### Phase 5 — Game flow, HUD, scores, config
- [x] [Hard] `game.rs`: scenes (§3.8), lives (start 3, extra life every 10,000), waves (4 large asteroids + 1 per wave, max 11), wave-clear delay.
- [x] [Light] `hud.rs`: score, high score, lives as small ship icons, wave number, FPS (toggle with F).
  - *Notes from 5.1:* read `game.score`, `game.lives` (includes the ship in play), `game.wave`. Replace the temporary `status_text` in `vectroids-tui/src/app.rs` (keep its test idea). Ship icons: draw `shapes::SHIP` small through a `Transform` in screen space, or `^` glyphs. F toggles FPS: add a TUI-only key (not an `Action`; FPS is a front-end concern), e.g. handle `KeyCode::Char('f')` in `keys.rs` as a separate flag. High score: show 0 until 5.4 exists.
- [x] [Light] Title screen with attract mode, a "PRESS ENTER" blink and controls help; pause overlay; game-over screen.
  - *Notes from 5.1:* core already does attract mode: the TUI starts with `GameState::title(seed)`; `game.scene` is `Scene::{Title, Playing, Paused, LifeLost{timer}, GameOver{enter_name}, HighScores}`. Title ↔ HighScores switch every `SCENE_CYCLE` (8 s); Enter starts a game from either; P toggles Paused (only from Playing); Enter on GameOver → HighScores. Blink with `game.scene_time` (resets on every scene change), e.g. `(scene_time * 2.0) as u32 % 2 == 0`. Only draw overlays in `vectroids-tui` (new `screens.rs`), no logic. HighScores can show a placeholder table until 5.4.
- [x] [Hard] `score.rs`: top-10 high scores in `scores.txt` (`NAME SCORE` per line), 3-letter name entry, `ScoreError` handling.
  - *Notes from 5.1:* when the game ends, `flow::lose_ship` sets `Scene::GameOver { enter_name: None }`. Set `Some(String::new())` there when the score qualifies, and handle letter input + Confirm in `flow::update_scene` (the `GameOver { enter_name: None } if confirm` arm only covers the no-entry case). `add_score` already ignores points outside Playing/LifeLost.
- [x] [Light] `config.rs`: `Config: TryFrom<&str>`, `Difficulty: TryFrom<u8>` (1–3: rock speed, saucer frequency), load from `vectroids.cfg` or use defaults; errors shown on the title screen.
- [x] [Light] Tests: config parsing (valid, unknown key, bad value, comments/blank lines), score file round-trip, corrupt score file → `Err(Corrupt)`.
  - *Notes from 5.4:* `score.rs` already has unit tests for the text round-trip, `Corrupt { line }` numbers, bad names, a full table and a missing file → empty table. Put the new ones in `vectroids-core/tests/files.rs` using only the public API (`vectroids_core::{HighScores, ScoreError}` + `config`): write a real file in `std::env::temp_dir()` (a unique sub-folder per test), `save` then `load` gives an equal table; a hand-written corrupt file gives `Err(ScoreError::Corrupt { line })`; a file with more than 10 rows keeps only the best 10. Don't change `score.rs`.

### Phase 6 — Saucers (makes it feel like the real arcade game)
- [x] [Hard] Large saucer (random shots) and small saucer (aimed shots, appears from 10,000 points). Zig-zag movement, crosses the screen and leaves; worth 200 / 1000 points.
- [x] [Light] Saucer shape + bullet colour; saucer bullets break asteroids too.
  - *Notes from 6.1:* `shapes::SAUCER` (8-vertex outline) and `theme::SAUCER` exist and `render::draw_list` already draws the saucer; saucer bullets already break rocks (no score). Remaining work: (1) in `render::draw_list`, colour bullets with `!b.from_player` using a new `theme::SAUCER_BULLET` (e.g. pink/red) instead of `theme::BULLET`; (2) fill in the empty `effects::on_saucer_destroyed(state, saucer)`: `Debris::shatter(saucer.shape(), saucer.transform(), saucer.vel * 0.5, theme::SAUCER, &mut state.rng)` + ~16 sparks (`spark_burst`) + `bump_shake(state, 0.4)`; you may tweak the `SAUCER` vertices for looks (keep CCW, radius ≈ 1, the shape test). Tests: a destroyed saucer leaves debris and particles (push `GameEvent::SaucerDestroyed { saucer }` into `state.events` and call `spawn_effects`); saucer bullets are drawn in `SAUCER_BULLET`; an integration test in `tests/gameplay.rs` that a `Bullet::new(pos, vel, false)` on a rock splits it without scoring. Edit only `effects.rs`, `render.rs`, `theme.rs`, `shapes.rs` and tests, not `game/` or `entity/`.

### Phase 7 — A1 polish & hand-in
- [x] [Light] README: build/run, recommended terminals, controls, a GIF (record with `asciinema` + `agg`, or a screen recorder), **"Techniques used" table** (copy §1) with file links. *(GIF slot is a placeholder — record it per the README note.)*
- [x] [Light] Rustdoc on every public item in core; `cargo doc --no-deps` without warnings. *(Locked in with `#![warn(missing_docs)]`.)*
- [x] [Light] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] [Hard] Final review: no `unwrap()`/`expect()` in non-test core code; game can't panic on any input or terminal resize; the terminal is always restored on exit and on panic.

**A1 Definition of Done:** all tests pass, clippy clean, a full game (title → waves → game over → high score) is playable in the terminal and looks smooth, and the README explains the phantom-unit design.

---

## 5. Phases — Assignment 2 (GUI + new techniques)

### Phase 8 — macro_rules!
- [x] [Hard] `polygon![(x, y), …]` → `&'static [Vec2<Local>]` (const-evaluable; `Vec2::new` must be `const fn`).
- [x] [Light] `shapes! { SHIP = [(..),..]; FLAME = [..]; ROCK_1 = [..]; … }` generating the `pub const`s; replace the hand-written arrays in `shapes.rs`.
  - *Notes from 8.1:* `polygon!` is in `vectroids-core/src/macros.rs` (`#[macro_export]`, so it's `crate::polygon!` / `vectroids_core::polygon!`; `mod macros` is declared first in `lib.rs` with `#[macro_use]`). It returns `&'static [Vec2<Local>]` from an inner `const`, so `pub const SHIP: &[Vec2<Local>] = polygon![(0.0, 1.0), …];` works directly. Fewer than 3 vertices is a compile error. Write `shapes!` in the same file, built on top of `polygon!`, e.g. `($($(#[$meta:meta])* $name:ident = [$($pt:tt),+ $(,)?];)+) => { $($(#[$meta])* pub const $name: &[$crate::math::Vec2<$crate::math::Local>] = $crate::polygon![$($pt),+];)+ }`. Keep each shape's `///` doc comment (pass it through as `#[$meta]`; `missing_docs` is on) and the `SHIP` doc test. Copy the numbers exactly: the existing `shapes.rs` tests (CCW, radius ≈ 1) and `macros::tests::polygon_matches_the_hand_written_ship` must still pass unchanged. Before deleting the arrays, keep a copy of them inside `#[cfg(test)]` for 8.4's equality test.
- [x] [Hard] `glyphs!` for a **vector font** (digits 0–9, A–Z as line segments) so score text is drawn with lines like the arcade original. Use it in both front-ends for the score/title.
- [x] [Light] Tests: macro output equals the old hand-written arrays; every glyph exists for `0-9A-Z`. *(The glyph-existence half shipped in 8.3's `font.rs` tests: `every_digit_and_letter_has_a_glyph` etc.)*
  - *Notes from 8.3:* "every glyph exists for `0-9A-Z`" is already covered by `font::tests::every_digit_and_letter_has_a_glyph` (plus on-grid, look-alike and layout tests), and `glyphs!` has its own doc test and 2 `compile_fail` doc tests (off-grid point, duplicate char) in `macros.rs`. For the "old hand-written arrays" part: 8.2 replaced them, so put a `#[cfg(test)]` copy of the original numbers in `vectroids-core/tests/macros.rs` (public API only: `vectroids_core::{shapes, polygon, Vec2, Local}`) and assert each `shapes::X` equals a `polygon![…]` of those numbers. `shapes::SAUCER` was rebuilt in 8.2, so compare against its current vertices. Don't edit `font.rs` or `macros.rs`.

### Phase 9 — Physics thread (Arc, while let)
- [x] [Hard] `vectroids-gui/src/physics_thread.rs`:
  ```rust
  pub struct Shared {
      pub snapshot: Arc<RwLock<Snapshot>>,   // Vec<DrawCmd> + HUD data
      pub running:  Arc<AtomicBool>,
  }
  enum Cmd { Input(Action, bool), Pause, Quit, NewGame }
  ```
  The thread owns `GameState` and runs the 120 Hz fixed-step loop. Each tick: `while let Ok(cmd) = rx.try_recv() { … }`, step, then write the snapshot (hold the write lock only to swap in the new data, never during `step`).
- [x] [Light] Optional: switch the TUI to the same thread model (shows the core is front-end agnostic).
- [x] [Light] Test: the physics thread stops within 100 ms when `running` is set to false; the snapshot updates while the "renderer" only reads. *(gui-only file, per the 9.1 notes; `physics_thread.rs` untouched.)*
  - *Notes from 9.1:* API (exposed via new `vectroids-gui/src/lib.rs`): `PhysicsThread::spawn(GameState) -> io::Result<Self>`, `send(Cmd) -> bool`, `snapshot()` (read guard), `shared() -> &Shared`, `is_running()`, `take_scores_to_save() -> Option<HighScores>`, `stop(self) -> bool` (also on `Drop`). `Snapshot { cmds, shake, scene, scene_time, score, high_score, lives, wave, high_scores, tick }`; `tick` grows on every swap. Already covered by unit tests in `physics_thread.rs`: `stop()` joins in < 100 ms, clearing `running` alone stops it, Quit/Pause/Input/NewGame, snapshots keep updating, a slow reader doesn't lose steps. For this task add `vectroids-gui/tests/physics_thread.rs` (public API only): set `shared().running` to false and assert `!is_running()` within 100 ms (poll, don't sleep a fixed time); spawn a reader thread that clones `shared().snapshot` (the `Arc`) and only calls `read_snapshot`, assert the `tick` it sees strictly increases over ~200 ms. Don't edit `physics_thread.rs`.

### Phase 10 — Dioxus desktop GUI (neon vector look)
- [x] [Hard] `view.rs`: a full-window `<svg>` with a `viewBox` equal to the world size (so world units map directly; `Screen` = SVG user units). A render loop (~60 Hz timer in a Dioxus future) reads the snapshot and re-renders `<line>` / `<circle>` / `<polyline>`.
- [x] [Light] `style.css`: black background, `stroke-linecap: round`, **neon glow** via an SVG `<filter>` (Gaussian blur merged with the source) or CSS `drop-shadow`, subtle scanline overlay, CRT vignette.
  - *Notes from GLM (10.2):* the OPEN QUESTION (below) had a simple answer — Dioxus rsx accepts **arbitrary string-literal attribute names**, emitted verbatim, so no `dangerous_inner_html` was needed: `feGaussianBlur { "in": "SourceGraphic", "stdDeviation": "0.9", "result": "blur" }` + `feMerge { feMergeNode { "in": "blur" }, feMergeNode { "in": "SourceGraphic" } }` compile and render. Files: new `assets/style.css` (`.screen` full-bleed black container; `svg.playfield > g { filter: url(#glow); stroke-linecap: round; }`; scanlines on `.screen::before`, vignette on `.screen::after`, both z-index 1 + pointer-events none; `.notice` z-index 2), `main.rs` (`document::Stylesheet { href: asset!("/assets/style.css") }` at the App root, outer div class `screen`, notice class `notice`), `view.rs` (only the allowed `<defs>` block with `<filter id="glow">`; `GLOW_BLUR = 0.9` world units ≈ 0.5 % of the viewBox; the `<g>` is untouched). No new tests (pure markup/CSS). Needs a manual GUI run; if the glow costs frames, lower `GLOW_BLUR` or move `filter:` to the polylines only.
  - *Notes from GLM (10.2 research, nothing written to disk yet):* verified against the installed dioxus 0.7.10 sources — `document::Stylesheet { href: asset!("/assets/style.css") }` works (`dioxus-document` + the `asset` feature are already in the resolved deps; `asset!` comes through `dioxus::prelude` via `manganis`). `dioxus-html` has SVG filter primitives `feGaussianBlur` / `feMerge` / `feMergeNode` (camelCase tags) inside `svg` elements. OPEN QUESTION (resolved above): the `in` attribute (needed by `feMerge` for `in="blur"` + `in="SourceGraphic"`) has no obvious `in_` mapping in `dioxus-html/src/elements.rs` - either find its escaped attribute spelling, or use an attribute-free fallback (e.g. two `feGaussianBlur`s via filter-region tricks, or `feComponentTransfer`), or bypass rsx with `dangerous_inner_html` for the `<defs>` block.
  - *Planned 10.2 shape:* `vectroids-gui/assets/style.css` with black background, `svg.playfield > g { filter: url(#glow); }` + `stroke-linecap: round`, scanline overlay (`.screen::before`, repeating-linear-gradient) and CRT vignette (`.screen::after`, radial-gradient) on the main.rs container; only view.rs edit allowed = the `<defs id="glow">` block; main.rs needs the `Stylesheet` component + `class: "screen"` on the outer div so the CSS overlays can attach. The notice div needs a z-index above the overlays.
  - *Notes from 10.1:* `vectroids-gui/src/view.rs` has `Playfield { snapshot: ReadSignal<Snapshot> }`: `<svg class="playfield" viewBox="0 0 160 100" preserveAspectRatio="xMidYMid meet">`, a black `<rect>`, then one `<g transform="translate(0 100) scale(1 -1)" fill="none" stroke-width="0.45" stroke-linecap="round">` holding `<polyline>` (joined outlines/glyph strokes), `<line>` (debris) and `<circle r="0.4">` (stars, particles, bullets) with inline `stroke`/`fill` colours from `theme.rs`. `main.rs` owns the `PhysicsThread` (`Physics(Rc<PhysicsThread>)` prop), polls it every 16.7 ms with `use_future` + `tokio::time::sleep`, keeps the latest snapshot in the `frame` signal, saves scores, and shows load/save notices bottom-left. For style.css: load it with `document::Stylesheet { href: asset!("/assets/style.css") }` (check the Dioxus 0.7 asset docs) or `Config::with_custom_head`; put the glow `<filter id="glow">` in a `<defs>` inside the `<svg>` in `view.rs` and set `filter: "url(#glow)"` on the `<g>` (that's the only edit allowed in `view.rs`). If the glow drops the frame rate, apply it to outlines only (polylines), not to circles.
- [x] [Hard] Keyboard: `onkeydown` / `onkeyup` on a focused root element → `Cmd::Input` (real key-up events here, so no fallback hack).
  - *Notes from 10.3 (for 10.4):* keys live in `vectroids-gui/src/keys.rs` (`TryFrom<Key> for Action` on a local `Key(Code)` newtype, `HeldKeys` edge tracker). The root `div.screen` in `main.rs` is focusable (`tabindex="0"`, focused in `onmounted`) and owns `onkeydown`/`onkeyup`/`onblur`; Esc/Q close the window. `Action::ToggleFps` (F) is already sent to the physics thread but the GUI shows no FPS yet: in 10.4 keep a `show_fps` signal flipped in `onkeydown` when `press` returns `Some(Action::ToggleFps)`. Any settings panel `<input>`/`<select>` must stop key events bubbling to the root (`event.stop_propagation()`) or typing will steer the ship.
- [x] [Light] HUD overlay in HTML/CSS (score, lives, wave), title and game-over screens, settings panel (difficulty, glow intensity, starfield on/off) that writes `vectroids.cfg`.
  - *Notes from GLM (10.4):* new `vectroids-gui/src/overlay.rs` — `Hud` (lives `▲▲▲ ×3` capped at 8 icons like the TUI, `WAVE n`, FPS readout toggled by F via the 10.3 note's `ToggleFps` arm on the GUI side), `Screens` (title help / table / pause / game-over / initials boxes, texts copied from the TUI's `screens.rs`; blink from `scene_time`), `GearButton` + `SettingsPanel` (difficulty/glow/starfield, `SAVE` sends the choice up a `Callback<PanelChoice>`, `NEW GAME` sends `Cmd::NewGame`). Score + high score stay in the vector font (`hud_draw_list`, already in the snapshot cmds); the HTML layer shows only lives/wave/FPS. `Snapshot` gained `difficulty`/`sound`/`thrusting`/`rocks`; `Cmd` gained `Difficulty(Difficulty)` and `Starfield(bool)` — both apply to the running game (difficulty changes saucer cadence; stars clear or re-seed via `starfield::new_field`) and are remembered across `NewGame`. `overlay::config_text(difficulty, starfield)` writes `vectroids.cfg` (round-trip-tested against core's `Config::try_from`); **glow is session-only** — it is not a key in core's strict cfg format (`UnknownKey` on the next run otherwise); the glow level is a `Playfield` prop (`Glow` Off/Low/High → `stdDeviation` + `filter: none`), and `style.css` dropped its `filter:` rule in favour of the attribute. The panel and gear are rendered as **siblings of the focused root** (main.rs), so keys typed into the panel can't bubble to the game's handlers (no `stop_propagation` needed — supersedes the 10.3 note). Applying closes the panel; after that the user must click the playfield once to get keyboard focus back (noted in HANDOFF).
  - *Notes from 10.3 (for 10.4):* keys live in `vectroids-gui/src/keys.rs` (`TryFrom<Key> for Action` on a local `Key(Code)` newtype, `HeldKeys` edge tracker). The root `div.screen` in `main.rs` is focusable (`tabindex="0"`, focused in `onmounted`) and owns `onkeydown`/`onkeyup`/`onblur`; Esc/Q close the window. `Action::ToggleFps` (F) is already sent to the physics thread but the GUI shows no FPS yet: in 10.4 keep a `show_fps` signal flipped in `onkeydown` when `press` returns `Some(Action::ToggleFps)`. Any settings panel `<input>`/`<select>` must stop key events bubbling to the root (`event.stop_propagation()`) or typing will steer the ship.
- [x] [Light] Optional: sound with `rodio` (fire, thrust, explosions, the classic two-tone "heartbeat" that speeds up).
  - *Notes from GLM (10.5):* `cargo add rodio` → **0.23**, whose API is renamed since older tutorials: `DeviceSinkBuilder::open_default_sink()` → `MixerDeviceSink` (kept alive), `device.mixer() -> &Mixer` (one-shots: `Mixer::add(source)`), `Player::connect_new(&Mixer)` (a controllable track; `set_volume`/`append`), `Source::{repeat_infinite, amplify, speed}`. New `vectroids-gui/src/sound.rs`: `Audio::probe()` is **best-effort** — no device, missing or undecodable WAV ⇒ silent, never a panic; samples live in `assets/sound/*.wav` (fire, break, crash, saucer, beat-1, beat-2, thrust — synthesized mono 16-bit 44100 Hz, committed), loaded once into memory (`Decoder::new(Cursor)` + `.amplify(volume)` per play); the engine rumble is one `repeat_infinite` player whose volume is 0/0.35. Core consumes its `GameEvent`s inside `step` (`spawn_effects` takes them), so the **worker diffs observable counts** before/after each step into `SoundCue` (bullets↑ = fire, rocks↓ = break, lives↓ = crash, saucer⧉gone + score↑/rock↓ = saucer; batch steps OR cues, `publish` clears) — all gui-side, no core change. The heartbeat is GUI-side: `sound::heartbeat_period(rocks, wave)` = `(rocks·0.5 + 0.5)/(wave·0.8 + 0.8)` clamped 0.25–3 s, only while `Playing`/`LifeLost`, alternating beat-1/beat-2. Sound dir: `CARGO_MANIFEST_DIR/assets/sound` (dev) or `<exe>/assets/sound` (bundled — manganis hashing may rename the files there, so bundled sound is best-effort too). No volume control in the panel (not a cfg key); sound has no settings UI on purpose. No new core API; 13 new tests (worker cues/starfield/difficulty via the public `PhysicsThread` API + pure helpers in overlay/sound/view).

> **Dioxus API changes between versions.** Before writing GUI code, check the current Dioxus docs
> (or Context7) for the version `cargo add` installed. Don't rely on memory.
>
> **Fallback:** if SVG is too slow with many particles, cap particle count in the GUI or batch lines into one `<path d="…">` per colour. Alternative frameworks from the course list: Makepad (GPU shaders, best glow, steeper learning curve) or Slint. Only `vectroids-gui` changes; core stays the same.

> **Note from 9.1:** `main.rs` creates one `PhysicsThread::spawn(GameState::title(seed))` (seed from the clock, difficulty from `config::load`), keeps it alive for the app's lifetime (e.g. in a Dioxus context or `use_hook`), maps key down/up to `Cmd::Input(action, bool)`, renders from `physics.snapshot()` (keep the guard only while building the view), and every frame writes `take_scores_to_save()` to `scores.txt`. Dropping the handle stops and joins the thread.
>
> **Note from 8.3:** the vector-font score/high score/title come from core's `vectroids_core::hud_draw_list(&state)` as ordinary `DrawCmd::Line`s. Append it after `draw_list` (as `vectroids-tui/src/app.rs` does) and the GUI gets the same text with no extra code; the GUI keeps only lives/wave/FPS as its own widgets.

### Phase 11 — A2 hand-in
- [x] [Light] Update README: techniques table (now 7), GUI screenshots/GIF, architecture diagram (core → draw list → TUI/GUI; physics thread ↔ renderer).
  - *Notes from GLM (11.1):* README rewritten as a two-assignment readme: run both `vectroids-tui` and `vectroids-gui`, the physical-keys note, the settings panel + sound as GUI extras, a new architecture diagram with the physics-thread model drawn once for both front-ends (120 Hz step, `while let` drain, snapshot swap, short read lock), the techniques table at 7 rows with links into both front-ends (TryFrom/closures/`Arc`/`while let` rows updated to their A2 homes in `vectroids-gui/src/keys.rs`, `overlay.rs`, `physics_thread.rs`), project layout with the new files, and a second (GUI screenshot) placeholder next to the TUI GIF slot — both recordings remain a human step. Test count 221 → 296.
- [x] [Hard] Final review: no deadlocks, no lock held during `step`, GUI never blocks on physics, clean shutdown (thread joined).

---

## 6. Stretch goals (only if time remains)
- [x] Polygon-accurate collision (segment intersection) after the circle broad-phase
- [x] Motion trails (keep last N positions, draw dimmer)
- Two-player co-op on one keyboard
- Power-ups (shield, spread shot, slow-mo)
- Replays: record inputs + RNG seed, play back deterministically (possible because `step` is pure)

---

## 7. Demo script (for the defence)
1. Show `Vec2<World>` vs `Vec2<Screen>` and run the `compile_fail` doc test; show `Transform::apply` / `Viewport::to_screen` as the only bridges.
2. Play a wave in the terminal: splitting rocks, ship explosion debris, screen wrap.
3. Show `TryFrom<Key> for Action` and a broken `vectroids.cfg` producing a friendly error instead of a crash.
4. Show the collision HOF and the particle `retain_mut` closure.
5. (A2) Launch the GUI; show the physics thread, `Arc<RwLock<Snapshot>>`, the `while let` command loop, and the `polygon!` / `glyphs!` macros.

---

## 7b. Next session — user requests (2026-12-02, done 2026-12-04)
Only the GUI (`vectroids-gui`) matters to the user now; core changes still reach the TUI.
- [x] **S = go back.** Pressing `S` (and `↓`) should move the ship backwards (reverse thrust,
  opposite to the nose). Needs a new `Action` (e.g. `Reverse`) in core `input.rs`, handling in
  `Ship::update` (brake rule must treat reverse like thrust), GUI `keys.rs` binding
  (`KeyS`/`ArrowDown`), TUI key too if cheap, tests, README controls table.
- [x] **Wave 2 easier.** Currently 5 large rocks at 0.8× speed that split fully. Ideas: 0.6–0.65×
  speed, large rocks split into mediums but mediums don't split further (e.g. `rocks_split` →
  a per-wave "smallest size that splits"), or keep 4 rocks. `wave_speed` / `rocks_split` /
  `wave_asteroid_count` in `game/flow.rs`. Ask the user how much easier if unclear.
- [x] **Title ("loading") screen still fluctuates** after the attract-mode cycling was removed
  in `beff770`. Find the cause by running the GUI and looking before changing anything.
  Suspects: the blinking "PRESS ENTER" (`BLINK_PERIOD`/`BLINK_ON` in `vectroids-gui/src/overlay.rs`),
  the CSS glow/scanline/vignette in `vectroids-gui/assets/style.css`, the starfield twinkle, or the
  background rocks re-rendering. Make sure the user is running a fresh build.

---

## 8. Progress Log
<!-- One line per finished task: YYYY-MM-DD | model | phase.task | note -->
2026-12-02 | Kimi K3.1 | 1.2 | Implemented phantom-unit Vec2 maths and five focused unit tests; all checks pass.
2026-12-02 | Kimi K3.1 | 1.3 | Added transforms, letterboxed viewports with shake, wrapping helpers, and six tests; all checks pass.
2026-12-02 | Kimi K3.1 | 1.4 | Added the dependency-free xorshift64 RNG and four focused tests; all checks pass.
2026-12-02 | Kimi K3.1 | 1.5 | Verified the maths checklist and added tall-screen and direct-delta tests; all checks pass.
2026-12-02 | Kimi K3.1 | 1.6 | Added the World + Screen compile_fail doc test; Phase 1 acceptance checks pass.
2026-12-02 | Kimi K3.1 | 2.1 | Added the Ratatui app, 120 Hz fixed-step loop, 60 FPS limiter, FPS counter, and four TUI tests.
2026-12-02 | GLM | 2.2 | Added core `render.rs` (`Rgb`, `DrawCmd::Line`/`Point`) and TUI `draw.rs` (Braille canvas, letterboxed `Viewport`, colour mapping); wired into `app.rs` with an empty draw-list seam for 2.3; five new draw tests; all checks pass.
2026-12-02 | GLM | 2.3 | Added temporary `vectroids-tui/src/demo.rs` (spinning ship + 3 drifting/spinning rocks, wrap + ghost copies across edges); wired into the fixed-step loop; seven new tests; all checks pass. Phase 2 acceptance needs a manual TUI run.
2026-12-02 | GLM | 3.1 | Added core `shapes.rs`: `SHIP`, `FLAME`, `ROCK_1..ROCK_5` as `&'static [Vec2<Local>]` (8–12 verts, radius ≈ 1, all wound CCW); six tests + a `Transform::apply` doc test; all checks pass.
2026-12-02 | GLM | 3.2 | Stopped without changes: task is [Hard] (input handling, new `input.rs`/`keys.rs` public APIs) — reserved for Claude Code / Kimi Code. Phase 3 [Light] tasks 3.4 and 3.6 are blocked behind [Hard] 3.3 and 3.5.
2026-12-02 | Claude Opus 5.5 | 3.2 | Added core `input.rs` (`Action`, `InputState` with held/pressed + `end_step`) and TUI `keys.rs` (`Key` newtype, `TryFrom<Key> for Action` → `UnboundKey`, `Keyboard` with Reported/Timed release modes, enhancement-flag guard popped on drop); wired into `app.rs` (Quit via `Action::Quit`); 16 new tests; all checks pass. Needs a manual TUI run to confirm Esc/Q still quits.
2026-12-02 | Claude Opus 5.5 | 3.3 | Added `entity/{mod,ship,bullet}.rs` (`Entity` trait, ship rotate/thrust/drag/cap/wrap, fire cooldown + 4-bullet limit, hyperspace with 10% explode), minimal `game.rs` (`GameState::step` via `SYSTEMS` HOF list `fn(&mut GameState, f32, &InputState)`, 2 s respawn placeholder until 4.3), `theme.rs` (ship/flame/bullet), `render::draw_list` + wrap-aware `push_outline`; TUI now flies the real ship (demo keeps only rocks until 3.4); 25 new tests; all checks pass. Needs a manual TUI run.
2026-12-02 | GLM | 3.4 | Added `entity/asteroid.rs` (`Asteroid`, `AsteroidSize` + `TryFrom<u8>` → `UnknownSize`, `Asteroid::spawn` edge/away-from-ship with `MIN_SPAWN_DISTANCE`, drift/spin/wrap `update`); wired into `GameState` (4 large rocks in `new`, `update_asteroids` system), `draw_list` + `theme::ROCK`; deleted the Phase-2 `demo.rs` as planned. COLLISION NOTE: my parallel `entity/mod.rs` write briefly clobbered Claude's 3.3 re-exports — restored and merged (bullet/ship modules, `Entity` trait signatures identical; ship.rs/bullet.rs untouched). Updated 3 existing tests whose premise changed (2 render, 1 hyperspace seed search); 13 new tests; all checks pass.
2026-12-02 | Claude Opus 5.5 | 3.5 | Added `collision.rs` (wrapped `circles_overlap`, `collides`, `collision_pairs`, `for_each_collision` HOF, `first_hits`, descending `remove_indices`); `AsteroidSize::{score, smaller}` + `Asteroid::split`; `game.rs` `handle_collisions` system (detect → apply: bullets split rocks, player bullets score, ship↔rock costs a life), `score`/`lives`/`is_game_over`, 2 s respawn invulnerability, no respawn at 0 lives; TUI status line shows score/lives/GAME OVER. Isolated 3 older tests from collisions (empty world / no ship) without loosening asserts. 20 new tests; all checks pass. Needs a manual TUI run.
2026-12-02 | Claude Opus 5.5 | 4.1 | Added `particles.rs` (`Particle`/`Debris` with fade via new `Rgb::scaled`, `Debris::shatter` outline → edge pieces, emitter HOFs `spark_burst`/`dust_burst`/`cone`, capped `emit` at `MAX_PARTICLES` 600) and `effects.rs` (`GameEvent` {AsteroidBroken, BulletHit, ShipLost} recorded by `game.rs`, `spawn_effects` stage with empty per-event hooks for 4.2/4.3/4.4); `GameState` gains `particles`, `debris`, `events`, `elapsed`, `shake` + `update_particles` stage; `draw_list` draws effects first. 14 new tests; all checks pass. `game.rs` is 500 lines (half tests); 5.1 should split it.
2026-12-02 | GLM | 3.6 | Added `tests/gameplay.rs` (public-API integration: large→exactly 2 medium, medium→2 small, small vanishes, scores 20/50/100, ttl expiry, ≤4 bullets); 5 tests; all checks pass.
2026-12-02 | GLM | 4.2 | Filled the effects hooks: `on_asteroid_broken` (dust 30/16/8 dots, speed 22/14/8 by size, theme::ROCK), `on_bullet_hit` (10 sparks, theme::SPARK), `render::flame_flicker` (deterministic 0.7..=1.0 pulse on `elapsed`); 4 new tests; all checks pass.
2026-12-02 | GLM | 4.1/3.5 | REPAIR: parallel writes had left my older `particles.rs` on disk while Claude's `effects.rs`/`render.rs` expected their API — restored `Rgb::scaled`, `Debris{color,max_ttl,current_color,endpoints}`, `shatter`, `emit` + `MAX_PARTICLES`, `dust_burst(color,speed)`, `cone`; my earlier tests adapted. Workspace compiles and all checks pass again.
2026-12-02 | Claude Opus 5.5 | 4.3 | `effects::on_ship_lost` shatters the ship outline into `Debris` (half the ship's momentum) + 24 sparks; `RESPAWN_INVULNERABILITY` 2 → 3 s; `render::ship_visible` blinks the invulnerable ship at 8 Hz; respawn waits until no rock is within `RESPAWN_CLEAR_RADIUS` (20) of the centre. 5 new tests; all checks pass. For 4.4: add the shake line inside the existing `on_ship_lost` body, don't replace it.
2026-12-02 | GLM | 4.4 | Effects bump `state.shake` (ship lost 1.0, large-asteroid break 0.5, capped at 1.0, applied per Claude's note inside the existing `on_ship_lost`); new `render::shake_offset` (deterministic wobble ≤ 2 dots) copied into the TUI viewport via `Viewport.shake`; 4 new tests; all checks pass.
2026-12-02 | GLM | 4.5 | Added `starfield.rs` (`Star`, `new_field`: 36 far + 24 near dim stars, disjoint speed bands for parallax, slow drift + wrap); wired into `GameState` (`stars` field, `update_stars` stage) and `draw_list` (stars drawn before effects); 4 new tests; all checks pass.
2026-12-02 | GLM | 4.6 | Theme table now has per-size rock shades (`ROCK_LARGE/MEDIUM/SMALL` + `theme::rock(size)`) used by the asteroid outlines and their dust; `STAR_FAR/STAR_NEAR` added; orange sparks, cyan ship, colour-fading particles were already in place; 1 new theme test; all checks pass.
2026-12-02 | Claude Opus 5.5 | 5.1 | Split `game.rs` into `game/{mod,world,flow,test_support}.rs`. `Scene` enum (§3.8) + `scene_time`; `GameState::title(seed)` attract mode (TUI starts there), Title↔HighScores cycle every 8 s, Enter starts a game, P pauses (world + `elapsed` frozen), Enter on GameOver → HighScores. `Scene::LifeLost{timer}` replaces `respawn_timer`; `is_game_over` is now scene-based. Waves: `wave`, 4 + 1 per wave capped at 11, 2 s `WAVE_CLEAR_DELAY` (`check_wave` stage). Extra life every 10,000 via `add_score` (no scoring outside a game). TUI status line shows scene/wave. 13 new flow tests; all checks pass. Needs a manual TUI run. Phase 6 saucers: make `check_wave` also wait for no saucer.
2026-12-02 | GLM | 5.2 | Added TUI `hud.rs` (`score_line`/`status_line` + `render`): zero-padded score, high-score slot (0 until 5.4), cyan ▲ life icons (capped at 8, `×N` beyond), wave number, FPS readout; F toggles it via new core `Action::ToggleFps` + `f`/`F` key binding; hidden on Title/HighScores; 4 new tests; all checks pass.
2026-12-02 | GLM | 5.3 | Added TUI `screens.rs`: centred `Clear`+bordered overlays on the 5.1 scenes — title (VECTROIDS, blinking PRESS ENTER via `scene_time`, controls help, attract note), pause, game-over (final score + blinking prompt), high-scores placeholder (table comes with 5.4); 6 new tests; all checks pass.
2026-12-02 | Claude Opus 5.5 | 5.4 | Added core `score.rs`: `HighScores` (top 10, ties keep the older row, `qualifies`/`insert`/`best`), `TryFrom<&str>` + `Display` for `NAME SCORE` lines, `load` (missing file → empty) / `save`, `ScoreError {Io, Corrupt{line}, NameTooLong, InvalidName}` with `Display`/`Error`/`From<io::Error>`. `GameState.high_scores`, `high_score()`, `take_scores_to_save()`; a qualifying game over starts arcade-style initials (`enter_name`: Left/Right cycle, Fire/Enter lock, 3rd letter saves → HighScores). TUI loads/saves `scores.txt` (errors shown as a notice on title/high-scores, fresh table), real table + name-entry box in `screens.rs`, HUD HI uses `high_score()`. 21 new tests; all checks pass. Needs a manual TUI run.
2026-12-02 | GLM | 5.5 | Added core `config.rs`: `Config` (difficulty/starfield/color_theme + defaults), `Difficulty::try_from(u8)` → `UnknownDifficulty`, `ColourTheme::try_from(&str)` → `UnknownTheme`, hand-written `ConfigError` (Io/BadLine/UnknownKey/BadValue) with `Display`/`Error(source)`/`From<io::Error>`; strict `read(path)` + lenient `load(path)` (missing file = silent defaults, broken = defaults + error); TUI composes a broken-file message into the title-screen notice; 7 unit tests; all checks pass.
2026-12-02 | GLM | 5.6 | Added `tests/settings.rs` (real temp files): config save/load round-trip, missing file → silent defaults, corrupt config → `BadLine`; score save→load round-trip + best, corrupt score file → `Err(Corrupt { line: 2 })`, error messages name the problem (the score text-level cases were already in `score.rs` from 5.4); 6 tests; all checks pass.
2026-12-02 | Claude Opus 5.5 | fix (5.2) | F could toggle FPS twice per press: `app.rs` read `ToggleFps` before stepping, and frames with 0 physics steps never cleared the press. Now `toggles_fps(input, steps)` only counts it on frames that run a step; 1 new test; all checks pass.
2026-12-02 | Claude Opus 5.5 | 6.1 | Added `entity/saucer.rs` (`Saucer`, `SaucerKind` Large/Small: radius 4.5/2.5, 200/1000 pts, speed, fire rate; spawn on a side edge, zig-zag legs, leaves after one screen width; large fires at random, small aims wrap-aware ±0.12 rad) and `game/saucers.rs` (`update_saucer` + `handle_saucer_collisions` stages: timer by `difficulty` via `saucer_interval`, small saucers from 10,000 pts at 60 %, player bullet/ram score it, rock destroys it and breaks, saucer bullets kill a vulnerable ship). `GameState.{saucer, saucer_timer, difficulty}` (TUI sets difficulty from config), `GameEvent::SaucerDestroyed` with an empty effect hook for 6.2, `check_wave` waits for the saucer, `shapes::SAUCER`, `theme::SAUCER`, drawn in `draw_list`. 18 new tests; all checks pass. Needs a manual TUI run.
2026-12-02 | GLM | 6.2 | Added `theme::SAUCER_BULLET` (red) and per-owner bullet colouring in `draw_list` (the outline+`theme::SAUCER` itself landed with 6.1); filled the reserved `SaucerDestroyed` effect: outline → `Debris::shatter` carrying the saucer's velocity, 20/14 sparks by kind, 0.3 shake; generic bullet↔rock collisions already break rocks on enemy shots — pinned by a public-API test; 4 new tests; all checks pass.
2026-12-02 | GLM | 7.1 | Wrote `README.md`: build/run, recommended terminals, controls (incl. arcade initials), gameplay/features, `scores.txt`/`vectroids.cfg` behaviour, architecture sketch, "Techniques used" table from §1 with real file links; GIF left as a documented placeholder (recording is a human/terminal step); all checks pass.
2026-12-02 | GLM | 7.2 | Rustdoc completeness locked in: added `#![warn(missing_docs)]` to core, documented the 4 bare module headers (`render`, `math/{rng,space,vec2}`), unlinked private submodules in the `game` module docs; `cargo doc --no-deps` now runs with zero warnings; all checks pass.
2026-12-02 | GLM | 7.3 | Ran the full hand-in suite: `cargo fmt --all` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, 220 tests green (174 core + 6 gameplay + 6 settings + 32 TUI + 2 doc).
2026-12-02 | Claude Opus 5.5 | 7.4 | Final review. Core: every `unwrap`/`expect`/`panic!` is test-only; collision removal is dedup + bounds-checked. Fixed `add_score` looping forever at a `u32::MAX` score (threshold saturates and stops; lives/wave saturate). TUI: `ratatui::try_init` (setup errors return instead of panic, half-setup undone); keyboard flags tracked in a global `AtomicBool` and popped by a chained panic hook *before* ratatui leaves the alt screen (also by the guard, at most once); Ctrl+C now quits in raw mode; `render_frame` extracted and tested for every scene at 0×0…300×90 plus live resizes. 5 new tests; all checks pass. Manual TUI run confirmed by the user: Ctrl+C quits and the shell is clean afterwards.
2026-12-02 | Claude Opus 5.5 | 8.1 | Added `macros.rs` with `#[macro_export] polygon!`: `(x, y)` pairs → `&'static [Vec2<Local>]` via an inner `const` (works in `const` items and ordinary code), inline `const { assert! }` makes < 3 vertices a compile error. Doc test + 2 `compile_fail` doc tests (too few vertices; `Local` output can't become `Vec2<World>`); 5 unit tests (matches `shapes::SHIP`/`FLAME`, trailing comma, const exprs, `'static`, const tables). `shapes.rs` is untouched; 8.2 notes added. All checks pass.
2026-12-02 | GLM | 8.2 | Added `shapes! { NAME = [(x, y)...]; ... }` next to `polygon!` (each entry becomes a `pub const &'static [Vec2<Local>]` built by polygon!, auto doc comments, trailing commas allowed, compile-fail under 3 vertices) and replaced all hand-written arrays in shapes.rs; the module doc keeps the Transform::apply example; the original geometry tests now guard the generated tables. COLLISION NOTE: my rewrite initially dropped 6.1's shapes::SAUCER (no git history, vertices unrecoverable) - reconstructed an equivalent CCW saucer outline with its own geometry test. 6 new or renamed tests; all checks pass.
2026-12-02 | GLM | 8.2 | Added `shapes! { NAME = [(x, y)...]; ... }` next to `polygon!` (each entry becomes a `pub const &'static [Vec2<Local>]` built by polygon!, auto doc comments, trailing commas allowed, compile-fail under 3 vertices) and replaced all hand-written arrays in shapes.rs; the module doc keeps the Transform::apply example; the original geometry tests now guard the generated tables. COLLISION NOTE: my rewrite initially dropped 6.1's shapes::SAUCER (no git history, vertices unrecoverable) - reconstructed an equivalent CCW saucer outline with its own geometry test. 6 new or renamed tests; all checks pass.
2026-12-02 | GLM | 8.2b | Followed the 8.1 notes: `shapes!` entries now accept and pass through `#[$meta]` attributes, so every generated table got its original `///` doc back (missing_docs stays satisfied); added verbatim cfg(test) copies of the pre-8.2 tables (OLD_SHIP/FLAME/ROCK_1..5) in shapes.rs for 8.4's equality test. All checks pass, 238 tests.
2026-12-02 | Claude Opus 5.5 | 8.3 | `glyphs!` in `macros.rs` (`grid = W x H; 'c' => [stroke], [stroke];`): generates `GRID_W/H`, `CHARS`, `const fn glyph(c)`; compile-time checks for points off the grid (inline `const` assert) and duplicate chars (`deny(unreachable_patterns)`); doc test + 2 `compile_fail`s (checked they fail for the right reason). New `font.rs` (0-9 A-Z on a 4×6 grid; `push_text`/`push_text_centred`/`text_width` via `Transform`, so units stay intact) and `hud.rs` (`hud_draw_list`: score top-left, high score top-centre, "VECTROIDS" title in attract mode; `theme::{TITLE, TEXT, TEXT_DIM}`). TUI draws it on top of the canvas; the text HUD keeps lives/wave/FPS, right-aligned, and the title box no longer repeats the name. Also fixed 8.2's ambiguous `shapes!` doc link (`cargo doc` now warning-free). 13 new tests; all checks pass. Needs a manual TUI run. GUI use: see Phase 10 note.
2026-12-02 | GLM | 8.4 | Added `macro_tables_equal_the_original_hand_written_arrays` in shapes.rs (pre-staged OLD_* copies vs the shapes!-generated tables, all 7 shapes), dropping their now-unneeded dead_code allowances. Glyph existence was already covered by 8.3's font.rs tests (every_digit_and_letter_has_a_glyph: 0-9 + A-Z, 36 entries, in-cell strokes, pairwise-distinct glyphs). All checks pass, 254 tests.
2026-12-02 | Claude Opus 5.5 | 9.1 | `vectroids-gui/src/physics_thread.rs` + `lib.rs` (core added with `cargo add`): `PhysicsThread` owns the `GameState` on a named thread, 120 Hz accumulator (250 ms catch-up cap, ≤ 5 ms sleeps so stop is prompt), drains `Cmd {Input, Pause, Quit, NewGame}` with `while let Ok(cmd) = rx.try_recv()`; `Shared { snapshot: Arc<RwLock<Snapshot>>, running: Arc<AtomicBool> }`; snapshot (world + vector HUD, shake, scene, scores, lives, wave, table, tick) built outside the lock, write lock held only for the swap; poisoned locks are read, not unwrapped; score tables to save return over a 2nd channel so I/O stays on the GUI side; `stop()`/`Drop` join. 10 tests (20 repeated runs, no flakes); all checks pass.
2026-12-02 | GLM | 9.2 | Switched the TUI to the thread model: new `vectroids-tui/src/physics.rs` (`Cmd {Input, Quit}`, `Snapshot` incl. hud_draw_list + shake, `Shared` with `Arc<RwLock<..>>` + `Arc<AtomicBool>`, 120 Hz accumulator, `while let` drain, swap-only write lock, saves channel); `app.rs` now forwards key edges (incl. Timed-mode expiries via `Keyboard::expire` returning released actions) and draws snapshots; `hud.rs`/`screens.rs` render from the snapshot; the no-panic resize tests moved to snapshot-based `render_frame`; 6 new tests; all checks pass.
2026-12-02 | GLM | 9.3 | Added `vectroids-gui/tests/physics_thread.rs` (public API only, poll-based, `physics_thread.rs` untouched): clearing `running` -> `!is_running()` within 100 ms; a reader thread cloning only the snapshot Arc sees `tick` never go backwards and strictly increase (fresh frames over 200 ms - caught an ordering bug where the worker was stopped before the observation window). All checks pass, 269 tests.
2026-12-02 | Claude Opus 5.5 | 10.1 | Added dioxus 0.7.10 (desktop) + tokio (time) with `cargo add`. `view.rs`: `Playfield` component, `viewBox` = world size, points via `Viewport::to_screen` (1:1, applies shake) + one y-flip `<g>`; `shapes()` joins connected same-colour segments into `<polyline>`s (lone ones → `<line>`, points → `<circle>`), no command lost (tested on a real frame). `main.rs`: 1280×800 window, physics thread started on the title screen (clock seed, config difficulty, saved scores), ~60 Hz `use_future` poll that copies the snapshot out under the read lock and re-renders only on a new `tick`, saves `scores.txt`, `use_drop` clears `running` (the last `Rc` joins). 7 new tests; all checks pass. Needs a manual GUI run (no keyboard until 10.3: attract mode only).
2026-12-02 | GLM 5.3 (opencode) | 10.2 | Neon CRT look: new `assets/style.css` (black bg, `svg.playfield > g` glow via `url(#glow)` + `stroke-linecap: round`, scanlines, vignette), `document::Stylesheet` + `.screen`/`.notice` classes in main.rs, glow `<defs>` (`feGaussianBlur` + `feMerge`, string-literal `in`/`result` attrs) in view.rs; no new tests (pure markup/CSS); all checks pass (276 tests).
2026-12-02 | Claude Opus 5.5 | 10.3 | Added `vectroids-gui/src/keys.rs`: `TryFrom<Key> for Action` on a local `Key(Code)` newtype (physical codes: arrows/WASD, Space, Shift/H, P, Enter, F, Esc/Q) with `UnboundKey` error, and `HeldKeys` turning raw events into clean edges (auto-repeats dropped, an action on two keys goes up only when both are released, `release_all` on blur). `main.rs`: focusable root (`tabindex`, focused on mount) with `onkeydown`/`onkeyup` → `Cmd::Input(action, bool)`, `prevent_default` on bound keys, `onblur` releases everything (no stuck thrust after alt-tab), Esc/Q close the window (thread stopped + joined by the drop path). 7 new tests; all checks pass (283). Needs a manual GUI run.
2026-12-02 | GLM 5.3 (opencode) | 10.4 | HTML overlays: new `overlay.rs` (HUD lives/wave/FPS incl. F-toggle on the GUI side, scene screens mirroring the TUI, gear button + settings panel with difficulty/glow/starfield), `Cmd::{Difficulty,Starfield}` + `Snapshot.{difficulty,sound,thrusting,rocks}` in physics_thread.rs (live settings, kept across NewGame), `Glow` levels as a Playfield prop with the filter moved from style.css to the attribute, `config_text` writing `vectroids.cfg` (glow stays session-only); 6 new tests; all checks pass.
2026-12-02 | GLM 5.3 (opencode) | 10.5 | Retro audio with `rodio` 0.23: new `sound.rs` (best-effort `Audio::probe`, one-shots via `Mixer::add` + `amplify`, looping thrust player, alternating heartbeat at `heartbeat_period(rocks, wave)` clamped 0.25–3 s), `assets/sound/*.wav` synthesized (fire/break/crash/saucer/beat×2/thrust), worker-side `SoundCue` derailed from per-step count diffs in physics_thread.rs (no core change); 7 new tests; all checks pass, 296 total.
2026-12-02 | GLM 5.3 (opencode) | 11.1 | Rewrote README.md for A2: dual build/run (TUI + GUI), physical-keys + settings-panel + sound notes, a one-picture architecture (core → DrawCmd → TUI/GUI, physics thread ↔ renderer with snapshot swaps), the 7-technique table re-linked into both front-ends, project layout with the new gui files, a GUI screenshot slot beside the TUI GIF slot; test count 296. No code changes.
2026-12-02 | Claude Opus 5.5 | 11.2 | Final A2 review. Verified: one lock (`RwLock<Snapshot>`), never nested, never held during `step`; channels unbounded so `send` never blocks; poisoned locks read, not unwrapped; closing the window drops the VirtualDom → last `Rc` → join (checked in dioxus-desktop 0.7.10). Fixed: (1) sound cues rode on one snapshot, so ~half were overwritten between 60 Hz GUI polls — now `take_sound_cues()` over their own channel (`Snapshot.sound` removed); (2) both workers freed the old snapshot inside the write lock — now `mem::replace`, drop after; (3) TUI held the read guard during `terminal.draw` (terminal I/O could stall physics) — now clones first; (4) a table finished in the last frame before quitting was lost — TUI `finish()` joins then drains, GUI `use_drop` drains; (5) after the settings panel the keyboard was dead until a click — panel close/apply/new game refocus the root (new game also closes the panel); (6) heartbeat fired every missed beat at once after a stall — now resyncs. 3 new tests (cue survives 30 publishes and arrives once, `finish` returns the table); 15× repeated thread-test runs, no flakes; all checks pass (298). Needs a manual GUI/TUI run.
2026-12-02 | Claude Opus 5.5 | fix (10.2/10.4) | Live GUI run (driven with real key/mouse events + WebView2 DevTools). Fixed: (1) `asset!("/assets/style.css")` only resolves under the `dx` CLI — with `cargo run` it linked a placeholder URL and 0 CSS rules loaded, so HUD/title/gear/panel fell into page flow below the playfield (plus a scrollbar); now `include_str!` + `Config::with_custom_head`; (2) render loop ran at ~38 FPS because Windows rounds each `sleep(16.7 ms)` up to 15.6 ms steps — now a `tokio::time::interval` (Skip) → ~56–57 FPS; (3) the HUD's FPS readout sat under the gear button — `.hud` moved left. Verified live: title, Enter starts, rotate/thrust/fire, rock breaks + scoring, F FPS, P pause, settings panel, panel close returns the keyboard, game over → initials → `scores.txt` → table, Esc and window ✕ both exit cleanly (147/300 ms). All checks pass (298).
2026-12-02 | Claude Opus 5.5 | fix (10.1) | GUI bullets were drawn exactly like stars (r 0.4 dots), so shots seemed missing. `view::dot_radius(color)`: `theme::BULLET` / `theme::SAUCER_BULLET` dots at r 0.8, stars/sparks stay 0.4 (view-only, core unchanged). 1 new test; checked live; all checks pass (299).
2026-12-02 | Claude Opus 5.5 | fix (2.x/5.3) | Live TUI run in its own conhost window (real key down/up events, screenshots). Verified: title, Enter starts, rotate/thrust/fire (score 0 -> 360 from a spinning spray), hyperspace, F hides FPS, P pause overlay, ~58 FPS, high score read from the shared `scores.txt`, Q/Esc quit restores a clean prompt. Fixed: bullets were one Braille dot like the stars - `draw::point_dots` lights a 2x2 block for `theme::BULLET`/`SAUCER_BULLET`; overlay boxes had no padding (help text touched the border) - `Padding::horizontal(1)` + 2 cols. 1 new test; all checks pass (300).
2026-12-02 | Claude Opus 5.5 | 6 (stretch) | Polygon-accurate collision: `collides` keeps a wrap-aware circle broad phase (bounding radius now covers rock vertices that poke past the collision radius), then `outlines_touch` tests the real outlines — edge crossings + containment for polygon pairs, circle-vs-polygon for bullets; `segments_intersect`, `point_in_polygon`, `circle_touches_polygon`, `polygons_touch` in collision.rs. Near-misses that used to count (bullet beside the ship's nose, rocks grazing the stern notch) now miss. 6 new tests; no existing test needed changes.
2026-12-02 | Claude Opus 5.5 | 6 (stretch) | Motion trails: new `trails.rs` — `Trail` (last 14 ship positions, sampled at 40 Hz independent of `dt`, restarts after hyperspace/respawn jumps, fades out after death, wrap-aware segments) stored as `GameState.ship_trail`, updated by a new `update_trail` system; `push_trails` draws it dimmer with age plus a short streak behind each bullet, before the solid shapes. Front-ends unchanged (plain `DrawCmd::Line`s). 9 new tests; all checks pass. Needs a manual TUI/GUI look.
2026-12-02 | Claude Opus 5.5 | 11.1 (update) | README: exact (outline) collision and motion trails in "What you play" and the architecture notes, trails.rs in the layout, test count 296 → 315. Replays and two-player co-op dropped by the user.
2026-12-02 | Claude Opus 5.5 | tuning (user request) | Faster ship (rotate 4.5→5.5 rad/s, thrust 60→110, max speed 60→90; bullets 90→120 so shots outrun the ship). Easier start: `wave_speed(wave)` (0.55× in wave 1, 0.8× in wave 2, 1.0× from wave 3, +5 %/wave up to 1.3×) and `rocks_split(wave)` (no splitting in wave 1) in flow.rs; `break_asteroids` checks it. Split tests now set `wave = 2`; 3 new tests; README updated; all checks pass (318). GUI is the only front-end the user needs now.
2026-12-02 | Claude Opus 5.5 | tuning (user request) | (1) Title no longer flips to the high-score table every 8 s (attract cycling removed, `SCENE_CYCLE` gone); both screens wait for Enter. (2) Timed waves: `WAVE_DURATION = 60 s`, `GameState.wave_time` counts down in `check_wave`; at zero the wave number goes up; a cleared screen refills with the *current* wave's batch after the delay. GUI HUD shows `WAVE n · m:ss` (`overlay::wave_line`, `Snapshot.wave_time`); the TUI HUD is unchanged. (3) Ship auto-brake: `BRAKE = 0.9` per 1/60 s when not thrusting (stops in ~0.5 s), `DRAG` only while thrusting. Tests updated for the new rules + 6 new; all checks pass (323).
2026-12-02 | Claude Opus 5.5 | notes | Recorded the user's three requests for next session in §7b (S = reverse, easier wave 2, title screen still fluctuating). No code changes.
2026-12-04 | Claude Opus 5.5 | 7b.1 | Reverse thrust: new `Action::Reverse` (`COUNT` 10); `Ship::update` accelerates backwards at `REVERSE_ACCEL = 80` (Thrust + Reverse cancel), reverse uses DRAG not BRAKE, no flame. Bound to `S`/`↓` in GUI and TUI; help line + README controls. 4 new tests.
2026-12-04 | Claude Opus 5.5 | 7b.2 | Easier wave 2: `wave_speed(2)` 0.8 → 0.65; `rocks_split(wave, size)` — wave 2 splits only large rocks (mediums vanish), so 15 pieces instead of 35; counts unchanged. gameplay.rs medium-split scenario moved to wave 3; README; 1 new test.
2026-12-04 | Claude Opus 5.5 | 7b.3 | Title flicker found live (DevTools): the blinking ENTER div was removed from the DOM, so the centred box went 225 ↔ 194 px and the help text jumped 15 px every 1.2 s (also game over / table). Now always rendered with `prompt_class(flash)` → `.prompt.off { visibility: hidden }`; re-measured live: one stable position. 1 new test; all checks pass (328).
2026-12-04 | Claude Opus 5.5 | tuning (user request) | `WAVE_DURATION` 60 → 45 s (full splitting at 1:30 instead of 2:00, rock cap at ~5 min); README.
2026-12-04 | Claude Opus 5.5 | GUI (user request) | Pause menu: Esc/Q no longer close a running game — `keys::quit_key(scene, code)` → TogglePause during play (Esc resumes, Q quits from the menu), Quit on title/table/game over, Ignore while respawning or naming. New `overlay::PauseMenu` (RESUME / NEW GAME / SETTINGS / QUIT buttons, `.box.menu` takes the mouse). Verified live with real keys and mouse clicks. 2 new tests.
2026-12-04 | Claude Opus 5.5 | core + GUI (user request) | Full-name high scores: `NAME_LEN` 3 → 16, `pub validate_name` (letters/digits/inner spaces/`- _ . '`), `scores.txt` parses the score as the last word so names may contain spaces (old files still load); `GameState::submit_name(&str) -> Result<Option<usize>, ScoreError>`; arcade initials kept for the TUI via `INITIALS_LEN = 3`. GUI `overlay::NameEntry` text box (autofocus, live `n/16` hint + error text, Enter/SAVE) → `Cmd::SubmitName` (`Cmd` lost `Copy`); tables in both front-ends pad to the longest name. Verified live ("Test Pilot" saved and listed; user's scores.txt restored after). 8 new tests; all checks pass (338).
2026-12-04 | Claude Opus 5.5 | GUI (user request) | Clickable pause button: `overlay::PauseButton` left of the ⚙ gear, only while Playing/Paused (`pause_button(scene)` → ⏸ "Pause" / ▶ "Resume", hidden while respawning, like Esc); click sends `Cmd::Pause` and refocuses the playfield. HUD moved left to clear it. Verified live via DevTools (hidden on title, pause → menu → resume, no HUD overlap). TUI stays the A1 prototype (user decision: GUI is the finished version). 1 new test; all checks pass (339).
2026-12-04 | Claude Opus 5.5 | portability (user request) | Checked moving the project to a university PC by USB stick. Sound WAVs now `include_bytes!` into the GUI exe (was read via the build-time `CARGO_MANIFEST_DIR` path or `exe/assets`, so a copied exe went silent; `sounds_dir` removed, test now decodes the embedded bytes). `rust-version = "1.89"` in all three crates (highest dependency MSRV: uuid 1.89). README: "Moving the project to another PC" (skip `target/`, Rust 1.89+, internet for first build, WebView2 / Linux packages). Verified: fresh copy of the 66 tracked files (no target) builds `--release --locked` and passes all 339 tests; the lone exe runs from an unrelated folder.
2026-12-04 | Claude Opus 5.5 | GUI (user request) | Main menu + keyboard menus: new `menus.rs` (`menu_key`, `pause_menu_key`, `confirm_key`, `panel_key` pure + tested; `PauseMenu` moved here with a MAIN MENU entry, new `ConfirmMainMenu` "your progress will be lost", NO is the default). `Cmd::MainMenu` → `GameState::title` keeping scores/difficulty/starfield, abandoned score not entered. Arrows/WASD move, Enter/Space choose, Esc back, in the pause menu, the question and the settings panel (←/→ change values); each menu focuses itself, one menu on screen at a time; a `use_memo`/`use_effect` gives the keyboard back to the playfield when the pause ends (fixed live: focus was lost after YES). Verified live via DevTools key events. 7 new tests; all checks pass (346).
2026-12-04 | Claude Opus 5.5 | README (user request) | Screenshot tours of both assignments: "Assignment 1: the terminal game" and "Assignment 2: the desktop game" sections (each part of the game on a screenshot with the technique behind it, plus a requirements checklist) and "What is not implemented"; 13 PNGs in docs/screenshots/ captured from the real release builds (scores.txt restored, test vectroids.cfg removed). Placeholder GIF slot replaced by a TUI/GUI side-by-side. Fixed live: the settings panel's ▶ row marker showed as "â-ĵ" (the injected <style> has no charset) → CSS escape \25B6. All checks pass (346).
2026-12-04 | Claude Opus 5.5 | README (user request) | User rewrote the README (d789d5f). Added three Excalidraw diagrams in docs/diagrams/ (architecture: core → 120 Hz physics thread → Arc<RwLock<Snapshot>> → TUI/GUI; phantom types Local → World → Screen with the E0308 case; one physics step = the SYSTEMS list), each as an .svg with embedded fonts plus an editable .excalidraw source, exported with the official Excalidraw library; the ASCII architecture drawing is kept in a collapsible "Text version".
2026-12-04 | Claude Opus 5.5 | README (user request) | Split the assignment tours out of the README into docs/assignment-1.md and docs/assignment-2.md (headings one level up, paths fixed, back/next links); README keeps a "The Two Assignments" overview table (front-end, folder, run command, techniques, walkthrough link), 309 → 176 lines. All 61 relative links checked.
