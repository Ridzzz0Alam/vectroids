# HANDOFF — session notes (2026-12-02, updated after 10.1 by Claude)

Quick "where are we" for the next session (any agent). The source of truth is still
**PLAN.md**: checkboxes plus the per-task Progress Log at the bottom.

## Status
- **43 of 47 tasks done. Phases 1–7 are complete (A1 is done!)**; Phases 8.1–8.4 (macro_rules!, vector font) are all done;
  Phase 9 (physics thread) is complete: 9.1 (gui, Claude) + 9.2 (the TUI runs the same
  model, GLM) + 9.3 (gui file tests, GLM). Phase 10: **10.1 done** (Dioxus SVG view),
  **10.2 done** (`assets/style.css`: neon `#glow` filter + scanlines + vignette; `view.rs`
  grew the `<defs>`, `main.rs` the `Stylesheet`/`.screen` — needs a manual GUI look);
  **10.3 done** (keyboard: `keys.rs` + focusable root in `main.rs`; the GUI is playable).
  Phase 11 (hand-in) remains.
- Verified at handoff time: build, test (**196 core + 6 gameplay + 6 settings + 36 TUI + 10 doc tests = 254 passing**), clippy `-D warnings`, `cargo fmt`, and
  `cargo doc --no-deps` (now warning-free, enforced by `#![warn(missing_docs)]` in core).
- Full game loop exists: title (attract) → play through waves → game over → initials →
  high-score table (real, persisted in `scores.txt`) → attract cycle. A broken
  `vectroids.cfg` / `scores.txt` shows a notice on the title screen, never a crash.
- **Not yet verified by hand in a real terminal** since task 3.2. Run
  `cargo run -p vectroids-tui --release` in Windows Terminal/WezTerm and check:
  attract screen with drifting rocks; Enter starts wave 1; ←/→ A/D rotate, ↑/W thrust,
  Space fire (≤4), Shift/H hyperspace (10 % explode); ship shatters into cyan debris with
  sparks + screen shake; rocks split (2×) with grey dust sized by size; flame flickers;
  starfield parallax; saucer flies in, zig-zags, shoots (red bullets) and explodes into
  debris + sparks; P pause; F FPS toggle; game over → 3-letter initials → table; write a
  nonsense `vectroids.cfg` (e.g. `oops`) → notice on the title, game still runs on defaults.
- `README.md` now exists (7.1); its **GIF slot is a placeholder** — record a minute of
  play (`asciinema rec` + `agg`, or any screen recorder) and drop it next to the README.

## Who did what
| Task | Agent | What |
|---|---|---|
| 1.2–1.6, 2.1 | Kimi | Maths, phantom units, RNG, TUI loop |
| 2.2, 2.3, 3.1, 3.4, 3.6, 4.2, 4.4–4.6, 5.2, 5.3, 5.5, 5.6, 6.2, 7.1–7.3, 8.2 | GLM | Draw list, shapes, asteroids, gameplay tests, dust/sparks/flame flicker, shake + `shake_offset`, starfield, per-size theme, `hud.rs`, `screens.rs`, `config.rs`, `tests/settings.rs`, saucer explosion + red saucer bullets, README, rustdoc completeness |
| 3.2, 3.3, 3.5, 4.1, 4.3, 5.1, 5.4, 6.1, 7.4, 8.1, 8.3, 9.1, 10.1, 10.3 | Claude | Input, ship/bullets, collision, particles/`effects.rs`, ship death, scenes/waves (the `game/` split), high scores + name entry, saucers + the FPS double-toggle fix, final A1 review, `polygon!`, `glyphs!` + `font.rs` + core `hud.rs`, the GUI physics thread, the Dioxus SVG view (`view.rs`, `main.rs`), GUI keyboard (`keys.rs`) |

## Next tasks
- **GLM ([Light]):** 10.4 HTML HUD overlays + settings panel (PLAN.md has notes from 10.3:
  FPS toggle, stop key events bubbling out of form inputs). Optional 10.5 sound, then 11.1 README.
- **Claude / Kimi ([Hard]):** 11.2 final A2 review.
- Human: run the GUI (play it: arrows/WASD, Space, Shift/H, P, Enter, Esc/Q quits; alt-tab while thrusting must not leave the ship thrusting; neon glow, scanlines and
  vignette visible since 10.2 — if the glow costs frames, see the 10.2 note in PLAN.md;
  closing the window exits cleanly) and the TUI (now on its own physics thread since 9.2);
  record the README GIF.

## Design decisions to know
- `game/` is split: `mod.rs` (`GameState`, `Scene`, `step`, `SYSTEMS`), `world.rs`
  (movement, collisions), `flow.rs` (scenes, waves, lives, respawn, name entry),
  `saucers.rs` (saucer timer, flight, shots, hits; wave waits for the saucer),
  `test_support.rs` (helpers for tests).
- `GameState::new(seed)` = a game already in play (tests use it); `GameState::title(seed)` =
  attract mode (the TUI starts there). `Scene::LifeLost { timer }` replaced `respawn_timer`.
- Gameplay records `GameEvent`s; `effects.rs` turns them into particles, debris and shake
  (dust 30/16/8 by size, sparks 10/24 per hit/ship-lost, 20/14 per saucer kind, shake
  0.5 large break / 1.0 ship lost / 0.3 saucer, capped at 1). [Light] tasks change effects
  in `effects.rs` / `render.rs` / `theme.rs`, never `game/`.
- `render.rs` draws stars → particles/debris (faded colours) → solids; bullets are Point
  commands coloured **per owner** (`theme::BULLET` white vs `theme::SAUCER_BULLET` red);
  `push_outline` adds wrap ghost copies; `flame_flicker(elapsed)` and
  `shake_offset(&state)` are pure and deterministic (no rng, no clock — AGENTS.md rules).
- `particles.rs`: `Particle`/`Debris` fade via `Rgb::scaled`; emitters `spark_burst` /
  `dust_burst(color, speed)` / `cone`; `emit` is capped at `MAX_PARTICLES` (600);
  `Debris::shatter(shape, transform, extra_vel, color, rng)` = one tumbling piece per edge.
- `starfield.rs`: 36 far + 24 near dim stars (`new_field(rng)`), disjoint speed bands.
- Config: `config::read(path)` is strict, `config::load(path)` is lenient (missing file =
  silent defaults; broken = defaults **plus** `Some(error)`). The TUI composes config
  errors into the same title-screen notice as score errors (`app.rs::push_notice`).
  `Difficulty` sets saucer frequency (`GameState.difficulty`, `saucer_interval`); rock
  speed, `starfield` and `theme` are parsed but **not yet wired** (A2 settings).
- `Action::ToggleFps` (F key) is view-only; the gameplay pipeline ignores it. Only counted
  when a frame actually runs physics steps (`app.rs::toggles_fps`).
- `theme.rs` is the single colour table (`theme::rock(size)` maps sizes to darker→whiter).
- High scores: core owns the table (`GameState.high_scores`) and name entry; the front-end
  only loads it at start and saves when `take_scores_to_save()` returns `Some`. File errors
  become a notice on the title / high-score screens, never a panic.
- Initials use rotate/fire, not typed letters (arcade style, no letter keys in `Action`).
- TUI release fallback: first press is held 250 ms, repeats 120 ms; Windows always reports
  releases. `Key(crossterm KeyCode)` newtype + `TryFrom` in `vectroids-tui/src/keys.rs`.
- Rustdoc: every public core item is documented (`#![warn(missing_docs)]` in
  `vectroids-core/src/lib.rs`); keep it that way.
- Phase 9 threading exists twice, on purpose (front-end agnostic): the GUI's
  `vectroids-gui/src/physics_thread.rs` (8.x/9.1) and the TUI's
  `vectroids-tui/src/physics.rs` (9.2) - same model, same rules (snapshot built outside
  the lock; write lock only for the swap; `while let` command drain; prompt stop with a
  5 ms sleep bound; saver channel). `Keyboard::expire` now returns the actions it
  released so Timed-mode expiries reach the thread. File-level thread tests live in
  `vectroids-gui/tests/physics_thread.rs`; snapshot-based no-panic render tests live in
  `app.rs`.
- `macros.rs`: `polygon!` (8.1) + `shapes!` (8.2, accepts `#[doc]`-style `#[$meta]` per
  entry). All shape tables in `shapes.rs` are macro-generated now; the pre-8.2 arrays
  survive as `cfg(test)` `OLD_*` copies for 8.4. `shapes::SAUCER` was reconstructed in
  8.2 (its original vertices were lost in a parallel-session collision — see PLAN log).
- New tests live either at the bottom of a module (`#[cfg(test)]`) or in
  `vectroids-core/tests/` (`gameplay.rs` gameplay-through-public-API,
  `settings.rs` file-level config/score tests with temp files named by process id).

## Known issues (small, not fixed)
- Rock speed / starfield / theme config knobs are inert (see above), waiting for A2.
- `README.md` GIF is a placeholder.

## Warning
Agents ran **in parallel several times and overwrote each other's files** before git existed
(`entity/mod.rs`, `particles.rs` twice, `shapes::SAUCER`). The project is now a git repo:
`git@github.com:Ridzzz0Alam/vectroids.git`, branch `main`. Follow AGENTS.md "Git & authorship":
the user is the **sole author** (no co-author trailers, no AI attribution), commit only when
asked, **one task per commit**, and stage only that task's files (check `git status` against
the Progress Log first). Still prefer one agent at a time.

## 10.2 (done 2026-12-02)
- The GUI now loads `assets/style.css` via `document::Stylesheet { href: asset!("/assets/style.css") }`
  (dev asset resolution serves it from the crate's `assets/` dir — verified in dioxus-desktop 0.7.10).
- Neon glow = SVG filter `<filter id="glow">` (feGaussianBlur 0.9 + feMerge) in `view.rs`'s
  `<defs>`, applied by CSS to `svg.playfield > g`. If frames drop, lower `GLOW_BLUR` or
  glow the polylines only.
- Dioxus rsx quirk to remember: SVG attributes with no dioxus mapping (`in`, `result`,
  `stdDeviation`) are written as string-literal attribute names (`"in": "blur"`) and are
  emitted verbatim — no `dangerous_inner_html` needed.
- Needs a manual GUI run: attract mode + glow + scanlines + vignette look right.
