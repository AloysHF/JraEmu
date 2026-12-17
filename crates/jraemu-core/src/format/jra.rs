//! `.jra` distribution package reader.
//!
//! A `.jra` file is a standard ZIP archive. Installing one on a device
//! extracts its members into `c:\apple\`. The reader exposes entry metadata,
//! raw member bytes, and convenience access to the `.aif` manifest.

use std::io::{Cursor, Read};

use super::aif::AifManifest;
use crate::error::{JraError, Result};

/// ZIP local-file magic.
const ZIP_MAGIC: &[u8; 4] = b"PK\x03\x04";

/// One member of a `.jra` package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    /// Member name as stored in the ZIP central directory.
    pub name: String,
    /// Uncompressed size in bytes.
    pub size: u64,
    /// Compressed size in bytes.
    pub compressed_size: u64,
    /// Whether the member is a directory.
    pub is_dir: bool,
}

/// An in-memory `.jra` package.
#[derive(Clone)]
pub struct JraPackage {
    data: Vec<u8>,
}

impl std::fmt::Debug for JraPackage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JraPackage")
            .field("size", &self.data.len())
            .finish()
    }
}

impl JraPackage {
    /// Loads a package from raw bytes.
    pub fn from_slice(data: Vec<u8>) -> Result<Self> {
        if data.len() < 4 || &data[..4] != ZIP_MAGIC {
            return Err(JraError::InvalidContainer(
                "missing ZIP local-file signature".to_owned(),
            ));
        }
        // Validate the central directory up front so callers get a clear error.
        let mut archive = zip::ZipArchive::new(Cursor::new(data.as_slice()))?;
        drop(archive.by_index(0));
        Ok(Self { data })
    }

    /// Loads a package from a file path.
    pub fn from_path(path: &std::path::Path) -> Result<Self> {
        Self::from_slice(std::fs::read(path)?)
    }

    /// Returns true when the bytes start with a ZIP local-file signature.
    pub fn is_jra(data: &[u8]) -> bool {
        data.len() >= 4 && data[..4] == *ZIP_MAGIC
    }

    /// Lists all members in central-directory order.
    pub fn entries(&self) -> Result<Vec<PackageEntry>> {
        let mut archive = self.reader()?;
        let mut out = Vec::with_capacity(archive.len());
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            out.push(PackageEntry {
                name: entry.name()?.into_owned(),
                size: entry.size(),
                compressed_size: entry.compressed_size(),
                is_dir: entry.is_dir(),
            });
        }
        Ok(out)
    }

    /// Reuse the central directory while mounting an application's resources.
    pub(crate) fn reader(&self) -> Result<zip::ZipArchive<Cursor<&[u8]>>> {
        Ok(zip::ZipArchive::new(Cursor::new(self.data.as_slice()))?)
    }

    /// Reads one member by exact name.
    pub fn read_entry(&self, name: &str) -> Result<Vec<u8>> {
        let mut archive = self.reader()?;
        let mut entry = archive.by_name(name)?;
        let mut out = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut out)?;
        Ok(out)
    }

    /// Reads a member by case-insensitive suffix, e.g. `.aif`.
    pub fn read_entry_with_suffix(&self, suffix: &str) -> Result<Vec<u8>> {
        let suffix = suffix.to_ascii_lowercase();
        let entries = self.entries()?;
        let name = entries
            .iter()
            .find(|e| !e.is_dir && e.name.to_ascii_lowercase().ends_with(&suffix))
            .map(|e| e.name.clone())
            .ok_or_else(|| JraError::InvalidContainer(format!("no member ending in {suffix}")))?;
        self.read_entry(&name)
    }

    /// Finds and parses the first `.aif` manifest in the package.
    pub fn manifest(&self) -> Result<AifManifest> {
        AifManifest::parse(&self.read_entry_with_suffix(".aif")?)
    }

    /// Size of the package in bytes.
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Extracts all members under `root`, preserving relative paths.
    ///
    /// Member names are sanitized: absolute paths and `..` traversal are
    /// rejected so a malicious package cannot write outside `root`.
    pub fn extract_to(&self, root: &std::path::Path) -> Result<usize> {
        use std::path::{Component, Path, PathBuf};

        fn sanitize(name: &str) -> Option<PathBuf> {
            let mut out = PathBuf::new();
            for component in Path::new(name).components() {
                match component {
                    Component::Normal(part) => out.push(part),
                    Component::CurDir => {}
                    _ => return None,
                }
            }
            (!out.as_os_str().is_empty()).then_some(out)
        }

        let mut archive = self.reader()?;
        let mut written = 0usize;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name()?.into_owned();
            let Some(rel) = sanitize(&name) else {
                return Err(JraError::InvalidContainer(format!(
                    "unsafe member name: {name}"
                )));
            };
            let out_path = root.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path)?;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut file = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut file)?;
            written += 1;
        }
        Ok(written)
    }
}

/// Recursively discovers installed `apple/` applications: directories that
/// contain an `.aif` manifest. Results are sorted for deterministic testing.
pub fn scan_application_root(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut has_manifest = false;
        let mut children = Vec::new();
        for item in rd.flatten() {
            let path = item.path();
            let ty = match item.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if ty.is_dir() {
                children.push(path.clone());
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("aif"))
            {
                has_manifest = true;
            }
        }
        if has_manifest {
            found.push(dir);
        }
        children.sort();
        stack.extend(children);
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip() -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("abook/abook.aif", opts).unwrap();
            w.write_all(b"aif\x10test").unwrap();
            w.start_file("abook/game.bin", opts).unwrap();
            w.write_all(b"JTCU").unwrap();
            w.finish().unwrap();
        }
        buf
    }

    #[test]
    fn reads_entries_and_members() {
        let pkg = JraPackage::from_slice(make_zip()).unwrap();
        let entries = pkg.entries().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "abook/abook.aif");
        assert_eq!(pkg.read_entry("abook/game.bin").unwrap(), b"JTCU");
        assert!(JraPackage::is_jra(&make_zip()));
    }

    #[test]
    fn rejects_non_zip() {
        assert!(JraPackage::from_slice(b"not a zip file".to_vec()).is_err());
    }
}
