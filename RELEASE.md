# Shipping a game

Two games, one process. Replace the name and the copy, and the steps are the same.

The last mile. Nothing here is code — it's the difference between "a project on
GitHub" and "a game someone can download and play".

## 1. Build the release binary

```
cargo build --release -p lamplighter
```

Output: `target\release\lamplighter.exe`. Expect roughly 40–80 MB — Bevy links a
renderer, an audio decoder and an ECS into one file. It needs no Rust, no Visual
Studio and no dependencies on the target machine.

Release builds take a few minutes longer than debug ones; that is the optimiser
doing its job. After this, the game should hold a steady 60 fps.

## 2. Package it

Make a folder called `lamplighter-windows`, and put in it:

- `lamplighter.exe`
- `assets\` — **the whole folder**. The `.ogg` clips live there; without it the
  game runs silently (Bevy logs an asset error, it does not crash).
- `README.txt` — controls and the rules, in plain text, for people who won't read
  a web page.
- `LICENSE`

Then zip that folder. The zip is what you upload.

## 3. Put it on itch.io

1. Create a project at itch.io → **Create new project**.
2. Title `LAMPLIGHTER`, and this one-liner as the short description:
   *"A roguelike where light is a currency you spend to buy ground."*
3. **Kind of project**: Executable.
4. Upload the zip. Tick **"This file will be played in the browser"** OFF — this
   is a native build.
5. Mark it as Windows. Price: free, with a donation button if you like.
6. Cover image: 630×500. A screenshot of a lit room with shadows at the edge is
   enough — you have no art budget and the palette carries it.
7. Screenshots: the title screen, a lit cellar, and one with three lamps and a
   brute beside them.

## 4. The GIF

Six seconds, under 5 MB, and it decides whether anyone downloads:

1. Win+G (Xbox Game Bar) or OBS, record at 900×620 — the game's native size.
2. Record one run: step, plant a lamp, watch a shadow refuse to cross the light.
3. Trim to the moment the lamp goes down and the shadow turns away. That's the
   hook; nothing else in the game sells it as fast.
4. Convert to GIF with any online tool or `ffmpeg -i clip.mp4 -vf fps=15,scale=720:-1 out.gif`.

## 5. Before you publish — the honest checklist

- [ ] `cargo build --release` succeeds
- [ ] The exe runs on a machine that has never had Rust installed
- [ ] Sound plays (assets folder shipped)
- [ ] Escape pauses, R restarts, the title screen appears first
- [ ] Closing and reopening remembers your deepest depth
- [ ] You played three full runs and nothing crashed

## 6. What reviewers will say

Be ready for it, because it's true and it's fine:

- *"Windows protected your PC"* — the exe is unsigned. A code-signing certificate
  costs money per year. Tell people to click **More info → Run anyway**.
- *"It's very simple."* — it is. A 45×31 grid, three enemy types, one resource.
  That's the design, not a shortfall.
- *"The art is squares."* — yes. The palette is the art direction.

Shipping something small and finished beats shipping nothing large and unfinished.
That's the whole point of this file.


---

# Shipping WANDERER

Same steps, different strings.

## Build

```
cargo build --release -p wanderer
```

Output: `target\release\wanderer.exe`.

## Package

Folder `wanderer-windows` containing:

- `wanderer.exe`
- `assets\` — the whole folder (four `.ogg` clips)
- `README.txt`, `LICENSE`

Zip that folder.

## itch.io

- **Kind**: Executable, Windows, browser-play OFF.
- Short description: *"Five shards, one city, 150 seconds, and police who don't like your driving."*
- Cover: 630×500 — a shot from behind the car with the minimap in the corner reads best.
- Screenshots: the title card, a police chase with `**` wanted, and a shard pickup.

## The GIF

Six seconds: drive fast enough to spawn a patrol, then the siren and the chase.
The hook is *"I got a wanted level by speeding"* — that's the clip.

## Checklist

- [ ] `cargo build --release` succeeds
- [ ] Title card appears; SPACE starts
- [ ] ESC pauses; the world stops
- [ ] The minimap tracks you, the shards and the patrols
- [ ] Being busted costs 15 seconds — check the clock actually drops
- [ ] Each restart gives different shard positions
- [ ] Sound plays, M mutes
