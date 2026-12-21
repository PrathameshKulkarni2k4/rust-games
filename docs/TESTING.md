# Testing

The point of this file is that **the game does not break again**. Every bug that
reached a player during development has a test named after it, so the same
mistake cannot come back quietly.

Run everything:

```powershell
cargo test --workspace
python3 scripts/query_audit.py
```

## The four layers

### 1. Unit tests — pure maths

Anything that can be a pure function is one, and is tested directly. No App, no
GPU, milliseconds to run.

| What | Where | Why it matters |
|---|---|---|
| IK round trip | `character.rs` | the foot lands where it was asked, or the legs skate |
| Pelvis height vs stride | `character.rs` | asking for a foot the leg cannot reach breaks the pose |
| Foot path plants and lifts | `character.rs` | the stance foot must be on the ground |
| Blend weights sum to one | `model.rs` | a total above one over-rotates, below one collapses to rest |
| Playback rates stay in phase | `model.rs` | otherwise the legs scissor |
| Arm length floor | `camera.rs` | the camera must never sit inside the character |

### 2. Property tests — invariants over a range

Rather than one expected value, these sweep a range and assert an invariant holds
everywhere. Cheap to write, and they catch the boundary cases a hand-written
example misses.

- Weights sum to 1.0 at **every speed from 0 to 8 m/s**
- The pelvis stays within reach at **every stride from 0 to 0.4 m**
- The foot never dips below ground at **every point in the cycle**
- Two blended clips never drift more than 0.05 cycles/s apart

### 3. Integration tests — a real App, real systems

`player.rs` builds a minimal `App` with `TimePlugin`, inserts the input resources,
and runs the actual `FixedUpdate` schedule. No rendering, no window.

| Test | What it proves |
|---|---|
| `movement_accelerates_instead_of_snapping` | one tick reaches under half walk speed; 40 ticks settle at walk speed |
| `releasing_a_key_slows_to_a_stop` | the body coasts to under 0.05 m/s |
| `standing_still_reports_no_speed` | no phantom movement from gravity jitter |
| `previous_position_is_recorded_each_tick` | rendering can interpolate |

### 4. Regression tests — one per bug that reached you

These exist because each of these actually happened. The comment above each one
names the symptom.

| Bug | Symptom you saw | Test |
|---|---|---|
| Hip height measured to the ground | permanent squat | `hip_height_accounts_for_the_ankle` |
| Foot centred on the ankle | feet 6 cm into the road | `ankle_sits_above_the_sole` |
| Clips at different cycle rates | legs scissoring | `blended_clips_stay_in_phase` |
| 0.6 playback floor | frantic legs at walking pace | `slow_walking_plays_slowly` |
| Fidget weights zeroed in place | walk and run stuck at zero | `weights_are_restored_after_a_fidget` |
| Camera arm to 0.9 m | camera inside the head, shivering | `arm_never_shorter_than_the_minimum` |
| Rate-based arm smoothing | camera whipping past buildings | `arm_smoothing_is_a_time_constant` |
| Velocity kept on car exit | sliding out of the car | `velocity_is_cleared_when_leaving_the_car` |
| 3D gait speed | never going idle | `standing_still_reports_no_speed` |

## The fifth layer: the query audit

```powershell
python3 scripts/query_audit.py
```

Bevy validates queries at **runtime**, so two queries over one component with no
filter separating them compiles fine and panics at startup. This has happened
four times. The audit catches it before the compiler is even asked, and CI runs
it before the tests.

## What is not tested, honestly

- **Rendering.** Nothing checks what the screen looks like. Every visual bug so
  far — the squat, the floating hands, the camera inside the car — was found by
  you, not by a test.
- **Animation appearance.** The tests check weights and rates, not whether the
  walk *looks* like a walk.
- **Asset contents.** If `character.glb` is replaced with a model whose clips are
  named differently, the loader silently falls back. A test asserts the path
  exists, not that the clips are right.
- **Performance.** No budget assertions.
