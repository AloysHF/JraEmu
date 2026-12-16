//! Inspect `.jra` packages and installed `apple/` application directories.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use jraemu_core::{AedlResource, AifManifest, BitmapFontInfo, JraPackage, SignatureFile};

#[derive(Parser, Debug)]
#[command(name = "jra_info", about = "Inspect JRA packages and manifests")]
struct Args {
    /// A `.jra` package, an `.aif` manifest, or an installed application directory
    #[arg(value_name = "PATH")]
    path: PathBuf,
}

fn main() -> Result<()> {
    env_logger::init();
    let args = Args::parse();
    let path = &args.path;

    if path.is_dir() {
        inspect_dir(path)?;
    } else {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("jra") | Some("zip") => inspect_package(path)?,
            Some("aif") => {
                let m = AifManifest::from_path(path)?;
                println!("{}", m.summary());
            }
            _ => inspect_raw(path)?,
        }
    }
    Ok(())
}

fn inspect_package(path: &PathBuf) -> Result<()> {
    let pkg = JraPackage::from_path(path).context("failed to open .jra package")?;
    println!(
        "package: {} ({} bytes)",
        path.display(),
        std::fs::metadata(path)?.len()
    );
    match pkg.entries() {
        Ok(entries) => {
            println!("members: {}", entries.len());
            for e in entries.iter().take(40) {
                println!(
                    "  {} {} bytes{}",
                    e.name,
                    e.size,
                    if e.is_dir { " [dir]" } else { "" }
                );
            }
            if entries.len() > 40 {
                println!("  ... {} more", entries.len() - 40);
            }
        }
        Err(e) => println!("  member list unavailable: {e}"),
    }
    match pkg.manifest() {
        Ok(m) => println!("manifest: {}", m.summary()),
        Err(e) => println!("manifest: unavailable ({e})"),
    }
    Ok(())
}

fn inspect_dir(path: &PathBuf) -> Result<()> {
    println!("application directory: {}", path.display());
    let mut files = Vec::new();
    for entry in std::fs::read_dir(path)?.flatten() {
        files.push(entry.path());
    }
    files.sort();
    for f in &files {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        let len = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        println!("  {name}\t{len} bytes");
    }
    for f in &files {
        let ext = f
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "aif" => match AifManifest::from_path(f) {
                Ok(m) => println!("manifest: {}", m.summary()),
                Err(e) => println!("manifest error: {e}"),
            },
            "sig" => {
                let data = std::fs::read(f)?;
                if let Ok(s) = SignatureFile::parse(&data) {
                    println!(
                        "signature: header={:#06x} entries={}",
                        s.header,
                        s.entries.len()
                    );
                }
            }
            "res" => {
                let data = std::fs::read(f)?;
                if AedlResource::is_aedl(&data) {
                    println!("{}: AEDL container ({} bytes)", f.display(), data.len());
                }
            }
            "bin" => {
                let data = std::fs::read(f)?;
                let info = BitmapFontInfo::analyze(&data);
                if info.looks_like_font {
                    println!(
                        "{}: font-like (entropy={:.2}, zero={:.0}%)",
                        f.display(),
                        info.entropy,
                        info.zero_ratio * 100.0
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn inspect_raw(path: &PathBuf) -> Result<()> {
    let data = std::fs::read(path)?;
    println!("file: {} ({} bytes)", path.display(), data.len());
    if AedlResource::is_aedl(&data) {
        println!("  AEDL container");
    }
    let info = BitmapFontInfo::analyze(&data);
    println!(
        "  entropy={:.3} zero={:.1}% font_like={}",
        info.entropy,
        info.zero_ratio * 100.0,
        info.looks_like_font
    );
    Ok(())
}
