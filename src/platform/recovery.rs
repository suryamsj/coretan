//! File cadangan supaya kerjaan nggak hilang kalau aplikasi mati mendadak.
use crate::domain::Doc;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const SLOTS: usize = 32;

fn lock_file(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("recovery-{slot}.lock"))
}

pub struct Recovery {
    dir: PathBuf,
    slot: usize,
    file: PathBuf,
    _lock: File,
}

pub struct Backup {
    pub path: Option<PathBuf>,
    pub doc: Doc,
    /// Riwayat versinya, selama belum punya file.
    pub draft: Option<String>,
}

impl Recovery {
    /// Tiap jendela aplikasi dapat slot sendiri, dijaga file lock.
    pub fn open(dir: &Path) -> Option<Self> {
        fs::create_dir_all(dir).ok()?;
        (0..SLOTS).find_map(|n| {
            let lock = File::create(lock_file(dir, n)).ok()?;
            lock.try_lock().ok()?;
            Some(Self {
                dir: dir.to_owned(),
                slot: n,
                file: dir.join(format!("recovery-{n}.json")),
                _lock: lock,
            })
        })
    }

    /// Nggak ada jendela Coretan lain yang lagi jalan.
    pub fn alone(&self) -> bool {
        let others = (0..SLOTS).filter(|n| *n != self.slot);
        others.filter_map(|n| File::open(lock_file(&self.dir, n)).ok()).all(|f| f.try_lock().is_ok())
    }

    pub fn read(&self) -> Option<Backup> {
        let text = fs::read_to_string(&self.file).ok()?;
        // Versi lama belum mencatat riwayatnya.
        let (path, doc, draft) = serde_json::from_str::<(_, serde_json::Value, _)>(&text)
            .or_else(|_| serde_json::from_str(&text).map(|(path, doc)| (path, doc, None)))
            .ok()?;
        Some(Backup { path, doc: Doc::from_json(&doc.to_string()).ok()?, draft })
    }

    /// Cadangan sifatnya usaha terbaik: gagal menulis nggak boleh mengganggu kerja.
    pub fn write(&self, path: Option<&Path>, doc: &Doc, draft: Option<&str>) {
        if let Ok(text) = serde_json::to_string(&(path, doc, draft)) {
            let _ = fs::write(&self.file, text);
        }
    }

    pub fn clear(&self) {
        let _ = fs::remove_file(&self.file);
    }
}
