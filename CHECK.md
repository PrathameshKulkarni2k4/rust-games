# Before you push

CI caught a broken crate that a local build had missed. This is the command that
would have caught it in fifteen seconds:

```
cargo test --workspace
```

Run it before every push. It compiles both games *and* runs the 15 tests, and it
is the same thing `ci.yml` runs — so if it passes here, it passes there.

Two faster options while you are still writing code:

```
cargo check --workspace      # types only, no codegen, ~3x faster than build
cargo test -p lamplighter    # one crate
```

## The query audit

```
python3 scripts/query_audit.py
```

Bevy validates queries at runtime, so two queries over one component with no
filter separating them compiles and then panics at startup with B0001. This has
caught three of those. It exits non-zero, so CI can run it too.

## Why CI felt slow

Every push triggered two full builds — Linux and Windows — and each compiled
Bevy from scratch the first time. With `Swatinem/rust-cache` in place the second
run onwards reuses the dependency cache, and `concurrency: cancel-in-progress`
now means a new push kills the run still going instead of queueing behind it.

## Cancelling a stuck run

The GitHub App this repo was set up with cannot write to Actions, so runs have to
be cancelled by hand: repo → **Actions** → pick the run → **Cancel workflow**.
