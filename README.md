# rust-games

Rust game experiments — Bevy, no asset pipelines, everything a rectangle until it
earns something better.

| Project | What it is | Status |
|---|---|---|
| [`lamplighter/`](lamplighter) | Top-down roguelike where light is currency you spend to buy ground | P0 vertical slice — playable |
| [`wanderer/`](wanderer) | Third-person 3D slice: follow camera, jump, collision, pickups | Playable skeleton, no art |
| [`docs/LAMPLIGHTER_PLAN.md`](docs/LAMPLIGHTER_PLAN.md) | The full design and build plan for LAMPLIGHTER | Living document |

## Running anything in here

```
cd lamplighter   # or: cd wanderer
cargo run
```

Requires Rust 1.97.1+ (Bevy 0.20's minimum). First build compiles Bevy from
scratch: 5–15 minutes and a few GB of disk. After that, seconds.

## How each game is laid out

Every game is a small crate with the same shape — one file per job, not one file
for everything:

```
wanderer/src/          lamplighter/src/
  main.rs    app wiring   main.rs    app wiring
  config.rs  numbers      config.rs  numbers
  world.rs   the city     map.rs     the cellar + light + pathfinding
  player.rs  walking      game.rs    the run: oil, lamps, relic
  car.rs     driving      render.rs  tiles, sprites, fog
  camera.rs  the rig      ui.rs      the HUD
  police.rs  wanted level
  physics.rs collision
  ui.rs      HUD + mission
```

`config.rs` is where tuning lives in both — change a number, rerun, feel it.
Nothing else in the codebase needs to know.

### Plugins, not a pile of systems

Each module owns its own registration. `car.rs` exposes a `CarPlugin` that adds
the car's systems; `police.rs` exposes a `PolicePlugin`; and `main.rs` does
nothing but wire them together:

```rust
.add_plugins((WorldPlugin, PlayerPlugin, CarPlugin, CameraPlugin,
              PolicePlugin, PhysicsPlugin, UiPlugin))
```

Ordering lives in exactly one place — a `GameSet` enum in `shared.rs`, chained
once in `main.rs`. Plugins drop their systems into `GameSet::Movement`,
`GameSet::Ai`, `GameSet::Ui` and so on, so no module has to know what runs before
it. Adding a feature is: new file, new plugin, one line in `main.rs`.

## Why this repo exists

Small games, finished, shipped. Not a tutorial collection and not a framework —
each folder is a game that either runs today or is being built toward running
today.
