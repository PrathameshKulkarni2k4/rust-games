# The character model

**Shipped:** `wanderer/assets/models/character.glb` is `rally_driver_man_01` from
`kayquer/low-poly-characters-rigged-animated` — CC0, no credit required.

| | |
|---|---|
| Clips | 10, Portuguese: `parado` idle, `andar` walk, `correr` run, `pular` jump, plus wave, point, celebrate, push, sit, cheer |
| Rig | 19 joints, one skinned mesh |
| Texture | embedded, 256x512 |
| Size | 373 KB |
| Height | 1.821 m, origin at the feet, facing +Z |

To swap in another character, drop a rigged humanoid `.glb` at
`wanderer/assets/models/character.glb` and run:

```powershell
cargo run -p wanderer --features gltf-model
```

**Clips are found by name, not index.** Any pack whose animations are called
idle/walk/run/jump works, and so does one using Portuguese names
(parado/andar/correr/pular). No conversion, no Blender, no merge step — most
free packs ship one GLB with every clip already inside.

## Where to get one (all CC0, commercial use, no credit needed)

| Source | What you get |
|---|---|
| `kayquer/low-poly-characters-rigged-animated` | 55 characters, one skinned mesh each, 10 looping clips including idle, walk, run **and jump**; 231-378 KB per file; metres, origin at the feet, facing +Z |
| `Vuena/free-low-poly-characters-cc0` | 8 characters on a Mixamo-compatible 22-bone rig, 10 clips each (idle, walk, run, jump, fall) |
| Quaternius, Kenney, Gobkit, 3D Valley | hundreds more, all CC0 |

What to check before using one:

- **Rigged humanoid**, glTF/GLB (not FBX) — FBX needs converting first
- **Animations inside the GLB**, not a separate file
- **Metres, Y up, origin at the feet, facing +Z** — this file assumes all four
- Roughly 1.8 m tall; there is no auto-scaling yet

## What is wired up

| State | Trigger |
|---|---|
| Idle | standing still |
| Walk | above 0.3 m/s, playback scaled by speed |
| Run | above 2.6 m/s, playback scaled by speed |
| Jump | airborne, uses a real jump clip when the pack has one |
| Run-jump | airborne while moving fast |

## Still missing

- **Blending** — switching clips is a hard cut, not a cross-fade
- **Auto-scale** — a model that is not ~1.8 m will be the wrong size
- **Foot placement** — the clip decides where the feet are; there is no IK
