# Assignment 2 (Desktop Game)

[← Back to the README](../README.md) · [← Assignment 1 (Terminal Game)](assignment-1.md)

```bash
cargo run -p vectroids-gui --release
```

The goal for Assignment 2 was to build a GUI version of the game that adds at least two more techniques. The desktop version reuses `vectroids-core` without changing its game logic and adds **three** new techniques, namely `Arc`, `while let`, and `macro_rules!`.

## Title Screen with Glowing SVG Graphics

![Desktop title screen: neon VECTROIDS title, help box and drifting rocks](screenshots/gui-title.png)

The core library outputs the exact same list of draw commands (`Vec<DrawCmd>`) for both front-ends. While the terminal turns those commands into Braille dots, the Dioxus desktop app renders them as crisp SVG lines with a neon glow filter, faint CRT scanlines, and a dark vignette around the edges. It also adds an HTML HUD for lives and wave timers, clickable buttons, a settings panel, and synthesized retro sound effects (lasers, rock explosions, ship crashes, engine rumble, and a two-tone heartbeat that speeds up as you clear rocks).

## Compile-Time Shapes and Vector Font with `macro_rules!`

Every polygon outline (the ship, thrust flame, five asteroid shapes, and flying saucer) and the entire 4×6 vector font for `0-9` and `A-Z` are generated at compile time by three macros in [macros.rs](../vectroids-core/src/macros.rs).

- **`polygon!`** builds a single shape from `(x, y)` pairs and refuses to compile if there are fewer than 3 corners.
- **`shapes!`** generates all named wireframe tables in [shapes.rs](../vectroids-core/src/shapes.rs).
- **`glyphs!`** builds the vector font in [font.rs](../vectroids-core/src/font.rs) and refuses to compile if a point sits outside the grid or if a letter is defined twice.

Both front-ends share these tables, so the dotted title in the terminal version comes from the exact same macros.

## Smooth Gameplay with `Arc` and a Background Physics Thread

![Desktop gameplay in wave 2: rocks, dust clouds, orange sparks and the ship's thrust flame](screenshots/gui-play.png)

Game physics always runs at a steady **120 updates per second** on its own background thread in [physics_thread.rs](../vectroids-gui/src/physics_thread.rs), completely separate from the 60 FPS window renderer. The two threads share state safely using `Arc`.

- **`Arc<RwLock<Snapshot>>`** holds the latest rendered frame. The physics thread builds each new snapshot outside the lock and holds the write lock only for the brief swap, while the GUI reads snapshots about 60 times per second.
- **`Arc<AtomicBool>`** acts as the running flag. When you close the window, the flag is cleared and the physics thread finishes and joins cleanly.

## Settings and Pause Menus with `while let`

| Settings Panel (Game Keeps Running Behind It) | Pause Menu (Esc, P, or the ⏸ Button) |
|---|---|
| ![Desktop settings panel: difficulty, glow, starfield, SAVE and NEW GAME](screenshots/gui-settings.png) | ![Desktop pause menu: RESUME, NEW GAME, MAIN MENU, SETTINGS, QUIT](screenshots/gui-pause-menu.png) |

Every key press, menu click, and settings change (difficulty or starfield) is sent to the physics thread as a `Cmd` message over an `mpsc` channel. Before each physics update, the worker drains all waiting commands using `while let Ok(cmd) = rx.try_recv()`. The GUI also uses `while let` to drain incoming sound cues and high-score save requests so nothing is dropped between frames. Every menu works with both the mouse and the keyboard, and saving the settings panel writes straight to `vectroids.cfg`.

## Full-Name High Scores

| Entering a Name (Up to 16 Characters) | Top-10 High-Score Table |
|---|---|
| ![Desktop: new high score, typing "Demo Pilot"](screenshots/gui-name-entry.png) | ![Desktop: high-score table with Demo Pilot first](screenshots/gui-scores.png) |

When you set a high score in the desktop app, you can type a full name of up to 16 characters using letters, digits, spaces, and `- _ . '`. If you enter an invalid name, `validate_name` explains why right below the text box.

## Error Handling in the Desktop Version

![Desktop title screen showing the same config warning in yellow](screenshots/gui-config-warning.png)

Just like the terminal version, a broken `vectroids.cfg` shows a yellow warning on the title screen and falls back to defaults. If the computer has no audio device, sound silently disables itself instead of crashing.

## Assignment 2 Checklist

| Requirement | Status | Where It Lives |
|---|---|---|
| Desktop GUI version (Dioxus) | ✅ Done | [vectroids-gui/](../vectroids-gui/src/) |
| Same core reused with unchanged logic | ✅ Done | Both front-ends render the same `Vec<DrawCmd>` |
| At least 2 new techniques | ✅ 3 added | `Arc`, `while let`, and `macro_rules!` |
| `Arc` | ✅ Done | `Arc<RwLock<Snapshot>>` and `Arc<AtomicBool>` |
| `while let` | ✅ Done | Draining command, sound, and save channels |
| `macro_rules!` | ✅ Done | `polygon!`, `shapes!`, and `glyphs!` with compile-time checks |
| Extra polish | ✅ Done | Retro sound, settings panel, pause menu, mouse support, and full-name scores |

---

[← Back to the README](../README.md) · [← Assignment 1 (Terminal Game)](assignment-1.md)
