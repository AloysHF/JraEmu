# Contributing

## Code Style

- Run `cargo fmt --all` before committing.
- Ensure `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- Use `thiserror` enums in the core and `anyhow::Result` at frontend boundaries.
- Use the `log` facade for diagnostics; never `println!` in the core.
- Write comments and documentation in English.

## Layering Rules

- `jraemu-core` must remain platform-independent and headlessly drivable. No
  window, audio device, host filesystem, or libretro dependency in the core.
- `unsafe` is confined to the libretro ABI boundary and must carry a
  `// Safety:` comment.
- Do not commit `.jra`, `app.eda`, `game.bin`, or other game binaries.

## Format Work

- Distinguish verified byte-level findings from hypotheses in code and docs.
- Never fabricate an opcode table, API slot, or compatibility claim.
- Add deterministic regression tests that assert semantic outcomes, and verify
  they fail on the buggy code before restoring a fix.

## Workflow

Each complete feature is one atomic commit: code, docs, and tests together.
Read `tmp/project-status.md` before starting work and update it as work
completes.
