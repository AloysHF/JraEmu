use std::fs;
use std::path::{Path, PathBuf};

use jraemu_core::format::{
    apple_data,
    eda::{self, Layout, Module},
    fa,
};
use jraemu_core::machine::loader;
use jraemu_core::{AedlResource, AifManifest, JraMachine, JraPackage, SignatureFile};

fn corpus_root() -> PathBuf {
    if let Some(path) = std::env::var_os("JRA_APP_ROOT") {
        return PathBuf::from(path);
    }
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
#[ignore = "requires installed applications"]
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

fn inspect_module(bytes: &[u8]) -> Layout {
    let m = Module::parse(bytes).unwrap();
    let image = loader::load(&m, 0x20000, 1, 2, 3).unwrap();
    assert_eq!(image.bytes.len(), m.body().len() + 8);
    assert_eq!(m.callback(), 0);
    for offset in m.relocations() {
        let pos = offset as usize;
        let original = u32::from_le_bytes(m.body()[pos..pos + 4].try_into().unwrap());
        assert_eq!(
            image.bytes[pos + 8..pos + 12],
            original.wrapping_add(image.pc).to_le_bytes()
        );
    }
    m.layout()
}

#[test]
#[ignore = "requires installed applications and packages"]
fn native_modules() {
    let root = corpus_root();
    let dirs = collect_app_dirs(&root);
    assert!(dirs.len() >= 60);
    let mut packed = 0;
    let mut edas = 0;
    let mut embedded = 0;
    let mut wrapped = 0;
    let mut jtcu = 0;
    let primary = dirs.len();
    let mut machine = JraMachine::new();
    for dir in &dirs {
        machine.load_directory(dir).unwrap();
        let aif = machine.aif.as_ref().unwrap();
        let key = aif.app_id().unwrap();
        let signature = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("sig")))
            .unwrap();
        let sig = SignatureFile::parse(&fs::read(signature).unwrap()).unwrap();
        assert_eq!(key, sig.key);
        assert_eq!(Some(&sig.entries[0].name), aif.entry_point.as_ref());
        let mut data = machine.block.clone();
        let starts_jtcu = data.starts_with(b"JTCU");
        apple_data::decrypt(key, &mut data);
        match inspect_module(&data) {
            Layout::Packed => packed += 1,
            Layout::Embedded => {}
            Layout::Bare => panic!("unexpected bare manifest entry"),
        }
        if starts_jtcu {
            assert!(data.starts_with(&eda::MAGIC));
            jtcu += 1;
        }
        let entry = machine.prepare_entry(0x20000, 1, 2, 3).unwrap();
        assert!(
            entry.bytes
                == loader::load(&Module::parse(&data).unwrap(), 0x20000, 1, 2, 3)
                    .unwrap()
                    .bytes
        );
        apple_data::encrypt(key, &mut data);
        assert!(data == machine.block);
        if !machine.program.is_empty() {
            let bytes = eda::decode(key, &machine.program).unwrap();
            assert!(bytes == eda::decode_by_frequency(&machine.program).unwrap());
            match inspect_module(&bytes) {
                Layout::Packed => wrapped += 1,
                Layout::Embedded => embedded += 1,
                Layout::Bare => {}
            }
            edas += 1;
        }
    }
    let mut archives = 0;
    let mut bundles = 0;
    let mut members = 0;
    let mut dlls = 0;
    let mut bins = 0;
    let mut opaque = 0;
    let mut all_eda = 0;
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            match path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "bin" => bins += 1,
                "eda" => all_eda += 1,
                "jra" => {
                    machine
                        .load_package(&JraPackage::from_path(&path).unwrap())
                        .unwrap();
                    machine
                        .prepare_entry(0x20000, 1, 2, 3)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    archives += 1;
                }
                "dll" => {
                    let data = fs::read(&path).unwrap();
                    if data.starts_with(&fa::MAGIC) {
                        let bundle = fa::Bundle::parse(&data).unwrap();
                        assert!(!bundle.name.is_empty() && !bundle.members.is_empty());
                        bundles += 1;
                        for bytes in bundle.members {
                            inspect_module(&bytes);
                            members += 1;
                        }
                    } else if AedlResource::is_aedl(&data) {
                        inspect_module(
                            &AedlResource::parse(&data).unwrap().decode_module().unwrap(),
                        );
                    } else if data.starts_with(&1u32.to_le_bytes()) && data.len() == 40 {
                        opaque += 1;
                        continue;
                    } else {
                        inspect_module(&data);
                    }
                    dlls += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(edas, all_eda);
    assert!(edas >= 60 && archives > 0 && jtcu > 0 && members > 0);
    println!(
        "entries {primary} (packed {packed}, embedded {}, JTCU {jtcu}), non-entry BIN {}",
        primary - packed,
        bins - primary
    );
    println!(
        "EDA {edas} (packed {wrapped}, embedded {embedded}, bare {}), ZIP {archives}",
        edas - wrapped - embedded
    );
    println!("DLL {dlls} (FA {bundles}, members {members}), opaque DLL {opaque}");
}

#[test]
#[ignore = "requires installed applications"]
fn abook_startup_presents_a_repeatable_rgb565_menu() {
    let mut first = None;
    for _ in 0..2 {
        let mut machine = JraMachine::new();
        machine
            .load_directory(&corpus_root().join("abook"))
            .unwrap();
        machine
            .boot(jraemu_core::DEFAULT_INSTRUCTION_LIMIT)
            .unwrap();
        assert_eq!(machine.state(), jraemu_core::MachineState::Booted);
        assert_eq!(machine.screen.resolution, jraemu_core::Resolution::DEFAULT);
        assert_eq!(machine.presentations(), 2);
        assert!(machine.screen.take_dirty());
        let frame = machine.screen.pixels.clone();
        assert_eq!(frame.len(), 240 * 320);
        assert!(frame.windows(2).any(|pair| pair[0] != pair[1]));
        let bytes: Vec<_> = frame.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(crc32fast::hash(&bytes), 0x3b5a64f1);
        if let Some(previous) = first.replace(frame.clone()) {
            assert_eq!(previous, frame)
        }
        for _ in 0..60 {
            machine
                .run_frame(jraemu_core::DEFAULT_INSTRUCTION_LIMIT)
                .unwrap()
        }
        assert_eq!(machine.frame(), 60);
        assert_eq!(machine.screen.pixels, frame);
    }
}

#[test]
#[ignore = "requires installed applications"]
fn installed_applications_complete_200_idle_frames() {
    use jraemu_core::DEFAULT_INSTRUCTION_LIMIT;

    let apps = collect_app_dirs(&corpus_root());
    assert!(!apps.is_empty(), "no installed applications found");
    for dir in apps {
        let mut machine = JraMachine::new();
        machine
            .load_directory(&dir)
            .and_then(|()| machine.boot(DEFAULT_INSTRUCTION_LIMIT))
            .and_then(|()| {
                for _ in 0..200 {
                    machine.run_frame(DEFAULT_INSTRUCTION_LIMIT)?;
                }
                Ok(())
            })
            .unwrap_or_else(|e| panic!("{} at frame {}: {e}", dir.display(), machine.frame()));
        assert_eq!(machine.frame(), 200);
    }
}

#[test]
#[ignore = "requires the installed book launcher and reader"]
fn book_launcher_opens_reader_settings() {
    use jraemu_core::{JraKey, DEFAULT_INSTRUCTION_LIMIT};

    let root = corpus_root();
    let mut machine = JraMachine::new();
    machine.load_directory(&root.join("umbookdown")).unwrap();
    let mut reader = JraMachine::new();
    reader.load_directory(&root.join("umbook")).unwrap();
    machine.register_applet(reader).unwrap();
    machine.boot(DEFAULT_INSTRUCTION_LIMIT).unwrap();
    for frame in 0..200 {
        machine.input.set(JraKey::RightSoft, frame == 100);
        machine.input.set(JraKey::Left, matches!(frame, 130 | 160));
        machine.run_frame(DEFAULT_INSTRUCTION_LIMIT).unwrap();
    }
    assert_eq!(machine.aif.as_ref().unwrap().app_id(), Some(0x0300_00ed));
    assert_eq!(machine.frame(), 200);
    assert_eq!(machine.presentations(), 9);
    let pixels: Vec<_> = machine
        .screen
        .pixels
        .iter()
        .flat_map(|p| p.to_le_bytes())
        .collect();
    assert_eq!(crc32fast::hash(&pixels), 0x648b_7608);
}
