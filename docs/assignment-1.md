# Assignment 1 (Terminal Game)

[← Back to the README](../README.md) · [Assignment 2 (Desktop Game) →](assignment-2.md)

```bash
cargo run -p vectroids-tui --release
```

The goal for Assignment 1 was to build a console-only game using at least two course techniques. This terminal version delivers a full Asteroids game using **four** of them, namely phantom type parameters, `TryFrom` and `TryInto`, custom error handling, and closures with higher-order functions.

## Title Screen and Braille Graphics

![Terminal title screen: VECTROIDS in dotted vector letters, rocks drifting behind the help box](screenshots/tui-title.png)

Instead of using plain letters or ASCII art, the game draws on a Ratatui Braille canvas. Each terminal cell acts as a tiny 2×4 dot grid, which makes diagonal lines look smooth like an old arcade screen. The `"VECTROIDS"` title, the score numbers, and every ship or rock outline are drawn from line segments while rocks drift in the background until you press Enter.

Here is a 3× zoom of the top-left corner during gameplay, where you can clearly see the individual Braille dots forming a rock, the ship, and flying wreckage.

![Close-up of the Braille dots: a rock outline, the ship and debris](screenshots/tui-braille-zoom.png)

## Flying Around with Phantom Type Parameters

![Terminal gameplay in wave 2: split rocks, ship debris and rocks wrapping across the edges](screenshots/tui-play.png)

As you fly around, the ship rotates smoothly, wraps from one edge of the screen to the other, and stays properly scaled when you resize the window. All of this math is protected at compile time by **phantom type parameters**. Every 2D point is a `Vec2<U>` tagged with a coordinate space so different spaces can never be mixed up.

| Coordinate Type | What It Represents |
|---|---|
| `Vec2<Local>` | A corner of a shape relative to its own center, such as the tip of the ship |
| `Vec2<World>` | A position inside the 160×100 game arena |
| `Vec2<Screen>` | A final dot in the terminal or pixel in the desktop window |

![Phantom types: Vec2<Local> goes through Transform::apply to Vec2<World>, then through Viewport::to_screen to Vec2<Screen>; adding World and Screen is a compile error](diagrams/phantom.svg)

You can only convert between spaces through `Transform::apply` (Local to World) and `Viewport::to_screen` (World to Screen). Accidentally adding a world position to a screen position will not compile, which is verified by a `compile_fail` test.

```rust
let a: Vec2<World> = Vec2::new(1.0, 2.0);
let b: Vec2<Screen> = Vec2::new(3.0, 4.0);
let c = a + b; // Compile error because World and Screen cannot be mixed
```

See [math/vec2.rs](../vectroids-core/src/math/vec2.rs) and [math/space.rs](../vectroids-core/src/math/space.rs).

## Controls and File Parsing with `TryFrom`

Every key you press (arrows, WASD, Space, Shift, H, P, and so on) is converted into a game `Action` using `Action::try_from(Key)` in [keys.rs](../vectroids-tui/src/keys.rs). Any key that is not bound simply returns an `UnboundKey` error and is ignored. The game also uses `TryFrom` to parse the settings file (`Config`), the high-score file (`HighScores`), difficulty levels (`Difficulty`), and asteroid sizes (`AsteroidSize`).

## Collisions and Explosions with Higher-Order Functions and Closures

Shooting a rock in wave 2 or later splits it into smaller pieces and bursts into dust and sparks, while crashing into a rock shatters your ship into tumbling wireframe edges.

![One physics step: GameState::step runs the SYSTEMS list of functions in order (move, collide, effects, game flow) and the result is drawn by draw_list](diagrams/step.svg)

- **Higher-order functions** power the game loop and hit detection. Each physics step runs through a `SYSTEMS` list of stage functions in [game/mod.rs](../vectroids-core/src/game/mod.rs), and `for_each_collision` in [collision.rs](../vectroids-core/src/collision.rs) finds every touching pair and runs the hit handler you pass to it.
- **Closures** create and clean up visual effects. Emitter functions in [particles.rs](../vectroids-core/src/particles.rs) return closures that spawn sparks, dust, and debris. Every step, `retain_mut` closures in [game/world.rs](../vectroids-core/src/game/world.rs) update bullets and particles and remove expired ones so nothing leaks memory. Ratatui's `Canvas::paint` in [draw.rs](../vectroids-tui/src/draw.rs) also renders through a closure.

## Game Over and High Scores

| Entering Arcade Initials | Top-10 High-Score Table |
|---|---|
| ![Terminal: new high score, entering initials](screenshots/tui-initials.png) | ![Terminal: high-score table](screenshots/tui-scores.png) |

The terminal version uses classic three-letter arcade initials. Both the terminal and desktop games save to the same `scores.txt` file, so scores from either version show up together.

## Custom Error Handling

![Terminal title screen with the warning: config: "difficulty" got "7", which is not a valid value](screenshots/tui-config-warning.png)

In the screenshot above, `vectroids.cfg` contained an invalid line (`difficulty = 7`). Instead of crashing, the game displays a clear yellow warning on the title screen and continues running with default settings. Config parsing, score loading, and key mapping all use hand-written error types (`ConfigError`, `ScoreError`, `UnboundKey`, and others) that implement `Display`, `std::error::Error`, and `From`, propagated with `?`. There are no `unwrap()` or `expect()` calls anywhere in non-test core code.

## Assignment 1 Checklist

| Requirement | Status | Where It Lives |
|---|---|---|
| Console-only game (Ratatui) | ✅ Done | [vectroids-tui/](../vectroids-tui/src/) |
| At least 2 techniques | ✅ 4 used | Covered in the sections above |
| Phantom type parameters | ✅ Done | `Vec2<Local / World / Screen>` with a `compile_fail` test |
| `TryFrom` and `TryInto` | ✅ Done | Keyboard input, config file, score file, difficulty, and rock sizes |
| Error handling | ✅ Done | Custom error types with safe fallbacks and no crashes |
| Closures and higher-order functions | ✅ Done | `for_each_collision`, particle emitters, `retain_mut`, and `SYSTEMS` |
| No game engine or physics crate | ✅ Done | Hand-written math, collision, and game loop |

---

[← Back to the README](../README.md) · [Assignment 2 (Desktop Game) →](assignment-2.md)
