# Architecture and standards audit

Where `wanderer` stands against the usual 3D game development checklist. Written
down so the gaps are visible instead of implied.

## Code architecture

| Standard | Us | Notes |
|---|---|---|
| Modular architecture | **Yes** | One module per domain, each with its own plugin |
| Component-based design | **Yes** | Bevy ECS; `Player`, `Car`, `Cop`, `Shard`, `Obstacle` are pure data |
| Separate gameplay / UI / physics / rendering | **Yes** | `GameSet` orders them: Input → Ai → Rules → Movement → Physics → Camera → Ui |
| Consistent naming | **Yes** | snake_case functions, PascalCase types, `Plugin` suffix |
| Reusable components | **Yes** | One unit-cube mesh and shared materials, scaled per entity |
| Data-driven configuration | **Partial** | All tuning is in `config.rs`, but it's compile-time constants. A config file would let you tune without rebuilding |
| Version control | **Yes** | Git, small binary assets, no LFS needed |
| Documented systems | **Partial** | Every module has a header comment; this file covers the rest |

**Patterns in use:** State machine (`RunState`: Title/Playing/Paused/Won/Lost),
Observer-ish messaging (shared resources rather than events — fine at this size),
Object pooling (skid quads), Factory (city generation).

## Graphics

| Standard | Us | Notes |
|---|---|---|
| PBR materials | **Partial** | `StandardMaterial` with metallic/roughness, but no textures, so no normal or roughness maps |
| Physically plausible lighting | **Partial** | One sun + fill + point lights, no GI or AO |
| Normal / roughness maps | **No** | Nothing to map them onto — every surface is a primitive |
| LOD | **No** | Not needed at this object count |
| Occlusion culling | **Engine** | Bevy frustum-culls; no occlusion pass |
| Consistent art direction | **Yes** | Deliberately flat-shaded, limited palette, no textures |
| Optimised polygon count | **Yes** | A cube is 12 triangles |

The honest summary: this is a **stylised** look, not a PBR one. Getting to PBR
means glTF assets with texture sets, which is an art pipeline, not code.

## Performance

Target: 60 fps on PC = **16.67 ms per frame**. The HUD now prints frame time and
grades it (`ok` / `heavy` / `over budget`).

| Standard | Us |
|---|---|
| Measure before optimising | **Yes** — `perf.rs` tracks smoothed fps and ms |
| GPU instancing | **Engine** — shared meshes and materials let Bevy batch |
| Minimise draw calls | **Yes** — one cube mesh, six materials |
| Object pooling | **Yes** — skid quads are a fixed pool, no per-frame spawn |
| Avoid unnecessary physics | **Yes** — AABB against 60 boxes, no rigidbody engine |
| Profile CPU/GPU separately | **No** — needs external tooling (RenderDoc, Tracy) |
| Stream large environments | **N/A** — the city is generated in one pass |

## Physics

| Standard | Us | Notes |
|---|---|---|
| Fixed timestep | **No** | Everything runs on variable `Update`. At high frame rates the collision push-out is stable, but a 30 fps drop changes behaviour |
| Collision layers / masks | **No** | One layer; every body tests every building |
| Appropriate collision shapes | **Partial** | AABB only — no circles for the player, no capsules |
| Stable character controller | **Partial** | Works on flat ground; no slopes to test |
| Prevent tunnelling | **No** | A fast car can pass through a thin building at high dt |
| Raycasting for interaction | **No** | Pickup uses distance checks |

**The one I'd fix first:** fixed timestep. It is the difference between "works on
my machine" and "works the same everywhere".

## Animation

| Standard | Us |
|---|---|
| Skeletal animation | **No** — no rigged assets |
| Animation state machines | **No** |
| Blending / IK / root motion | **No** |

The player is a capsule that slides. This is the largest visible gap and it is
blocked on art, not code.

## Lifecycle

Pre-production ✅ (`docs/LAMPLIGHTER_PLAN.md` for the other game), prototype ✅,
vertical slice ✅, production 🚧, QA 🚧 (15 tests, no playtesters yet),
release ❌.

## What to do next, in order

1. **Fixed timestep physics** — the highest-value standards gap.
2. **Config file** — read tuning from `config.txt` next to the exe, so balance
   changes don't need a rebuild.
3. **Playtesters** — every standard above is guesswork until someone else plays.
4. **glTF character with animation** — blocked on art.
