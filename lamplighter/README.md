# LAMPLIGHTER

A top-down roguelike in Rust + Bevy 0.20, where **light is a currency you spend to
buy ground**.

You are the lamplighter of a town that loses the sun. Each night you descend into
a cellar you have never seen, with a can of oil. Every step burns oil. The hand
lamp shrinks as it empties — radius 3, then 2, then 1, then nothing. Shadows
cannot stand in light, so they route around it, and they burn if they push
through.

## Status: P1

The P0 slice proved the loop. P1 makes it a game:

- **Procedural cellars** — 9 rooms joined by corridors, from a seed. `R` descends
  somewhere new, so every run is a different place.
- **Planted lamps** — press `E` to leave a permanent lamp on your tile. It costs
  20 oil and lights a 3-tile radius forever. Shadows path around it. This is the
  mechanic the whole design rests on: a lamp is terrain you paid for.
- **Fog of war** — you only see what your light touches. What you've seen stays
  dimly visible; what you haven't is black.
- **Relic weight** — once you pick it up, every step costs 2 oil instead of 1.
  The trip out is always the dangerous half.
- **Oil jars** — three in the cellar, +25 each, and they're finite.
- **A vault every third cellar** — one cache worth 60 oil, deeper than the rest.
  The HUD says `(vault here)` when you're on a vault floor.
- **Two lamp kinds** — small and cheap, or wide and expensive. A wide lamp is
  what you plant when a brute is already in the room.
- **Seeded runs** — the seed is shown in the HUD; `R` advances it.

- **Three kinds of shadow**, cycling with depth — and each one changes how you
  play:

  | Kind | Behaviour | How you answer it |
  |---|---|---|
  | Stalker | one step per turn, 3 turns of light to burn out | lamps are walls |
  | Brute | half speed, 6 turns of light, **smashes any lamp it stands next to** | don't rely on one lamp |
  | Swarm | one touch of light destroys it, moves every turn | light is a weapon |

- **Depth** — escape with the relic and the next cellar is deeper: a different
  kind of shadow, and 5 less starting oil each level (floor 55). Die and you keep
  your depth; you only lose the run.

Still missing: a vault floor, unlockable lamp types, menus, a save file for
depth. See `docs/LAMPLIGHTER_PLAN.md`.

## Sound

Five generated OGG clips in `assets/sounds/`: a footstep tick, a warm bell when
you plant a lamp, a liquid blip for oil, a low fall for death, and an arpeggio
when you escape. The step is 50 ms — short enough to fire on every move without
becoming noise.

## Controls

| Key | Action |
|---|---|
| `SPACE` / `ENTER` | start from the title screen |
| `WASD` / arrows | step one tile |
| `E` | plant a lamp here — 20 oil, radius 3 |
| `Q` | plant a **wide** lamp — 35 oil, radius 5 |
| `ESC` / `P` | pause and resume |
| `R` | descend again after a run ends |

## Progress that survives

Deepest cellar cleared and total escapes are written to
`%APPDATA%\lamplighter\progress.txt` — two lines, no database. If the file is
missing or corrupt you start from zero, which is the right failure for a score.

## Shipping it

`RELEASE.md` in the repo root has the full last mile: release build, what to put
in the zip, the itch.io settings, how to record the six-second GIF, and the
honest checklist to run before publishing.

## Run it

```
cargo run -p lamplighter
```

From the repo root. Needs Rust 1.97.1+.

## The rules, in one place

1. Take the relic, then reach the stairs. The stairs are sealed until you have it.
2. Every step costs 1 oil — 2 once you're carrying the relic.
3. Oil is also your light: above 40 you see 3 tiles, above 20 you see 2, else 1.
4. At 0 oil, the lamp dies and the run ends.
5. Shadows cannot enter lit tiles. If every route is lit, they push through and
   take the burn; three turns of that and they re-form far away.
6. If a shadow reaches your tile, the run ends.
7. Lamps are permanent light you buy. They also eat the oil you need to escape.

## How the code works

| Part | What it does |
|---|---|
| `build(seed)` | Carves 9 rooms, joins them with L-corridors, places relic/stairs/shadow/jars |
| `Rng` | A one-line LCG — deterministic, no `rand` crate |
| `line_of_sight` | Integer Bresenham; walls block light |
| `recompute_light` | Union of the hand lamp and every planted lamp; also fills the `seen` grid |
| `shadow_next` | BFS over walkable, unlit tiles; returns the first step |
| `greedy_step` | Fallback when light has sealed every route |
| `refresh_tiles` | Recolours one entity per tile — unseen, dim, lit, lamp, stairs |
| `restart` | New seed, new map, same entities reused |

### The two decisions that matter

**Light is a resource, not an entity.** A `Vec<bool>` the size of the map, rebuilt
once per move. The renderer reads it, the shadow AI reads it, the fog reads it.

**The map is data, not entities.** Movement is an index lookup. No physics, no
colliders, no float drift — a grid game should be a grid.

## Tests

```
cargo test -p lamplighter
```

Three checks that matter more than any of the code:

- **every cellar is solvable** — twelve consecutive seeds, relic and stairs both
  reachable from the start
- **every shadow starts on floor**, and never on the player
- **a wall blocks sight** — a hand-built 3x3 map, one wall, two assertions

## Balance notes

Every generated cellar was checked before shipping: the relic and stairs are
reachable from the start, and the shortest route costs between 37 and 81 oil
against a starting 80 plus up to 75 from jars. Tight, sometimes requiring a jar —
which is the intended pressure, but it means a run can be lost to greed rather
than to a mistake. If that feels unfair, raise `START_OIL`.
