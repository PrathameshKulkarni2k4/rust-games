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

## Why this repo exists

Small games, finished, shipped. Not a tutorial collection and not a framework —
each folder is a game that either runs today or is being built toward running
today.
