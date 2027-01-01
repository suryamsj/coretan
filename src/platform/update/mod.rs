//! Memperbarui Coretan: cari versi baru di GitHub, ambil, lalu pasang waktu aplikasinya ditutup.
#[cfg(any(target_os = "macos", windows))]
mod fetch;
#[cfg(any(target_os = "macos", windows))]
mod install;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "nowhere.rs"]
mod install;
#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Dua-duanya cuma diganti waktu menguji pembaruan, lewat variabel lingkungan saat kompilasi.
pub const VERSION: &str = match option_env!("CORETAN_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
pub const RELEASES: &str = match option_env!("CORETAN_RELEASES") {
    Some(url) => url,
    None => concat!(env!("CARGO_PKG_REPOSITORY"), "/releases"),
};

const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// Kalau gagal, misalnya lagi nggak ada internet.
const AGAIN: Duration = Duration::from_secs(60 * 60);

/// Setelah gagal dipasang sebanyak ini, serahkan ke orangnya.
const TRIES: usize = 2;

/// Catatan versi yang pernah coba dipasang, sebaris tiap percobaan. Hilang begitu berhasil.
fn tried(dir: &Path) -> PathBuf {
    dir.join("tried")
}

fn tries(dir: &Path, version: &str) -> usize {
    let text = std::fs::read_to_string(tried(dir)).unwrap_or_default();
    text.lines().filter(|l| *l == version).count()
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Idle,
    Checking,
    /// Sudah yang terbaru.
    Current,
    /// Bagian yang sudah diambil, 0 sampai 1.
    Downloading(String, f32),
    /// Tinggal dipasang.
    Ready(String, PathBuf),
    /// Ada yang baru, tapi salinan ini harus diganti sendiri oleh orangnya.
    ByHand(String),
    Failed(String),
}

pub struct Updater {
    dir: PathBuf,
    /// Yang bakal diganti; `None` = nggak dipasang dari paket rilis, misalnya hasil `cargo run`.
    place: Option<PathBuf>,
    state: Arc<Mutex<State>>,
    checked: Option<Instant>,
}

impl Updater {
    pub fn new(data: &Path) -> Self {
        Self {
            dir: data.join("updates"),
            place: install::place(),
            state: Arc::new(Mutex::new(State::Idle)),
            checked: None,
        }
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or(State::Idle)
    }

    #[cfg(test)]
    pub fn set(&self, s: State) {
        *self.state.lock().unwrap() = s;
    }

    /// Waktunya mencari sendiri, tanpa diminta.
    pub fn is_due(&self) -> bool {
        let wait = if matches!(self.state(), State::Failed(_)) { AGAIN } else { EVERY };
        self.place.is_some() && self.checked.is_none_or(|t| t.elapsed() > wait)
    }

    /// Cari, dan kalau ada langsung ambil, di belakang layar. `wake` dipanggil tiap keadaannya berubah.
    pub fn check(&mut self, wake: impl Fn() + Send + 'static) {
        if matches!(self.state(), State::Checking | State::Downloading(..) | State::Ready(..)) {
            return;
        }
        self.checked = Some(Instant::now());
        let (dir, place, state) = (self.dir.clone(), self.place.clone(), self.state.clone());
        let tell = move |s: State| {
            if let Ok(mut now) = state.lock() {
                *now = s;
            }
            wake();
        };
        tell(State::Checking);
        std::thread::spawn(move || {
            let end = work(&dir, place.as_deref(), &tell).unwrap_or_else(State::Failed);
            tell(end);
        });
    }

    /// Pasang yang sudah siap. Dipanggil paling akhir, waktu aplikasinya mau ditutup.
    pub fn install(&self, relaunch: bool) -> Result<(), String> {
        match (self.state(), &self.place) {
            (State::Ready(version, file), Some(place)) => {
                let log = std::fs::OpenOptions::new().create(true).append(true).open(tried(&self.dir));
                let _ = log.and_then(|mut f| writeln!(f, "{version}"));
                install::run(&file, place, relaunch)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
fn work(dir: &Path, place: Option<&Path>, tell: &dyn Fn(State)) -> Result<State, String> {
    let offer = fetch::latest(RELEASES)?;
    if !fetch::is_newer(&offer.version, VERSION) {
        // Sisa pembaruan yang sudah terpasang.
        let _ = std::fs::remove_dir_all(dir);
        return Ok(State::Current);
    }
    let version = offer.version.clone();
    let free = tries(dir, &version) < TRIES;
    let Some(place) = place.filter(|p| free && install::can_replace(p)) else {
        return Ok(State::ByHand(version));
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    tell(State::Downloading(version.clone(), 0.0));
    let file = fetch::download(RELEASES, &offer, dir, &|part| {
        tell(State::Downloading(version.clone(), part));
    })?;
    Ok(State::Ready(version.clone(), install::prepare(&file, dir, place)?))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn work(_: &Path, _: Option<&Path>, _: &dyn Fn(State)) -> Result<State, String> {
    Ok(State::Idle)
}
