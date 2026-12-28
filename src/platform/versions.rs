//! Riwayat versi: salinan lama tiap dokumen, satu folder per dokumen di data aplikasi.
use crate::domain::Doc;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const EXTENSION: &str = "coretan";
/// Batas untuk satu dokumen. Yang dibuang duluan yang waktunya paling berdempetan.
const MOST: usize = 60;
const LARGEST: u64 = 64 * 1024 * 1024;
const DAY: u64 = 24 * 60 * 60;
/// Selama ini diagram yang nggak pernah disimpan masih bisa diambil lagi.
pub const DRAFT_DAYS: u64 = 30;

/// Kenapa versinya disimpan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// Keadaannya sebelum ada yang diubah.
    Opened,
    Auto,
    Saved,
    /// Sebelum diubah AI.
    Agent,
    /// Sebelum kembali ke versi lain.
    Restore,
}

impl Why {
    const ALL: [Why; 5] = [Why::Opened, Why::Auto, Why::Saved, Why::Agent, Why::Restore];

    /// Jadi bagian nama file, jadi jangan diganti.
    fn code(self) -> &'static str {
        match self {
            Why::Opened => "opened",
            Why::Auto => "auto",
            Why::Saved => "saved",
            Why::Agent => "agent",
            Why::Restore => "restore",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Version {
    file: PathBuf,
    /// Milidetik sejak 1970.
    pub when: u64,
    pub why: Why,
}

impl Version {
    fn from_file(file: PathBuf) -> Option<Self> {
        if file.extension()? != EXTENSION {
            return None;
        }
        let (when, why) = file.file_stem()?.to_str()?.split_once('-')?;
        let (when, why) = (when.parse().ok()?, Why::ALL.into_iter().find(|w| w.code() == why)?);
        Some(Self { file, when, why })
    }

    /// Riwayat tempatnya disimpan.
    pub fn key(&self) -> Option<String> {
        Some(self.file.parent()?.file_name()?.to_str()?.to_owned())
    }

    pub fn read(&self) -> Option<Doc> {
        Doc::from_json(&fs::read_to_string(&self.file).ok()?).ok()
    }
}

pub struct Versions {
    dir: PathBuf,
}

pub fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64)
}

/// Nama folder untuk dokumen yang sudah punya file. FNV-1a: hasilnya sama di semua versi Rust.
pub fn key_of(path: &Path) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for b in path.as_os_str().as_encoded_bytes() {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("file-{hash:016x}")
}

/// Untuk dokumen yang belum pernah disimpan.
pub fn draft_key() -> String {
    format!("draft-{}-{}", now(), std::process::id())
}

impl Versions {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.join("versions") }
    }

    /// Terbaru di depan.
    pub fn list(&self, key: &str) -> Vec<Version> {
        let files = fs::read_dir(self.dir.join(key)).into_iter().flatten().flatten();
        let mut all: Vec<Version> = files.filter_map(|f| Version::from_file(f.path())).collect();
        all.sort_by_key(|v| std::cmp::Reverse(v.when));
        all
    }

    /// Versi terakhir tiap dokumen yang belum pernah disimpan, terbaru di depan.
    pub fn drafts(&self) -> Vec<Version> {
        let dirs = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let names = dirs.filter_map(|d| d.file_name().into_string().ok());
        let mut all: Vec<Version> = names
            .filter(|n| n.starts_with("draft-"))
            .filter_map(|n| self.list(&n).into_iter().next())
            .collect();
        all.sort_by_key(|v| std::cmp::Reverse(v.when));
        all
    }

    /// Buang seluruh riwayat satu dokumen.
    pub fn remove(&self, key: &str) -> io::Result<()> {
        fs::remove_dir_all(self.dir.join(key))
    }

    /// Return false kalau isinya kosong atau sama dengan versi terakhir.
    pub fn keep(&self, key: &str, doc: &Doc, why: Why) -> io::Result<bool> {
        self.keep_at(key, doc, why, now())
    }

    pub fn keep_at(&self, key: &str, doc: &Doc, why: Why, now: u64) -> io::Result<bool> {
        let text = doc.pruned().to_json();
        let list = self.list(key);
        let same = |v: &Version| fs::read_to_string(&v.file).is_ok_and(|t| t == text);
        if doc.pages.iter().all(|p| p.elements.is_empty()) || list.first().is_some_and(same) {
            return Ok(false);
        }
        let dir = self.dir.join(key);
        fs::create_dir_all(&dir)?;
        // Dua versi di milidetik yang sama tetap harus berurutan.
        let when = list.first().map_or(now, |v| now.max(v.when + 1));
        let tmp = dir.join("saving.tmp");
        fs::write(&tmp, text)?;
        fs::rename(tmp, dir.join(format!("{when}-{}.{EXTENSION}", why.code())))?;
        self.thin(key, when);
        Ok(true)
    }

    /// Makin lama makin jarang: yang baru rapat, yang lama tinggal beberapa.
    fn thin(&self, key: &str, now: u64) {
        let mut list = self.list(key);
        let size = |v: &Version| fs::metadata(&v.file).map_or(0, |m| m.len());
        let mut total: u64 = list.iter().map(size).sum();
        while list.len() > MOST || total > LARGEST && list.len() > 2 {
            let crowding = |i: &usize| {
                let gap = list[i - 1].when - list[i + 1].when;
                gap as f64 / (now - list[*i].when).max(1) as f64
            };
            // Yang terbaru dan yang paling awal selalu dipertahankan.
            let inner = 1..list.len() - 1;
            let Some(i) = inner.min_by(|a, b| crowding(a).total_cmp(&crowding(b))) else { return };
            total -= size(&list[i]);
            let _ = fs::remove_file(&list.remove(i).file);
        }
    }

    /// Dokumen yang baru pertama kali disimpan membawa riwayatnya.
    pub fn adopt(&self, from: &str, to: &str) {
        let target = self.dir.join(to);
        let list = self.list(from);
        if list.is_empty() || fs::create_dir_all(&target).is_err() {
            return;
        }
        for v in list {
            if let Some(name) = v.file.file_name() {
                let _ = fs::rename(&v.file, target.join(name));
            }
        }
        let _ = fs::remove_dir(self.dir.join(from));
    }

    /// Buang riwayat yang sudah lama nggak disentuh: `DRAFT_DAYS` kalau nggak pernah
    /// disimpan, setahun untuk yang lain.
    pub fn sweep(&self) {
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let days = match name.split_once('-') {
                Some(("draft", _)) => DRAFT_DAYS,
                Some(("file", _)) => 365,
                _ => continue,
            };
            let touched = entry.metadata().and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
            if touched.elapsed().is_ok_and(|d| d > Duration::from_secs(days * DAY)) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}
