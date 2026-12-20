# WANDERER — where this goes next

A plan for the next stage, written because "what do I do now" is a real question
and the answer is not "more features".

## First, your question, answered directly

> "We want good performance first and later we'll polish the UI — is that right?"

**No, that order is backwards**, and here's why:

- **Performance is already fine.** You measured it: the HUD prints frame time,
  and on your RTX 2050 it sits well inside the 16.67 ms budget. The city is ~2,000
  simple objects with shared meshes and materials. Optimising now would be work
  with no measurable payoff — the definition of premature optimisation.
- **UI polish is not the next thing either.** The HUD is plain but readable. Nobody
  has ever stopped playing a game because the font was default.

The order that actually works is:

1. **Is the loop complete and fun?** (design)
2. **Is anything measurably slow?** (profile, only if the answer to 1 is yes)
3. **Does it feel good to touch?** (juice)
4. **Does it look finished?** (UI and art)
5. **Ship, then fix what real players complain about**

Performance is step 2, and you only go there if step 1 is answered. UI polish is
step 4. Neither is first.

## Where wanderer actually stands

Honest inventory:

| Piece | State |
|---|---|
| City generation, streets, buildings, lamps, trees | done |
| Car: model, handling, wheels, engine audio | done |
| Third-person camera, collision, day/night | done |
| Police: wanted level, pathfinding, siren | done |
| Mission: 5 shards, 150 seconds, win/lose cards | done |
| Feel: shake, flash, skid marks, engine pitch | done |
| Performance measurement | done |
| Tests | 6, passing |

That list looks finished. So why does it feel like it has nowhere to go?

**Because it has no loop.** A loop is: a reason to start, tension while playing,
a consequence for failing, and a reason to press play again. Right now:

- There is **one objective** — collect five things in 150 seconds.
- **Failing costs nothing.** Time runs out, a card appears, you press R. No
  progress lost, nothing learned, no story.
- **Succeeding gives nothing.** Best time is stored and never looked at again.
- **The city is scenery.** Nothing in it reacts to you except the police.

That is a sandbox with a timer, not a game. Adding pedestrians or shaders will
not change that.

## The three ways forward

Pick one. Doing all three is how the project stalls.

### Option A — Give the run consequences (2 sessions, highest return)

Make a run into a *session* with stakes:

- **3 lives / 3 attempts** per session, tracked across runs, saved.
- **Cash per shard**, spent on nothing yet — but displayed, and it persists.
- **A score screen** at the end: shards, time, best, cash, and a rank (S/A/B/C).
- **Escalation**: each run has more patrols than the last.

Why this first: it costs almost nothing in code (we already save best time) and
it turns three disconnected runs into one thing you're trying to win. This is
what "one more go" is made of.

### Option B — Make the city a place (1–2 weeks)

Pedestrians, traffic, and a reason to avoid them. Big visible change, big cost,
and it does not fix the missing loop — it decorates it.

### Option C — Make it look real (weeks, needs art)

glTF car and character models with textures, PBR materials, bloom and fog. The
biggest visual jump available, and completely blocked on assets you don't have.

**Recommendation: A, then C's cheap half (bloom + fog), then B.**

## Milestones for v0.2

Each one has an acceptance test. If the test fails, the milestone isn't done.

**M1 — A run has stakes**
- Three attempts per session, shown in the HUD.
- Losing the last attempt ends the session with a summary screen.
- `R` starts a new session, not a new run.
- *Test:* play badly on purpose three times and confirm the session ends with a
  summary that says what you achieved.

**M2 — A score worth chasing**
- Cash per shard, rank at the end, best rank saved to disk.
- *Test:* two sessions with different results produce different ranks, and the
  better one is remembered after closing the game.

**M3 — Escalation**
- Run 1 has one patrol; run 3 has three.
- *Test:* by the third run the siren is already wailing when you get in the car.

**M4 — It glows**
- Bloom and HDR so lamps, headlights and shards read as light sources.
- *Test:* a screenshot at night where the lamps are the brightest thing on screen.

**M5 — Ship**
- Tag `v0.2.0`, release workflow builds both games, itch page live.
- *Test:* someone who has never seen the project downloads it and finishes a run
  without asking you a question.

## What to measure before optimising

Do not touch performance until one of these is true:

- the HUD shows **over budget** for more than a second at a time
- frame time spikes when police spawn or skids accumulate
- the game drops frames on a machine slower than yours

If none of those happen, performance is not your problem, and spending a session
on it is a session you didn't spend on the loop.

## The one rule

**Ship v0.2 before starting anything from Option B or C.**

A downloadable game with three runs of consequence beats an unshipped game with
pedestrians. Everything in this document is in service of that sentence.
