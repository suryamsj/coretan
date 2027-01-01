//! Mengganti Coretan yang terpasang dengan yang baru.
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(windows)]
pub use win::*;

#[cfg(target_os = "macos")]
mod mac {
    use super::{Command, Path, PathBuf};
    use std::fs;

    /// Coretan.app yang lagi jalan.
    pub fn place() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
        let app = exe.ancestors().nth(3)?;
        let inside = exe.strip_prefix(app).ok()? == Path::new("Contents/MacOS/coretan");
        // Dibuka langsung dari .dmg, atau macOS menjalankan salinan sementaranya.
        let temporary =
            app.starts_with("/Volumes") || app.components().any(|c| c.as_os_str() == "AppTranslocation");
        (inside && app.extension().is_some_and(|e| e == "app") && !temporary).then(|| app.to_owned())
    }

    fn beside(app: &Path, what: &str) -> PathBuf {
        app.with_file_name(format!(".Coretan-{what}-{}.app", std::process::id()))
    }

    /// Foldernya boleh ditulisi, misalnya bukan akun tamu.
    pub fn can_replace(app: &Path) -> bool {
        let test = beside(app, "test");
        fs::create_dir(&test).and_then(|()| fs::remove_dir(&test)).is_ok()
    }

    fn tool(program: &str, args: &[&Path]) -> Result<(), String> {
        let out = Command::new(program).args(args).output().map_err(|e| e.to_string())?;
        match out.status.success() {
            true => Ok(()),
            false => Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim())),
        }
    }

    /// Keluarkan aplikasinya dari .dmg sekarang, supaya memasangnya nanti cuma ganti nama.
    pub fn prepare(dmg: &Path, dir: &Path, _: &Path) -> Result<PathBuf, String> {
        let id = std::process::id();
        let (disk, app) = (dir.join(format!("disk-{id}")), dir.join(format!("new-{id}.app")));
        let _ = fs::remove_dir_all(&app);
        fs::create_dir_all(&disk).map_err(|e| e.to_string())?;
        let p = Path::new;
        let flags = [p("attach"), p("-quiet"), p("-nobrowse"), p("-readonly"), p("-mountpoint"), &disk, dmg];
        tool("/usr/bin/hdiutil", &flags)?;
        let copied = tool("/usr/bin/ditto", &[&disk.join("Coretan.app"), &app]);
        let _ = tool("/usr/bin/hdiutil", &[p("detach"), p("-quiet"), p("-force"), &disk]);
        let _ = fs::remove_dir(&disk);
        copied?;
        tool("/usr/bin/codesign", &[p("--verify"), p("--deep"), p("--strict"), &app])?;
        Ok(app)
    }

    /// Yang lama baru dibuang setelah yang baru ada di tempatnya.
    pub fn swap(new: &Path, app: &Path) -> Result<(), String> {
        let (fresh, old) = (beside(app, "new"), beside(app, "old"));
        if fs::rename(new, &fresh).is_err() {
            // Beda disk.
            tool("/usr/bin/ditto", &[new, &fresh]).inspect_err(|_| drop(fs::remove_dir_all(&fresh)))?;
        }
        let swapped = fs::rename(app, &old)
            .and_then(|()| fs::rename(&fresh, app).inspect_err(|_| drop(fs::rename(&old, app))));
        let _ = fs::remove_dir_all(if swapped.is_ok() { &old } else { &fresh });
        swapped.map_err(|e| e.to_string())
    }

    pub fn run(new: &Path, app: &Path, relaunch: bool) -> Result<(), String> {
        let swapped = swap(new, app);
        if relaunch {
            // Tunggu yang ini benar-benar selesai, supaya yang baru dianggap satu-satunya jendela.
            // Kalau gagal diganti, yang lama dibuka lagi.
            const WAIT: &str =
                r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open -n "$2""#;
            let id = std::process::id().to_string();
            let sh = Command::new("/bin/sh").args(["-c", WAIT, "coretan", &id]).arg(app).spawn();
            sh.map_err(|e| e.to_string())?;
        }
        swapped
    }
}

#[cfg(windows)]
mod win {
    use super::{Command, Path, PathBuf};

    /// Folder pasangan installer; salinan yang dipindah sendiri nggak punya pencopotnya.
    pub fn place() -> Option<PathBuf> {
        let dir = std::env::current_exe().ok()?.parent()?.to_owned();
        dir.join("unins000.exe").is_file().then_some(dir)
    }

    pub fn can_replace(_: &Path) -> bool {
        true
    }

    pub fn prepare(setup: &Path, _: &Path, _: &Path) -> Result<PathBuf, String> {
        Ok(setup.to_owned())
    }

    /// Installer-nya menutup sisa proses Coretan (misalnya yang dipakai AI agent), lalu mengganti
    /// filenya. Foldernya diingat dari pemasangan pertama.
    pub fn run(setup: &Path, _: &Path, relaunch: bool) -> Result<(), String> {
        let (show, again) =
            if relaunch { ("/SILENT", "/relaunch=1") } else { ("/VERYSILENT", "/relaunch=0") };
        let args = [show, again, "/SUPPRESSMSGBOXES", "/NORESTART", "/FORCECLOSEAPPLICATIONS"];
        Command::new(setup).args(args).spawn().map(drop).map_err(|e| e.to_string())
    }
}
