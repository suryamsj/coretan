//! File cadangan supaya kerjaan nggak hilang kalau aplikasi mati mendadak.
use crate::domain::Doc;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub struct Recovery {
    file: PathBuf,
    _lock: File,
}

impl Recovery {
    /// Tiap jendela aplikasi dapat slot sendiri, dijaga file lock.
    pub fn open(dir: &Path) -> Option<Self> {
        fs::create_dir_all(dir).ok()?;
        (0..32).find_map(|n| {
            let lock = File::create(dir.join(format!("recovery-{n}.lock"))).ok()?;
            lock.try_lock().ok()?;
            Some(Self { file: dir.join(format!("recovery-{n}.json")), _lock: lock })
        })
    }

    pub fn read(&self) -> Option<(Option<PathBuf>, Doc)> {
        let text = fs::read_to_string(&self.file).ok()?;
        let (path, doc): (_, serde_json::Value) = serde_json::from_str(&text).ok()?;
        Some((path, Doc::from_json(&doc.to_string()).ok()?))
    }

    /// Cadangan sifatnya usaha terbaik: gagal menulis nggak boleh mengganggu kerja.
    pub fn write(&self, path: Option<&Path>, doc: &Doc) {
        if let Ok(text) = serde_json::to_string(&(path, doc)) {
            let _ = fs::write(&self.file, text);
        }
    }

    pub fn clear(&self) {
        let _ = fs::remove_file(&self.file);
    }
}
