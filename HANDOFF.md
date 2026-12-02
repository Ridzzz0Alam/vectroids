# HANDOFF — session notes (2026-12-02, updated after 10.1 by Claude)

Quick "where are we" for the next session (any agent). The source of truth is still
**PLAN.md**: checkboxes plus the per-task Progress Log at the bottom.

## Status
- **47 of 47 tasks done. All phases are complete (A1 and A2).** 11.2 (final A2 review, Claude)
  fixed: lost sound cues (now their own channel), the TUI holding the snapshot lock during
  terminal I/O, scores finished right before quitting, keyboard focus after the settings
  panel, heartbeat bursts after a stall. A live GUI run afterwards (Claude drove it; the user
  confirmed sound) fixed: CSS never loading without `dx`, ~38 FPS render loop (now ~57),
  HUD under the gear button, bullets too small to see (now r 0.8 vs stars 0.4).
  Only the human jobs below remain.
- Verified at handoff time: build, test (**300 passing: 196 core + 6 gameplay + 6 settings + 39 GUI + 2 GUI-file + 41 TUI + 10 doc tests**), clippy `-D warnings`, `cargo fmt`,
  and `cargo doc --no-deps` (warning-free, enforced by `#![warn(missing_docs)]` in core).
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
| 2.2, 2.3, 3.1, 3.4, 3.6, 4.2, 4.4–4.6, 5.2, 5.3, 5.5, 5.6, 6.2, 7.1–7.3, 8.2, 8.4, 9.2, 9.3 | GLM | Draw list, shapes, asteroids, gameplay tests, dust/sparks/flame flicker, shake + `shake_offset`, starfield, per-size theme, `hud.rs`, `screens.rs`, `config.rs`, `tests/settings.rs`, saucer explosion + red saucer bullets, README, rustdoc completeness, macro-table tests, the TUI on the thread model |
| 3.2, 3.3, 3.5, 4.1, 4.3, 5.1, 5.4, 6.1, 7.4, 8.1, 8.3, 9.1, 10.1, 10.3 | Claude | Input, ship/bullets, collision, particles/`effects.rs`, ship death, scenes/waves (the `game/` split), high scores + name entry, saucers + the FPS double-toggle fix, final A1 review, `polygon!`, `glyphs!` + `font.rs` + core `hud.rs`, the GUI physics thread, the Dioxus SVG view (`view.rs`, `main.rs`), GUI keyboard (`keys.rs`) |
| 10.2, 10.4, 10.5, 11.1 | GLM 5.3 (opencode) | Neon CRT `style.css` + `<defs>` glow filter, HTML HUD/scene screens/settings panel (`overlay.rs`), live settings cmds, `rodio` sound (`sound.rs` + synthesized WAVs, `SoundCue` diffing), A2 README rewrite |

## Next tasks
- No code tasks left. Optional: stretch goals (PLAN.md §6).
- GUI verified live on 2026-12-02 (title, play, fire, pause, FPS, panel, refocus, initials →
  `scores.txt`, Esc/✕ exit; sound confirmed by the user). TUI verified live the same day
  (play, fire, hyperspace, FPS, pause, quit leaves a clean prompt; bullets now 2x2 Braille
  blocks). Remaining human job: **the two README media slots** (TUI GIF + GUI screenshot).
- Reference checklist — run the GUI (`cargo run -p vectroids-gui --release`) and play **with keyboard OR the
  settings panel** (gear ⚙ top-right: difficulty/glow/starfield SAVEs `vectroids.cfg`; NEW
  GAME starts wave 1 and closes the panel; closing the panel hands the keyboard back to the game); check: attract screen + ENTER starts; neon glow/scanlines/vignette (glow is
  switchable in the panel); HUD lives/wave; F shows FPS; sounds — laser, rock break, ship
  crash, saucer warble, heartbeat speeding up as rocks drop, engine rumble while thrusting;
  P pause; Esc/Q quits. Then the TUI checklist below; **record the two README media slots**
  (TUI GIF + GUI screenshot).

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
- `starfield` and `theme` config knobs: `starfield` is now live in the GUI (panel + TUI loads
  it: `start_physics` clears `game.stars`); `theme` is still inert (only Neon exists); rock
  speed per difficulty was never a distinct knob.
- `README.md` GIF is a placeholder.
- Bundled (`dx`) sound: the WAVs are looked up next to the exe or in the crate's `assets/`
  dir; a mangani-hashed asset folder may rename them — sound silently degrades. Dev
  `cargo run` is the supported path.

## Warning
Agents ran **in parallel several times and overwrote each other's files** before git existed
(`entity/mod.rs`, `particles.rs` twice, `shapes::SAUCER`). The project is now a git repo:
`git@github.com:Ridzzz0Alam/vectroids.git`, branch `main`. Follow AGENTS.md "Git & authorship":
the user is the **sole author** (no co-author trailers, no AI attribution), commit only when
asked, **one task per commit**, and stage only that task's files (check `git status` against
the Progress Log first). Still prefer one agent at a time.

## 10.2 (done 2026-12-02)
- `assets/style.css` is compiled in (`include_str!`) and injected with `Config::with_custom_head`.
  (10.2 used `document::Stylesheet { href: asset!(..) }`, but `asset!` only resolves under the `dx`
  CLI: with `cargo run` it linked a placeholder URL and **no CSS loaded at all**, so the overlays
  fell below the playfield. Found and fixed in a live GUI run after 11.2.)
- Neon glow = SVG filter `<filter id="glow">` (feGaussianBlur 0.9 + feMerge) in `view.rs`'s
  `<defs>`, applied by CSS to `svg.playfield > g`. If frames drop, lower `GLOW_BLUR` or
  glow the polylines only.
- Dioxus rsx quirk to remember: SVG attributes with no dioxus mapping (`in`, `result`,
  `stdDeviation`) are written as string-literal attribute names (`"in": "blur"`) and are
  emitted verbatim — no `dangerous_inner_html` needed.
- Needs a manual GUI run: attract mode + glow + scanlines + vignette look right.

## 10.4 + 10.5 (done 2026-12-02, by GLM 5.3 via opencode)
- `vectroids-gui/src/overlay.rs` (10.4): `Hud` (lives `▲×N` capped at 8 icons, WAVE, FPS
  readout; F toggles it on the GUI side per the 10.3 note), `Screens` (title/table/pause/
  game-over/initials boxes copied from the TUI's `screens.rs`), `GearButton` + `SettingsPanel`
  (difficulty, glow, starfield; SAVE → main.rs writes `vectroids.cfg` via
  `overlay::config_text` — tested against core's parser — and sends `Cmd::Difficulty`/
  `Cmd::Starfield`; NEW GAME → `Cmd::NewGame`).
- Panel/gear are **siblings of the focused root** in main.rs: their key events can't bubble
  into the game handlers, so no `stop_propagation` is needed (supersedes the 10.3 note). The
  overlay boxes are centred HTML over the playfield (`.overlay`, z-index 2).
- Glow: `view::Glow` (Off/Low/High) is a `Playfield` prop; `style.css` no longer applies
  `filter: url(#glow)` — the `<g>` attribute carries it (`none` when Off). Glow is
  **session-only**: it is not a key in core's strict `vectroids.cfg` format.
- `vectroids-gui/src/sound.rs` (10.5): `Audio::probe()` is best-effort (no device / missing
  WAV ⇒ silent, no panic). rodio **0.23** API: `DeviceSinkBuilder::open_default_sink()` →
  `MixerDeviceSink` (hold it), one-shots `Mixer::add(source.amplify(v))`, the thrust loop is
  `Player::connect_new(&Mixer)` + `repeat_infinite` + `set_volume(0|0.35)`.
- Samples: `assets/sound/{fire,break,crash,saucer,beat-1,beat-2,thrust}.wav` (synthesized,
  committed; generator script lives outside the repo). The worker diffs per-step counts into
  `SoundCue` in `physics_thread.rs`, sent over their own channel and drained with
  `take_sound_cues()` each GUI frame (11.2; core consumes its `GameEvent`s inside `step`, so events
  are not observable — diffing bullets↑/rocks↓/lives↓/saucer+score is the gui-only way); the
  heartbeat is GUI-side at `heartbeat_period(rocks, wave)`, alternating two tones, only while
  `Playing`/`LifeLost`.
- `Snapshot` gained `difficulty/thrusting/rocks` (`sound` moved to a channel in 11.2); worker keeps the starfield/difficulty
  settings across `NewGame`. 13 new tests (all pure or via the public `PhysicsThread` API).
- Needs a manual GUI run: see "Next tasks" above.
