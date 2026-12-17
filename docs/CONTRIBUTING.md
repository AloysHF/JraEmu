# Contributing

## Development workflow

- Rust stable, edition 2021
- `cargo build --workspace` builds the core, standalone frontend, tools and
  libretro core; a plain `cargo build` builds only the libretro core (the
  workspace `default-members`)
- CI enforces `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings`, plus the test suite
- Install the Linux desktop libraries (`libasound2-dev libx11-dev
  libxkbcommon-dev libudev-dev`) before building the workspace on Linux
- Run `cargo test --workspace --release` before committing; for deterministic
  guest runs use `cargo run --release -p jraemu-tools --bin jra_headless -- ...`

## House rules

- The core (`crates/jraemu-core`) stays platform-independent and headlessly
  drivable: no window, audio-device, host-filesystem or libretro dependencies
- Error handling: `thiserror` enums in the core, `anyhow::Result` at the
  frontend boundaries; use the `log` facade for diagnostics, never `println!`
- `unsafe` is confined to the libretro ABI boundary and must carry a
  `// Safety:` comment
- No C dependencies; the ARM interpreter stays pure Rust
- Do not commit `.jra` packages, `app.eda`, `game.bin` or other game binaries
- Emulator-rendered framebuffer captures under `docs/images/` are the only
  game-derived tracked artifacts; never copy game assets, fonts or save data
- Do not claim application compatibility without a reproducible headless test
- Do not silently ignore unknown service slots, opcodes or container
  structures — record the slot/opcode and return a typed error or log entry
- Do not hardcode application-specific paths or resource names in core logic
- Write comments and documentation in English

## Format work discipline

JRA is a proprietary platform. Keep a clear boundary between "observed and
verified" and "hypothesized / pending reverse engineering":

- Never fabricate a decode, opcode table, API slot or compatibility claim
- Log unknown opcodes, API slots and magic values at a reasonable level
- Add deterministic regression tests that assert the semantic outcome of
  runtime fixes, and verify the test fails on the buggy code before restoring
  the fix
- Update `README.md`, `docs/` (including `docs/Game-Compatibility.md`) and
  `docs/images/` together with behavior changes

## Tests

- Add unit tests for parser/loader behaviour next to the code
- Synthetic guest modules cover service gates, timers, display presentation
  and keypad delivery
- The ignored `corpus_smoke` integration test runs against a local
  application directory (never commit that directory or its game files)
- Compatibility captures use `scripts/batch-screenshots.ps1` and the recipes
  listed in `docs/Game-Compatibility.md`

## Commits

Short imperative subjects with conventional-commit prefixes
(`feat(core):`, `fix(libretro):`, `docs:`, `ci:`) matching the repository
history. Keep code, documentation and tests for a change in one atomic commit.

## Workflow

Read `tmp/project-status.md` before starting work and update it as work
completes; it is a local, git-ignored research note and must never be
referenced from tracked files or commit messages.
