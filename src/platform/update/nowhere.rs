//! Sistem yang belum punya paket rilis.
use std::path::{Path, PathBuf};

pub fn place() -> Option<PathBuf> {
    None
}

pub fn run(_: &Path, _: &Path, _: bool) -> Result<(), String> {
    Ok(())
}
