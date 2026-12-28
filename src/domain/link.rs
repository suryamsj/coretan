//! Tautan sebuah elemen: ke halaman lain di dokumen, atau ke alamat web.
use super::{Element, Page};
use serde::{Deserialize, Serialize};

/// Tujuan sebuah elemen kalau dibuka.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Goto {
    Web(String),
    /// Nomor halaman, mulai dari 0.
    Page(usize),
}

impl Goto {
    /// Tujuannya jelas dan aman dibuka. Dokumen bisa datang dari orang lain, jadi alamat selain
    /// web dan email (misalnya `file:` atau `javascript:`) ditolak.
    pub fn usable(&self, pages: usize) -> bool {
        match self {
            Goto::Web(s) => web_address(s).is_some(),
            Goto::Page(n) => *n < pages,
        }
    }
}

/// Alamat lengkap dari yang diketik orangnya; `contoh.com` jadi `https://contoh.com`.
pub fn web_address(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"].iter().any(|p| lower.starts_with(p) && s.len() > p.len()) {
        return Some(s.into());
    }
    // `localhost:3000` juga punya titik dua, tapi yang di belakangnya nomor port.
    let port = |rest: &str| rest.starts_with(|c: char| c.is_ascii_digit());
    let scheme = s.split_once(':').is_some_and(|(before, rest)| !before.contains('/') && !port(rest));
    let host = s.split(['/', ':', '?', '#']).next().unwrap_or_default();
    let named = host == "localhost" || host.split('.').count() > 1 && host.split('.').all(|p| !p.is_empty());
    (!scheme && named).then(|| format!("https://{s}"))
}

/// Halaman `gone` dihapus: tautan ke sana ikut hilang, sisanya digeser.
pub fn forget_page(pages: &mut [Page], gone: usize) {
    let links = pages.iter_mut().flat_map(|p| &mut p.elements).map(|e: &mut Element| &mut e.link);
    for link in links {
        match link {
            Some(Goto::Page(n)) if *n == gone => *link = None,
            Some(Goto::Page(n)) if *n > gone => *n -= 1,
            _ => {}
        }
    }
}
