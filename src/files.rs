//! Where themes, fonts and frames are read from: the disk, or files held in memory.
//!
//! Loading goes through [`Files`] so that a theme package can be checked and rendered
//! without unpacking it anywhere, for example on a server or in WebAssembly.

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

/// A source of files.
pub trait Files {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
}

/// The real file system.
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

/// Files in memory: an unpacked theme package. Paths match exactly: there is no
/// `..` handling, so a path that tries to leave the folder finds nothing.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    files: BTreeMap<PathBuf, Vec<u8>>,
}

impl Memory {
    pub fn insert(&mut self, path: impl Into<PathBuf>, bytes: Vec<u8>) {
        self.files.insert(path.into(), bytes);
    }
}

impl Files for Memory {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "not in the package"))
    }
}

/// Reads a file, with its path in the error.
pub fn read(files: &dyn Files, path: &Path) -> Result<Vec<u8>> {
    files
        .read(path)
        .with_context(|| format!("cannot read {}", path.display()))
}

/// Reads a UTF-8 text file, with its path in the error.
pub fn read_string(files: &dyn Files, path: &Path) -> Result<String> {
    String::from_utf8(read(files, path)?).with_context(|| format!("{} is not UTF-8 text", path.display()))
}
