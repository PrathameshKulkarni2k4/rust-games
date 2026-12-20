# LAMPLIGHTER — design and build plan

A top-down roguelike for one developer, in Rust + Bevy 0.20. This document is the
plan for a game that is actually good, not a bigger version of LAST LIGHT.

---

## The pitch

> You are the lamplighter of a town that loses the sun. Each night you descend
> into the cellars with a can of oil, and every lamp you plant is a piece of the
> world the dark cannot touch.

One sentence, one image, one verb: **spend light to buy ground.**

## Why this is a level up from LAST LIGHT

| | LAST LIGHT | LAMPLIGHTER |
|---|---|---|
| Space | Infinite arena | Hand-built / generated rooms with walls and doors |
| Verb | Move and dodge | Decide where to spend light |
| Resource | Cooldown timer | Oil, shared between your hand lamp and every lamp you plant |
| Enemies | One dumb chaser | Shadows that path around light — so your lamps reshape the map |
| Failure | You got touched | You spent too much oil too early |
| Runs | Identical | Different layouts, different oil economy |

LAST LIGHT was a reflex toy. This is a game about a budget.

## Three pillars

1. **Light is currency, not a stat.** You never "have" safety. You rent it, and
   the rent is oil you'll want later.
2. **Every room is a decision, not a fight.** The interesting question is never
   "can I kill this" but "is this room worth a lamp".
3. **The dark is patient, not fast.** Shadows move slower than you. They are a
   closing shape, not a bullet. Panic is what kills you, not reflexes.

## The mechanic that carries the whole game

Shadows **cannot enter lit tiles**. They path around light the way water flows
around a stone.

That single rule turns a lamp from a "power-up" into **terrain you build**. Plant
one in a corridor and you've made a wall. Plant one in a dead end and you've
wasted oil on ground you'll never need. Line three up and you've carved a safe
route to the vault and back — but you'll need the oil to get home.

Everything else in the game exists to make that decision harder:

- Oil is one pool. Your hand lamp burns it slowly; planted lamps burn it too.
- Shadows don't attack lamps — they wait at the edge, which is worse.
- Relics are heavy: carrying one slows you, so the trip out is always the
  dangerous half.

## The loop, at four scales

**10 seconds** — step, watch the oil meter, watch the edges of your light.

**1 minute** — clear a room, find a relic, decide: plant a lamp here (costly,
permanent) or push on with the hand lamp (free, fragile).

**10 minutes** — reach the vault, take what's there, get back to the stairs
before the hand lamp dies.

**Hours** — deeper cellars unlock: faster shadows, shadows that extinguish lamps,
a floor where oil is scarce and relics are worth triple. Meta-progression is
lamp *types*, not stat inflation.

## Systems by priority

**P0 — the vertical slice (one session, today's target)**
- A map loaded from a text layout (walls, floor, stairs, a relic)
- Grid movement, one step per key press
- Hand lamp with a light radius, oil draining per step
- One shadow that BFS-paths toward you but refuses to step into lit tiles
- Win: reach the stairs with the relic. Lose: oil hits zero, or a shadow touches you

If that runs, the game exists. Everything after is content and feel.

**P1 — the actual game**
- Procedural cellars: rooms + corridors, seeded, 20x15 to 40x30
- Planted lamps: `E` to place, permanent, radius 3, consumes 15 oil
- Oil pickups, relics with weight, a score = relics × depth
- Fog of war: you only see what your light touches
- Restart with a new seed

**P2 — depth**
- Shadow types: stalker (fast, follows your last seen position), brute (slow,
  breaks lamps), swarm (many, weak to light)
- A vault floor with a guaranteed big relic
- Unlockable lamp types: wide (radius 5, short-lived), watch (reveals shadows
  through walls, no light)

**P3 — ship it**
- Menu, options, pause, a save file for unlocks
- Sound: footsteps, oil slosh, a whisper when a shadow is adjacent
- Screenshake, hitstop, particles on lamp placement
- `cargo build --release`, itch.io page, a 6-second GIF

## Technical plan (Bevy 0.20.1)

**Grid, not physics.** The whole game is a 2D array:

```rust
enum Tile { Wall, Floor, Stairs }
struct Map { width: i32, height: i32, tiles: Vec<Tile> }
```

Collision becomes an index lookup. No colliders, no `Transform` maths, no
floating point drift.

**Light lives in a resource, not in entities.** One `Vec<bool>` the same size as
the map, recomputed when the player moves:

```rust
#[derive(Resource)]
struct Light { lit: Vec<bool>, dirty: bool }
```

Recompute with a flood fill of radius N, blocked by walls. One pass per move, not
per frame. This is also what the shadows read, and what the renderer colours.

**Pathfinding on a budget.** Each shadow runs a BFS from its own tile to the
player, over tiles that are walkable **and unlit**, and caches the first step.
Recompute every 0.25s or when the player moves — not every frame. A BFS on a
40×30 grid is ~1200 tiles: nothing. This is why shadows look intelligent: they
don't chase you, they route around your lamps.

**Rendering.** One `Sprite` per visible tile, or better, `Mesh2d` rectangles in a
single batch. Recolour rather than respawn. No art assets at all — a palette does
the work: near-black floor, cold blue walls, warm amber light, white player.

**States.** `GameState::{Menu, Playing, Dead, Won}` with Bevy's `States` derive,
so each screen is a system group and cleanup is free.

**Save.** A plain text file in `%APPDATA%` — depth reached, unlocks, best score.
No serde, no JSON crate. One line per fact.

## What makes it feel good (the part beginners skip)

A good game is 30% rules and 70% feedback. Non-negotiable list:

- **Hitstop.** 60ms of frozen time when you die or a shadow is destroyed.
- **Screenshake.** 4px, 120ms, on lamp placement and on death. Small.
- **Lamp placement should feel like a gift.** A flare of radius, a sound, and the
  oil bar dropping visibly in one chunk.
- **The oil meter is the real HUD.** Big, always visible, turns red under 20%.
- **A whisper when a shadow is within 2 tiles.** Audio does tension better than
  any visual.
- **Palette discipline.** Three colours. If you add a fourth, the game looks cheap.

## Milestones

| When | Deliverable | Proof it works |
|---|---|---|
| Session 1 | P0 slice on a hand-written map | You can win and lose |
| Session 2 | Procedural cellars, seeds | Two runs feel different |
| Session 3 | Lamps, oil pickups, relics | You make a real decision |
| Session 4 | Fog, shadow types | The dark feels like a place |
| Session 5 | Juice + audio + menu | Someone else says "oh, nice" |
| Session 6 | Release build, itch.io page | A stranger plays it |

## What I would cut, on purpose

No 3D. No sprites or animation. No shaders beyond a vignette. No narrative. No
crafting. No multiplayer. No controller support. Every one of those is a week
that doesn't make the core loop better.

## Risks, honestly

- **Bevy API drift.** Pin `bevy = "0.20.1"` and don't upgrade mid-project.
- **Pathfinding that looks dumb.** If shadows get stuck on corners, add a
  tie-break: prefer the step that reduces straight-line distance to the player.
- **Audio needs a crate and asset files.** Start silent; add `bevy_audio` with two
  or three `.ogg` files once the loop is fun. Never before.
- **The plan is not the game.** If the P0 slice isn't fun with rectangles on a
  text map, no amount of content will save it. That's why it comes first.
