# Game Compatibility

Compatibility claims require a reproducible test: boot, run for a fixed number
of frames with defined input, and capture the rendered framebuffer. A machine
reaching a "Ready" state, an exit code of 0, or a blank frame is **not** evidence
of working rendering or interaction.

## Current Status

**No title has a verified playable frame.** The ignored `corpus_smoke`
tests prepared the signed entries of 63 installed applications and 41
packaged applications. All 62 secondary EDA programs decoded to recognized
ARM layouts. These results cover parsing and relocation. The Rust core
does not execute guest instructions or implement the display service yet.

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
