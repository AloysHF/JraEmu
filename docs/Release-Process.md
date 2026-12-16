# Release Process

1. Update the version in the root `Cargo.toml` (`[workspace.package].version`)
   and in `crates/jraemu-libretro/jraemu_libretro.info`
   (`display_version`).
2. Commit the version bump.
3. Tag with `v<version>` and push the tag.
4. The `release.yml` workflow builds the platform matrix and creates a draft
   release.
5. The `nightly-build.yml` workflow produces a rolling `nightly-build`
   prerelease with a seven-day artifact retention.

`Cargo.lock` is git-ignored; do not force-add it during a release.
