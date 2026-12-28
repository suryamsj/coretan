//! Template buatan sendiri: satu file `.coretan` per template di folder data aplikasi.
use crate::domain::Doc;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const EXTENSION: &str = "coretan";
const LONGEST: usize = 60;

pub struct Library {
    dir: PathBuf,
}

/// Nama yang aman jadi nama file di semua sistem operasi.
pub fn tidy_name(name: &str) -> String {
    let safe = |c: char| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c };
    let words: String = name.chars().map(safe).collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = words.trim_matches('.').chars().take(LONGEST).collect();
    short.trim_matches([' ', '.']).to_owned()
}

impl Library {
    /// Foldernya baru dibuat saat template pertama disimpan.
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.join("templates") }
    }

    fn file(&self, name: &str) -> PathBuf {
        // Bukan `with_extension`: nama seperti "Laporan v1.2" bakal kepotong.
        self.dir.join(format!("{}.{EXTENSION}", tidy_name(name)))
    }

    pub fn has(&self, name: &str) -> bool {
        self.file(name).exists()
    }

    /// Urut abjad. File yang rusak dilewati.
    pub fn list(&self) -> Vec<(String, Doc)> {
        let files = fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|f| f.path());
        let mut found: Vec<(String, Doc)> = files
            .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|p| {
                let doc = Doc::from_json(&fs::read_to_string(&p).ok()?).ok()?;
                Some((p.file_stem()?.to_string_lossy().into_owned(), doc))
            })
            .collect();
        found.sort_by_key(|(name, _)| name.to_lowercase());
        found
    }

    pub fn save(&self, name: &str, doc: &Doc) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let (file, tmp) = (self.file(name), self.dir.join("saving.tmp"));
        fs::write(&tmp, doc.to_json())?;
        fs::rename(tmp, file)
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        fs::remove_file(self.file(name))
    }
}
