# LAMPLIGHTER

A top-down roguelike in Rust + Bevy 0.20, where **light is a currency you spend to
buy ground**.

You are the lamplighter of a town that loses the sun. Your hand lamp burns oil
with every step, and its light shrinks as the oil runs down — from a radius of 3
tiles, to 2, to 1, to nothing. Shadows cannot stand in light, so they route around
it. When every route is lit, they push through and burn for it.

Take the relic. Reach the stairs. Keep your oil.

## Status: P0 vertical slice

Playable end to end on a hand-written cellar. Win, lose, restart all work. This
exists to answer one question: **is the core loop fun before any content is
added?** If it isn't, no amount of levels or art would save it.

Working now:

- Grid movement, one step per key press
- Hand lamp: oil drains per step, light radius shrinks at 40 and 20 oil
- Light blocked by walls (Bresenham line of sight)
- A shadow that breadth-first searches around lit tiles, and falls back to
  pushing through light when it has no other route
- Relic pickup, sealed stairs, oil pickups, death by oil or by shadow
- Restart with `R`

Not built yet: procedural cellars, planted lamps, fog of war, multiple shadow
types, sound, menus. See `docs/LAMPLIGHTER_PLAN.md` in the repo root.

## Controls

| Key | Action |
|---|---|
| `WASD` / arrows | step one tile |
| `R` | restart |

## Run it

```
cargo run
```

Needs Rust 1.97.1 or newer.

## How the code is laid out

Everything is in `src/main.rs` (~610 lines) on purpose: one file you can read in
a sitting, no module indirection until it actually hurts.

| Part | What it does |
|---|---|
| `MAP_ROWS` | The cellar as ASCII. `#` wall, `.` floor, `S` start, `E` stairs, `r` relic, `o` oil, `x` shadow spawn |
| `Map` | Grid + a parallel `lit: Vec<bool>` recomputed on every move |
| `line_of_sight` | Integer Bresenham; walls block light |
| `recompute_light` | Disc of light around the player, one pass per move — not per frame |
| `shadow_next` | BFS from the shadow over walkable, unlit tiles; returns the first step |
| `greedy_step` | Fallback when the light has sealed every route |
| `Run` | Player tile, shadow tile, oil, relic, phase, message |
| `refresh_tiles` | Recolours tile entities by swapping materials — never respawns them |

### Three decisions worth copying

1. **The map is data, not entities.** Collision is an index lookup into a `Vec`,
   so there is no physics, no float drift, no collider tuning.
2. **Light is a resource, not a light source.** A `Vec<bool>` the size of the map.
   The renderer reads it, the shadow AI reads it, the HUD reads it. One source of
   truth, recomputed once per move.
3. **Shadows re-plan on a timer, not every frame.** 0.34s between steps. A BFS on
   a 25×17 grid is ~425 tiles — free — and the delay is what makes them feel like
   they are thinking rather than tracking you.

## Tuning

At the top of `src/main.rs`:

| Constant | Effect |
|---|---|
| `START_OIL` | how long you can explore; 70 is tight |
| `SHADOW_INTERVAL` | 0.34s between steps; lower is crueller |
| `SHADOW_HP` | how many turns it survives in light before burning away |
| `radius_for` | the oil thresholds where your light shrinks |

## Next

The plan's P1: procedural cellars, planted lamps (permanent light you pay for),
relic weight, fog of war, seeded runs. That is the step where this stops being a
slice and becomes a game.
