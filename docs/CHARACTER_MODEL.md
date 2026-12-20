# Putting a real character in Wanderer

The primitive figure in `character.rs` is code: 20 shapes on a procedural rig. It
can look clean and stylised, but it will never look like a hand-sculpted character,
because a sculpted character is an **art asset**, not something a renderer can
generate.

This is the path to a real one. It is a switch, not a rewrite: movement, collision,
the camera and the police all only ever knew about the invisible player entity, so
they do not change.

## 1. Get a rigged character

**Mixamo** (Adobe, free, commercial use allowed): <https://www.mixamo.com>

- Pick a character from the library.
- Pick an animation — `Idle` first.
- **Download** → Format **FBX Binary (.fbx)**, Skin **With Skin**, 30 fps.

You need three animations, downloaded one at a time: **Idle**, **Walking**, **Running**.

## 2. Merge them into one glTF

Mixamo gives you one file per animation. A game wants one file with all three.

In **Blender** (free):

1. `File > Import > FBX` — the character, with skin.
2. `File > Import > FBX` — the walk. In the importer, leave "Automatic Bone
   Orientation" on. Rename the imported action to `Walk` in the Action Editor.
3. Repeat for the run, naming it `Run`.
4. Select only the character's armature and mesh.
5. `File > Export > glTF 2.0 (.glb)` — tick **Animation**, and under
   `Animation > Animation Mode` choose **Actions** so all three are exported.
6. Save it as `character.glb`.

**Order matters**: the game plays **animation 0**, so export with `Idle` first.
In Blender that is the order the actions appear in the NLA / the export list.

## 3. Drop it in

```
wanderer/assets/models/character.glb
```

## 4. Run it

```powershell
cargo run -p wanderer --features gltf-model
```

With the feature on and the file present, the glTF character replaces the primitive
figure. Without the feature, or without the file, nothing changes.

## What it does and does not do yet

| | |
|---|---|
| Follows the player, turns with them | yes |
| Plays animation 0 on a loop | yes |
| Blends idle → walk → run by speed | **not yet** — needs one more session |
| Fits a model not 1.8 m tall | **not yet** — scale is 1:1, metres |

## Why it is behind a feature flag

The glTF path uses Bevy 0.20's newer scene API (`WorldAssetRoot` plus a
`WorldInstanceReady` observer) and its animation graph. That code cannot be
compile-checked where this was written, so it is off by default: the normal build
never depends on it. If it fails to compile, the game still builds and runs, and
only `--features gltf-model` is affected.
