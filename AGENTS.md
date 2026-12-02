# AGENTS.md — vectroids

Project instructions for every coding agent in this repo: **Kimi Code**, Claude Code, GLM, DeepSeek.
Kimi Code loads this file automatically. Claude Code loads it through CLAUDE.md.
The full roadmap is in **PLAN.md**. Read only the phase you're working on, not the whole file.

> **Do not run `/init`** (Kimi) or let any tool regenerate this file. It is hand-written; regenerating it would lose the rules below.

## Project in one paragraph
An Asteroids-style arcade game in Rust for a university course. `vectroids-core` is a dependency-free
library with all game logic, physics, collision and particles. It outputs a renderer-agnostic draw
list (`Vec<DrawCmd>`). `vectroids-tui` draws that list on a Ratatui **Braille canvas** (Assignment 1).
`vectroids-gui` draws it as SVG in Dioxus desktop, with physics on its own thread (Assignment 2).
Coordinates use **phantom unit types** (`Vec2<Local>`, `Vec2<World>`, `Vec2<Screen>`). The code must
visibly demonstrate phantom types, TryFrom, error handling and closures/HOFs, and later Arc,
while let and macro_rules!.

## Commands
```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run -p vectroids-tui --release     # needs a real terminal; see note below
cargo run -p vectroids-gui --release     # Assignment 2
```
Before saying a task is done, **build, test, clippy and fmt must all pass.**

**Don't run `vectroids-tui` yourself.** It takes over the terminal and waits for keyboard input, so it
will hang your shell. Verify with `cargo build` and tests, then ask the user to run it and report
what they see.

## Which tasks you may take
Tasks in PLAN.md are tagged **[Hard]** or **[Light]**.

| Agent | May do |
|---|---|
| **Kimi Code**, Claude Code | [Hard] and [Light] |
| GLM, DeepSeek | [Light] only |

- If you're a [Light]-only model and a task turns out to need changes to `math/`, `collision.rs`,
  `game.rs`, the game loop, input handling or any public signature in core, stop and write the
  reason in the PLAN.md Progress Log instead of improvising.
- **One task (one checkbox) per request.** Keep diffs small and focused.

## Workflow for each task
1. Find the task in PLAN.md and read **its phase** plus §3 (Core design) sections it refers to.
2. Read only the files you'll touch.
3. Implement. Write or update tests in the same step.
4. Run build → test → clippy → fmt. Fix everything they report.
5. Tick the checkbox, add a Progress Log line, summarise (see "When you finish").

## Hard rules
1. **No game engines or physics crates** (Bevy, macroquad, ggez, rapier, nalgebra, glam…). Maths and physics are hand-written.
2. `vectroids-core` has **no dependencies**: no `rand` (use `math/rng.rs`), no `thiserror`/`anyhow`.
3. **No `unwrap()` / `expect()` / `panic!` in non-test core code.** Return `Result`/`Option`.
4. `#![forbid(unsafe_code)]` stays in core.
5. **Never bypass the unit types.** Don't add `From<Vec2<World>> for Vec2<Screen>` or any public way to change a unit except `Transform::apply` and `Viewport::to_screen`. Don't make `Vec2`'s `PhantomData` field public.
6. **Core does no I/O and reads no clock inside `GameState::step`.** Time comes in as `dt`; randomness comes from `GameState.rng`.
7. **Front-ends contain no game logic.** They translate input → `Action` and `DrawCmd` → pixels/dots.
8. Add dependencies with `cargo add`, not by hand-editing versions.
9. Don't refactor outside the task's scope. Don't rename public items. Don't delete or weaken tests to make them pass.
10. Library APIs change between versions (Ratatui, crossterm, Dioxus). Check the installed version's docs (`cargo doc --open`, docs.rs, or an MCP docs tool) instead of guessing from memory.

## Design guard rails (mainly for [Hard] tasks)
- `Vec2<U>` must stay `Copy` for every `U`: implement `Clone`/`Copy`/`Debug`/`PartialEq` **manually**, since derive would add a `U: Copy` bound.
- `Vec2::new` must be `const fn` so the A2 `polygon!` macro can build `const` shape tables.
- `GameState::step(dt, &InputState)` is pure and deterministic. A2 moves it onto a thread unchanged, and the tests rely on it.
- Game loop: fixed timestep `DT = 1/120 s` with an accumulator; rendering targets ~60 FPS. Physics must not depend on frame rate.
- Collision: detect into an index list first, apply responses afterwards (remove with `retain` or `swap_remove` in descending order). Don't use `RefCell` or `unsafe` to fight the borrow checker.
- Wrap-aware everything: distance, collision and drawing (draw a ghost copy on the opposite edge).
- Ratatui `Canvas` y-axis points up, like World. Letterbox to keep the aspect ratio. Each Braille cell has one foreground colour; the last-drawn colour wins in that cell.
- Terminal input: many terminals don't send key-release events. Use `supports_keyboard_enhancement()` + `REPORT_EVENT_TYPES` when available; otherwise treat a key as held for ~120 ms after its last press/repeat. Pop the flags on exit.
- `TryFrom<Key> for Action` lives in `vectroids-tui` with a local `struct Key(KeyCode)` newtype (orphan rule).
- Physics thread (A2): hold the `RwLock` write guard only to swap in the new snapshot, never during `step`. Join the thread on exit.
- Keep the `compile_fail` doc test proving `Vec2<World> + Vec2<Screen>` doesn't compile.

## Git & authorship
Remote: `git@github.com:Ridzzz0Alam/vectroids.git`, branch `main`.
- **The user (Ridzzz0Alam) is the sole author of this repository.** Commit only with the
  user's configured git identity. Never pass `--author`, never change `user.name` / `user.email`.
- **No AI attribution anywhere:** no `Co-Authored-By:` trailers, no "Generated with …" lines, no
  agent or model names in commit messages, PR titles/descriptions or code comments. GitHub turns
  co-author trailers into contributors, and the only contributor must be the user.
- Commit or push only when the user asks. One task per commit; message like
  `8.3: vector font (glyphs!, font.rs, hud_draw_list)`.
- Never commit `target/` or the local save files `scores.txt` / `vectroids.cfg` (all in `.gitignore`).

## Code conventions
- Edition 2024, `rustfmt` defaults. Files under ~400 lines.
- World: `0..WORLD_W × 0..WORLD_H`, **y grows upward**, angles in radians, 0 = pointing up (+y), positive = counter-clockwise.
- Speeds are world units per second; everything is multiplied by `dt`.
- Colours: use the `theme.rs` table, not inline `Rgb(…)` literals.
- Public items get a `///` doc comment; one line is fine.
- Unit tests in `#[cfg(test)] mod tests` at the bottom of the file; scenario tests in `vectroids-core/tests/`.
- Use a fixed RNG seed in tests (`Rng::new(42)`) so they're deterministic.
- Test names describe behaviour: `large_asteroid_splits_into_two_medium`.
- TUI: never panic on input or resize; always restore the terminal.

## Where things are
| What | File |
|---|---|
| Vectors, unit markers, transforms, wrap, RNG | `vectroids-core/src/math/` |
| Polygon data | `vectroids-core/src/shapes.rs` |
| Ship / asteroid / bullet / saucer | `vectroids-core/src/entity/` |
| Particles, debris, emitters | `vectroids-core/src/particles.rs` |
| Collision | `vectroids-core/src/collision.rs` |
| Scenes, waves, scoring, `step()` | `vectroids-core/src/game.rs` |
| Draw list | `vectroids-core/src/render.rs` |
| Config / high scores + errors | `vectroids-core/src/{config,score}.rs` |
| TUI loop, keys, Braille drawing, HUD | `vectroids-tui/src/{app,keys,draw,hud}.rs` |
| GUI, physics thread (A2) | `vectroids-gui/src/{main,physics_thread,view}.rs` |

## When you finish
1. Tick the task's checkbox in PLAN.md.
2. Add one line to PLAN.md → Progress Log: `YYYY-MM-DD | <model> | <phase.task> | <short note>`.
3. If you finished a [Hard] task that unblocks [Light] tasks, make sure those tasks name the file, function signatures and expected tests, so a weaker model can do them.
4. Summarise what changed in ≤5 bullet points. Don't paste whole files back.