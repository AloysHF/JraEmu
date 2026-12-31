//! Sandboxed in-memory guest filesystem with persistence root support.
//!
//! Guest paths (e.g. `c:\apple\...`) are normalized to relative paths and
//! confined to a root directory. No host path outside the root is reachable.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use crate::error::{JraError, Result};

/// Normalizes a guest path into a safe relative path.
fn normalize(guest: &str) -> Result<PathBuf> {
    let guest = guest.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in guest.split('/') {
        match part {
            "" | "." | "c:" | "C:" => continue,
            ".." => {
                if !out.pop() {
                    return Err(JraError::Unsupported(format!(
                        "guest path escapes sandbox: {guest}"
                    )));
                }
            }
            _ => out.push(part),
        }
    }
    Ok(out)
}

/// An in-memory filesystem mirroring the guest's `apple/` tree.
#[derive(Debug, Default, Clone)]
pub struct MemoryVfs {
    files: BTreeMap<PathBuf, Vec<u8>>,
}

impl MemoryVfs {
    pub(super) const SCRATCH_LIMIT: usize = 16 * 1024 * 1024;

    pub(super) fn can_create(&self, path: &str) -> bool {
        let Ok(path) = normalize(path) else {
            return false;
        };
        path.parent().is_some_and(|dir| {
            dir.as_os_str().is_empty()
                || self
                    .files
                    .keys()
                    .any(|file| file.starts_with(dir) && file != dir)
        })
    }

    pub(super) fn bytes_or<'a>(&'a self, path: &str, base: &'a Self) -> Result<&'a [u8]> {
        let key = normalize(path)?;
        self.files
            .get(&key)
            .or_else(|| base.files.get(&key))
            .map(Vec::as_slice)
            .ok_or_else(|| JraError::Unsupported(format!("guest file not found: {path}")))
    }

    pub(super) fn free_space(&self) -> usize {
        Self::SCRATCH_LIMIT.saturating_sub(self.files.values().map(Vec::len).sum())
    }

    pub(super) fn write_at(&mut self, path: &str, pos: usize, data: &[u8]) -> Result<bool> {
        let free = self.free_space();
        let Some(file) = self.files.get_mut(&normalize(path)?) else {
            return Ok(false);
        };
        let end = pos.saturating_add(data.len());
        if end > file.len() + free {
            return Ok(false);
        }
        file.resize(file.len().max(end), 0);
        file[pos..end].copy_from_slice(data);
        Ok(true)
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn write(&mut self, guest_path: &str, data: Vec<u8>) -> Result<()> {
        let rel = normalize(guest_path)?;
        if rel.as_os_str().is_empty() {
            return Err(JraError::Unsupported("empty guest path".into()));
        }
        self.files.insert(rel, data);
        Ok(())
    }

    pub fn read(&self, guest_path: &str) -> Result<Vec<u8>> {
        Ok(self.bytes(guest_path)?.to_vec())
    }

    pub(crate) fn bytes(&self, guest_path: &str) -> Result<&[u8]> {
        let rel = normalize(guest_path)?;
        self.files
            .get(&rel)
            .map(Vec::as_slice)
            .ok_or_else(|| JraError::Unsupported(format!("guest file not found: {guest_path}")))
    }

    pub fn exists(&self, guest_path: &str) -> bool {
        normalize(guest_path).is_ok_and(|p| self.files.contains_key(&p))
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Persists all files under `root`, rejecting any path that escapes it.
    pub fn persist_to(&self, root: &Path) -> Result<usize> {
        let mut written = 0;
        for (rel, data) in &self.files {
            let mut target = root.to_path_buf();
            for part in rel.components() {
                match part {
                    Component::Normal(p) => target.push(p),
                    _ => return Err(JraError::Unsupported("unsafe persisted path".into())),
                }
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&target, data)?;
            written += 1;
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_guest_paths() {
        let mut fs = MemoryVfs::new();
        fs.write("c:\\apple\\sys\\config.bin", vec![1, 2, 3])
            .unwrap();
        assert!(fs.exists("c:/apple/sys/config.bin"));
        assert_eq!(
            fs.read("c:\\apple\\sys\\config.bin").unwrap(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn rejects_traversal() {
        let mut fs = MemoryVfs::new();
        assert!(fs.write("c:\\..\\..\\escape", vec![]).is_err());
    }
}
