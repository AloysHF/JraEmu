# Release Process

## Versioning

The workspace version (`Cargo.toml` `[workspace.package]`) is the single
source; all crates inherit it. Releases are tagged `vX.Y.Z` on `master`.

## Tagged releases

Pushing a `v*` tag runs the Release workflow, which builds every platform and
publishes a draft GitHub release with:

- Standalone binaries: Windows x86_64, macOS x86_64/aarch64, Linux
  x86_64/aarch64 (the 32-bit i686 targets build the libretro core only)
- Libretro cores for all desktop targets, including Linux armhf built with a
  glibc 2.17 floor (`-libretro.*` archives contain `jraemu_libretro.<ext>` and
  `jraemu_libretro.info`)
- Android (four ABIs), iOS (device + simulator), webOS, and EmulatorJS core
  bundles
- Nintendo Switch 2 (`libounce`) and Switch 1 (`libnx`) archives

Release notes list the download names for each platform; review the draft
before publishing.

## Rolling nightly

Every push to `master` (plus a daily cron and manual dispatch) rebuilds the
same matrix into the rolling `nightly-build` prerelease, so users can track
`master` without waiting for a tag. Nightly artifacts are retained for seven
days; the workflow deletes and recreates `nightly-build` and its tag on each
run. The Pages deployment picks up the EmulatorJS core from the nightly
release and redeploys after every successful Nightly Build.

## Checklist for cutting a release

1. Update the workspace version in `Cargo.toml` and the `display_version`
   field in `crates/jraemu-libretro/jraemu_libretro.info`; update
   `library_version` in `crates/jraemu-libretro/src/libretro/api.rs`
2. Update `docs/Game-Compatibility.md` rows and `docs/images/` captures
   verified since the last tag
3. Confirm CI is green on `master` and the nightly `jraemu-emulatorjs.zip`
   contains both wasm bundles
4. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`
5. Verify the Release workflow artifacts and publish the draft release

`Cargo.lock` is git-ignored; do not force-add it during a release.
