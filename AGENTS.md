# Repository Guidelines

These guidelines apply to human contributors and coding agents alike.

## Project Structure

OpenV2K is a Rust reimplementation of V2000. It is built from reverse
engineering of the original executable and data. The Cargo workspace lives at
the repository root, with these crates under `crates/`:

- `v2k-core`: error types.
- `v2k-formats`: OVL and section parsers.
- `v2k-extract`: bulk asset exporter.
- `v2k-game`: frontend, launcher and gameplay; the default member.
- `v2k-render`: SDL/OpenGL backends.
- `v2k-viewer`: asset workbench.
- `v2k-inspect`: read-only probes for the retail executable.
- `v2k-test-support` and `v2k-test-macros`: optional private-corpus testing.

Integration tests live in each crate's `tests/` directory. Reverse-engineering
writeups live in `docs/re/`. Only exported OpenV2K branding (the launcher atlas
and icons) is tracked; its Blender sources are kept outside this repository.

Original game data is never committed. Optional retail test data goes in the
ignored `retail/` directory (`PRELOAD.DAT` and `Overlay/`), or in the directory
named by `V2K_RETAIL_DIR`. Relative overrides resolve from the repository root.
Demo comparison data goes in `demo/` or `V2K_DEMO_DIR`.

## Build, Test, and Development Commands

Run everything from the repository root. Use `--release` for `cargo build` and
`cargo run` unless you are debugging a build-configuration-specific problem.

```sh
cargo build --release        # optimized build
cargo check                  # fast type check
cargo test --workspace       # complete workspace
cargo test -p v2k-formats    # parser-focused tests
cargo test -p v2k-game       # game/menu/runtime tests
cargo test -p v2k-game --test menu_pools # focused integration suite
cargo run --release          # launcher, then intro/menu from chosen installation
cargo run --release -- --no-launcher --data-dir retail --skip-intro
cargo run --release -- --data-dir retail --level 13 # first-world overlay 13
cargo run --release -p v2k-viewer -- retail/Overlay/1X14XX.OVL --mode models -o models_out
cargo run --release -p v2k-extract -- --data-dir retail all # regenerate exports
```

Before handing off work, run `.\scripts\check.ps1` (rustfmt, the optional-corpus
policy self-test, and workspace tests). Add `-RequireRetailData` for a fidelity
handoff that must exercise the retail corpus. Add `-Clippy` to opt into lints;
some pre-existing test-expression lints are not clean yet.

### Test runs

Repeatable, unattended runs of the game itself, for reproducing a report or
checking a change; any of these flags skips the launcher:

```sh
cargo run --release -- --data-dir retail --settings .tmp/probe/settings \
  --start .tmp/probe/start.json --input-replay .tmp/probe/keys.json \
  --hidden --renderer software --fixed-step-micros 20000 --frames 600 \
  --snapshot .tmp/probe/end.png --event-log .tmp/probe/events.jsonl
```

- `--settings DIR` reads and writes only that folder's `settings.json` and
  `port-config.json`, never the registry key `HKCU\Software\V2000 Port\1.0`.
  `--hidden` and `--width`/`--height` require it. To play as a user does,
  copy their install's two files into the folder.
- `--start` takes `{"level": 13}`, optionally with a raw `"position": [x, y,
  z]` and `"heading"`, or `{"save": "Slot02"}`, a copy of a native save
  beside the state file. With a position it also takes the raw `"velocity":
  [x, y, z]` and body `"attitude": [pitch, roll]`; retail's Skip to World
  keeps the player's position, velocity and attitude. `{"network": {"host":
  true, "arena": 6}}` hosts a network game (arena 1-6, else a random one) and
  `{"network": {"join": "127.0.0.1"}}` joins the first session found there
  (blank searches the local network). A host takes a `"port"`, which a joiner
  names in its address (`"127.0.0.1:47700"`); both take a raw `"position"`
  and `"heading"` for every entry. Run each player as its
  own process with its own `--settings` folder; a `Host.txt` in the
  `--data-dir` sets the frag limit. `{"closing_scene": [x, y, z]}` plays
  the closing scene (overlay 49 in phase 3) with its camera proxy carried in
  from that raw position, as the Queen's death does from the player's.
- `--input-replay` takes `[{"frame": 10, "key": "Space", "pressed": true}]`
  with SDL key names; the key `Window Focus` gains (pressed) or loses the
  window's focus, which suspends play without touching the desktop, and `Pad
  Xbox`, `Pad PlayStation` and `Pad:South` script a controller. Frames
  count from 1, as `--frames` and `--snapshot-at FRAME:PATH` do.
- With `--fixed-step-micros` (whole milliseconds, at least 8000) frames run
  as fast as they draw, and the same arguments give the same frames and logs.
  Take pixel evidence with `--renderer software`.
- `--event-log` writes JSON lines: each frame's state, level, delta, world
  tick and process random word after the frame (`rng`, as the retail lab's
  field); the player's position, velocity, heading, attitude (pitch, roll),
  mode and health, and its mind-control lock while one runs; and the
  entities that appeared (`spawn`) or went (`dispose`).
- `--actor-log FILE` writes every live entity each frame, one JSON line a
  frame: `[id, type, x, y, z, health, detailed]`, with health and the
  detailed-update state bit null while unresolved.
- `scripts/level-sweep.ps1` plays every world this way and lists each one's
  notable log lines; `-Baseline TAG` compares with an earlier sweep.
- `--session-log [DIR]` writes `run-<time>.log` (everything printed) and
  `run-<time>.replay` (every input the game read: frame clock, keys with
  their in-frame times, mouse, controllers, focus, the intro movie's clock
  and the loading card's timer) to DIR, default `logs` beside the
  executable, with the settings (`run-<time>.settings`) and loadable saves
  (`run-<time>.saves`) it started from. Every desktop start keeps one in
  `logs/replays` (the newest ten); a crash log names it. A recording stops
  where network play begins.
- `--replay-session FILE` plays a recording again from copies of its
  settings and saves, with this run's `--hidden`, `--frames`, `--snapshot`,
  `--snapshot-at`, `--event-log`, `--actor-log`, `--session-log`,
  `--data-dir` and a non-auto `--renderer`; `--hidden` needs no `--frames`
  or `--settings` here. It ends where the recording does; `--resume` plays
  on live. Its `--event-log` matches the recorded run's line for line after
  the header (which holds each run's own command line).

Retail-backed tests use `#[v2k_test_support::retail_test]` and are reported as
**ignored** when no retail corpus is configured. Once any payload is present,
incomplete or corrupt data must fail instead of being skipped.

On `x86_64-pc-windows-gnu`, `.cargo/config.toml` selects
`scripts/windows-gnu-gcc.cmd`. That script keeps MinGW GCC's CRT and SDL2 lookup
and uses the active toolchain's bundled LLD, so MinGW GCC must stay on `PATH`.
The test profile uses `line-tables-only` debug info. With full DWARF, the game
unit harness exceeds the Windows PE 4 GiB image limit.

Enable the repository hooks once per clone with
`git config core.hooksPath .githooks`. The pre-commit hook regenerates the
progress numbers in `README.md` and `docs/progress/`; never edit those by hand.
When a retail function is implemented, approximated, documented or deliberately
not needed, record it in `docs/progress/status.csv`. Cite retail functions by
their start address (`FUN_0042D030`), so the progress count stays meaningful;
write demo-executable addresses as `DEMO_0040C6C0`, which the count skips.

## Coding Style & Naming Conventions

Follow standard `rustfmt` formatting:

- four-space indentation;
- `snake_case` functions and modules;
- `CamelCase` types;
- `SCREAMING_SNAKE_CASE` constants.

Prefer small modules that match existing crate boundaries. Keep RE names,
addresses and original-function references (for example `FUN_0042D030`) when
they clarify provenance.

## Testing Guidelines

Add or update focused tests when you change parsers, menu behavior, renderer
data paths, saves, or world/terrain logic. Run at least `cargo test -p <crate>`
for the crate you touched, and `cargo test --workspace` before broader changes
are handed off.

## Commit & Pull Request Guidelines

Never commit directly to `main`. Work on a branch. A complete feature may land
on `staging` directly as one commit:

1. Rebase it on `origin/staging` and squash it.
2. Run `scripts/check.ps1`.
3. Fast-forward `staging` to it (`git push origin HEAD:staging`).

Its message summarizes the change as a pull request would. Never commit
half-finished work to `staging`: it stays on its branch, or goes through a
pull request against `staging` (`gh pr create --base staging`), as does work
that should be reviewed first. CI does not run on pull requests, so run
`scripts/check.ps1` locally before asking for a merge, and state the result in
the pull request.

`main` only takes milestones: a pull request from `staging` into `main` that
bumps `crates/v2k-game`'s version. GitHub Actions workflows run only when
started by hand, because the free plan's Actions minutes aren't enough, so
validate the milestone with `scripts/check.ps1` too. After the merge, publish the
`v<version>` release with the Windows and Linux packages from a clean checkout
of `main` with `scripts/release.ps1 -Publish`; the Linux package needs Docker,
and both need the Sentry DSN (`-SentryDsn`, `OPENV2K_SENTRY_DSN` or the
ignored `.sentry-dsn`), which must never be committed or printed.

Merge by rebase, never with a merge commit, so the history stays linear:

- A pull request into `staging` merges with **Rebase and merge**. Delete its
  branch afterwards.
- A milestone pull request from `staging` into `main` also merges with
  **Rebase and merge**. GitHub's rebase gives `main` new copies of `staging`'s
  commits, so reset `staging` to `main` right after, or `staging` shows as
  behind: `git fetch origin` then
  `git push --force-with-lease=staging origin origin/main:staging`. Rebase
  any open branch on the new `staging` (`git rebase origin/staging` drops the
  commits it already has). `main` and `staging` then name the same commit.
- "Create a merge commit" is how `staging` fell behind `main` before: each
  milestone's merge commit (#21, #26, #50, #53) stayed on `main` only.

Use short imperative subjects with an optional scope, for example
`menu: resolve backdrop model`. Keep commits focused. A pull request should:

- summarize the change;
- list the validation commands;
- call out game-data assumptions;
- include screenshots or comparison notes for visible rendering or menu changes.

## Fidelity Rules

Faithfulness to the original game comes first. When decompiled code, extracted
assets or original-game observations can verify behavior, timing, visuals,
audio or data interpretation, prefer that evidence over convenience
approximations.

Some primary evidence is private and not part of this repository: decompiler
output, analysis scripts and time-travel debugging traces. `docs/re/` holds the
conclusions drawn from it. If a change needs evidence that the public notes
don't contain, say so instead of guessing.

Caution is welcome; a silent stall is not. If a fidelity gap blocks the work and
can't be closed within the task, do one of two things:

- Adopt a **labeled approximation**. Name it in code and in the owning
  `docs/re/` document, record the evidence bounds, and keep it replaceable.
  Never bake captured values in as behavior. An approximation never counts as
  retail acceptance.
- Or stop, report the blocker, and propose the approximation you would use.

Fail closed per feature: skip and log the unowned actor, effect or draw. Don't
fail a whole phase.

V2000 system-overlay variants are presentation tiers, not interchangeable
copies:

- `0X3XX.OVL` holds the authored 320x240 low-resolution art.
- `1X3XX.OVL` is the normal 640x480 source.
- Variants 2 and 3 keep the high-resolution pixels with 800x600 and 1024x768
  layout data.

Interactive runtime and visual tools must follow the selected tier and default
to variant 1.

## Maintainability and RE Safety

- Treat original OVL bytes as fixed-layout evidence. Never insert bytes or
  otherwise shift offsets inside an original overlay.
- Before adding a renderer, parser or gameplay API, search all call sites and
  existing variants. Prefer one data-bearing request type plus an explicit enum
  for genuine modes over a ladder of near-identical methods.
- Never encode a behavioral mode through a coincidental numeric value or other
  sentinel unless the original data format requires it. Name coordinate units
  and conversions. Verify signedness and units of each legacy field at its
  retail consumer.
- Respect the renderer's dual vertex-space contract. Inside a model draw,
  vertices are **raw-local**, and only the GL matrix stack maps them to world
  space. Manual helpers (projection, edge-quad selection, screen-space tools)
  work in true **world** coordinates. Convert explicitly at every boundary. See
  [RENDER_PIPELINE.md](docs/re/RENDER_PIPELINE.md).
- Keep intrinsic asset/model decoding independent of presentation context.
  Never repair one flipped object with a blanket texture/UV reversal or a
  context-dependent parser rule.
- Treat long functions as a cohesion problem. Extract complete phases with
  clear inputs and outputs; don't just move code around.
- For behavior-preserving refactors, write down the old decision matrix before
  editing. Rendering refactors also need a visual smoke test of the affected
  menu, cinematic and gameplay scenes.
- Keep RE provenance attached to the code that implements it. When evidence
  disproves an old interpretation, update the relevant `docs/re/` notes in the
  same change.
- Don't hand-edit or commit generated extracted output, local captures or game
  data.
