# Game Compatibility

Compatibility claims require a reproducible test: boot, run for a fixed number
of frames with defined input, and capture the rendered framebuffer. A machine
reaching a "Ready" state, an exit code of 0, or a blank frame is **not** evidence
of working rendering or interaction.

## Current Status

The emulator currently parses every `.jra` package and installed application
in the corpus at the container level (manifest, signature, assets). Full guest
program execution is not implemented because the private `app.eda` and
`game.bin` formats are undocumented. Therefore **no title is claimed as
playable** at this time.

## Corpus

The local compatibility corpus (`tmp/jra_game/apple/`, git-ignored) contains
66 application directories and 41 `.jra` packages. Representative titles:
`abook`, `bsfb_240320`, `SxImage`, `cs_240320`, `ddz_240320`, `fish_240320`,
`race_240320`, `zwjs_240320`.

## Verification Method

For each title, record:

- game name and file hash
- executable / core version and build hash
- command line, frame limit, instruction limit, input events
- display dimensions and orientation
- exit code and machine state
- screenshot under `docs/images/` and whether it shows non-blank rendering

Results are categorized as Pass (renders and responds), Partial (boots with
known limitations), Boot-only, or Fail. Missing / not-run cases are recorded
explicitly rather than omitted.

## Reporting

Report compatibility gaps with a reproducible capture and the observed
versus expected behavior. Do not report a title as working based on a title
screen alone.
