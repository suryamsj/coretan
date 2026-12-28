//! Bahasa antarmuka. Kunci terjemahannya kalimat bahasa Inggrisnya sendiri, jadi kodenya tetap
//! kebaca dan kalimat yang belum diterjemahkan tetap tampil.
mod indonesian;

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    English,
    Indonesian,
}

thread_local! {
    /// Antarmukanya cuma digambar dari satu thread.
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::English) };
}

static TABLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| indonesian::TEXTS.iter().copied().collect());

pub fn set(lang: Lang) {
    CURRENT.set(lang);
}

pub fn current() -> Lang {
    CURRENT.get()
}

/// Terjemahan `en` ke bahasa yang lagi dipakai.
pub fn tr(en: &str) -> &str {
    if current() == Lang::English { en } else { indonesian(en) }
}

/// Seperti `tr`, lalu tiap `{}` diisi berurutan.
pub fn trf(en: &str, args: &[&dyn Display]) -> String {
    let mut parts = tr(en).split("{}");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (i, part) in parts.enumerate() {
        if let Some(a) = args.get(i) {
            out += &a.to_string();
        }
        out += part;
    }
    out
}

/// Terjemahan Indonesianya, apa pun bahasa yang lagi dipakai.
pub fn indonesian(en: &str) -> &str {
    if let Some(id) = TABLE.get(en) {
        return id;
    }
    #[cfg(test)]
    MISSING.with_borrow_mut(|m| m.push(en.to_owned()));
    en
}

/// Pilih isi yang memang ditulis dua kali, seperti template.
pub fn pick<T>(english: T, indonesian: T) -> T {
    if current() == Lang::English { english } else { indonesian }
}

#[cfg(test)]
thread_local! {
    /// Kalimat yang diminta tapi belum ada terjemahannya.
    pub static MISSING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}

#[cfg(test)]
pub fn table() -> &'static [(&'static str, &'static str)] {
    indonesian::TEXTS
}
