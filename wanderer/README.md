# WANDERER

A third-person 3D slice in Rust + Bevy 0.20, set in a generated city, with a car
you can get into and drive. Walk, jump, collect five gold shards — then press `F`
beside the blue car and the game changes shape.

No models, no textures, no animation — every object is a cuboid with a colour.
What's real here is the **camera rig**, because that's what makes a game feel
third-person rather than "a 3D scene you're floating over":

- the camera sits 8.5 units behind and 4.2 above you
- it eases toward you each frame instead of snapping (lerp, not teleport)
- it always looks slightly above your centre, so your character sits low in frame
- it never rotates with you — you turn, it trails

## Controls

| Key | Action |
|---|---|
| `WASD` / arrows | walk, or drive when in the car |
| `Space` | jump (on foot only) |
| `F` | enter / leave the car |
| `R` | reset everything |

## Run it

```
cargo run
```

Needs Rust 1.97.1+. First build compiles Bevy: 5–15 minutes.

## What's actually implemented

| System | What it does |
|---|---|
| `walk` | camera-relative-free movement, turns the body toward travel, clamps to the courtyard |
| `apply_gravity` | vertical velocity, floor at half the body height |
| `collide` | AABB push-out against every box, resolved on the shallowest axis |
| `collect_shards` | distance check, hides the shard, counts progress |
| `drive` | throttle, engine braking, steering that scales with speed |
| `enter_or_leave_car` | `F` within 3.5 units, hides the body, seats you in |
| `follow_camera` | the rig described above, pulled back to 12.5 units when driving |
| `spin_shards` | shards rotate so they read as pickups, not scenery |
| `seat_player_in_car` | keeps the hidden body with the car, so you collect shards while driving |

## The city

`setup` builds it from a fixed seed (`SEED`), so it's the same place every run.
Change the seed and you get a different city.

- a 5×5 grid of pavement blocks, 22 units square, with 9-unit roads between them
- 60 buildings, 7–30 units tall, in three materials
- every building is an `Obstacle`, so both the body and the car collide with it
- one unit cube mesh, scaled per entity — 100+ objects, one mesh

The generator is a one-line LCG, so there's still no `rand` crate.

## What's missing (be honest about this)

This is a **skeleton**, not a game. What it does not have:

- **Character models and animation** — the single biggest gap. A third-person
  game is mostly watching a character move; a box can't sell that. A rigged glTF
  model plus Bevy's animation player is the next real step, and it needs art.
- **Terrain** — one flat plane. Real games need height, slopes, stairs.
- **Physics** — hand-rolled AABB only. No slopes, no ramps, no ragdolls. `avian3d`
  or `rapier3d` is the drop-in answer.
- **Camera collision** — the camera will clip through boxes.
- **Sound, UI beyond a text line, save files.**

## Honest scale

A Horizon-scale game is a studio, years, and a few hundred people. A *finished*
small 3D game by one developer is realistically 2–4 months from here, and most of
that is art and animation, not code.

The useful thing this slice proves: the camera, the lighting and the movement
already feel like a 3D game with zero assets. Everything above it is content.
