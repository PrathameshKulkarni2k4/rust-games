# The character model

`wanderer/assets/models/character.glb` — a rigged Mixamo character with three
animations: **Idle**, **Walk**, **Run**.

Built from the three FBX files provided (`Idle.fbx`, `Female_Start_Walking.fbx`,
`Treadmill_Running.fbx`) with:

1. `FBX2glTF` v0.9.7 → one `.glb` per animation.
2. A merge script that copies each animation's accessor data into the Idle file
   and remaps channels **by bone name**, not index.

Result, verified by reloading the file:

| | |
|---|---|
| Nodes | 68 (65 joints) |
| Meshes | 1 (`Beta_Surface`) |
| Height | 1.809 m — already in metres, no scaling needed |
| Animations | Idle 16.6 s, Walk 1.8 s, Run 7.8 s |
| Channels | 53 each |

The second mesh Mixamo ships, `Beta_Joints`, is the skeleton's joint display. FBX
visibility does not survive conversion, so it was unhooked — otherwise it renders
as a pile of spheres around the character.

## Running it

```powershell
cargo run -p wanderer --features gltf-model
```

The model replaces the primitive figure and switches between idle, walk and run
from measured speed. Without the feature, the primitive figure is used and
nothing else changes.

## Still missing

| | |
|---|---|
| Blending between clips | it hard-cuts at 0.25 and 2.6 m/s |
| Clip speed matched to movement | the walk clip plays at its own rate |
| **The Walk clip is a transition** | `Female_Start_Walking` is a *start* animation, so it does not loop cleanly. Download a plain looping `Walking` clip from Mixamo to fix it. |
| Foot contact | the model's feet are not placed by the IK; the clip does that |
