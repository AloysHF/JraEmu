//! Corpus-wide smoke test: every installed application in the local
//! `tmp/jra_game/apple/` tree must expose a parseable `.aif` manifest.
//!
//! This test is `#[ignore]` by default because it depends on the local,
//! git-ignored corpus. Run with:
//!   cargo test -p jraemu-core --release --test corpus_smoke -- --ignored --nocapture
//!
//! It validates container-level compatibility only; it does not claim that
//! guest programs execute (that requires the undocumented private VM).

use std::path::{Path, PathBuf};

use jraemu_core::AifManifest;

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tmp/jra_game/apple")
}

fn collect_app_dirs(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut has_aif = false;
        let mut children = Vec::new();
        for item in rd.flatten() {
            let path = item.path();
            if path.is_dir() {
                children.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("aif"))
            {
                has_aif = true;
            }
        }
        if has_aif {
            found.push(dir);
        }
        stack.extend(children);
    }
    found.sort();
    found
}

#[test]
#[ignore = "requires local git-ignored corpus at tmp/jra_game/apple"]
fn every_corpus_app_has_parseable_manifest() {
    let root = corpus_root();
    assert!(root.exists(), "corpus not found at {}", root.display());
    let dirs = collect_app_dirs(&root);
    assert!(dirs.len() >= 60, "expected 60+ apps, found {}", dirs.len());

    let mut ok = 0;
    let mut failures = Vec::new();
    for dir in &dirs {
        let manifest = std::fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("aif"))
            });
        let Some(path) = manifest else {
            failures.push(format!("{}: no .aif", dir.display()));
            continue;
        };
        match AifManifest::from_path(&path) {
            Ok(m) if !m.name.is_empty() => ok += 1,
            Ok(_) => failures.push(format!("{}: empty name", path.display())),
            Err(e) => failures.push(format!("{}: {e}", path.display())),
        }
    }

    println!("corpus manifests: {ok}/{} parsed", dirs.len());
    for f in &failures {
        println!("  FAIL {f}");
    }
    assert!(
        failures.is_empty(),
        "{} manifests failed to parse",
        failures.len()
    );
}
