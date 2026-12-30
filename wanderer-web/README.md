# Wanderer in the browser

The same game, compiled to WebAssembly and served as a static page. Nothing here
is a second implementation — `index.html` loads the `wanderer` crate built for
`wasm32-unknown-unknown`.

## Build

Needs, once:

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
```

Then, from this folder:

```powershell
.\build.ps1          # PowerShell
./build.sh           # bash
```

That runs `cargo build -p wanderer --profile wasm-release --target
wasm32-unknown-unknown --features gltf-model`, turns the `.wasm` into JS glue
with `wasm-bindgen`, and copies `wanderer/assets` next to the page.

## Run

```powershell
python serve.py
```

Then open <http://localhost:8000>.

`serve.py` exists because a plain `python -m http.server` tends to serve `.wasm`
as `application/octet-stream`, which stops `WebAssembly.instantiateStreaming`.

## If wasm-bindgen complains about a version

The CLI must match the `wasm-bindgen` crate Bevy resolves. The error message
prints the exact command, usually:

```powershell
cargo install -f wasm-bindgen-cli --version 0.2.x
```

## What is different in the browser

- **The record is not saved.** There is no filesystem; `save.rs` returns a
  default record on wasm32. The game runs, it just forgets your best rank.
- **Audio starts after a click.** Browsers block audio until the user interacts
  with the page, so the first sound is on the first key press.
- **The first load is heavy.** Bevy's wasm plus the assets is tens of megabytes;
  the page shows "Loading Wanderer…" until it is done.
- **WebGL2, not WebGPU.** Bevy's default wasm renderer is WebGL2, so the frame
  rate will be well below the native build's.

## Files

| File | What it is |
| --- | --- |
| `index.html` | the page: a loading line, then the Bevy canvas |
| `build.ps1` / `build.sh` | build + wasm-bindgen + copy assets |
| `serve.py` | local static server with the right MIME types |
| `pkg/` | build output (gitignored) |
| `assets/` | a copy of `wanderer/assets` (gitignored) |
