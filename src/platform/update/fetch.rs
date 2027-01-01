//! Membaca `update.json` di rilis terbaru, lalu mengambil paketnya.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const PACKAGE: &str = if cfg!(windows) { "Coretan-windows-setup.exe" } else { "Coretan-mac.dmg" };

const LARGEST: u64 = 300 << 20;

#[derive(Deserialize, Clone, Debug)]
struct Package {
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[cfg_attr(windows, serde(rename = "windows"))]
    #[cfg_attr(not(windows), serde(rename = "mac"))]
    package: Package,
}

#[derive(Debug)]
pub struct Offer {
    pub version: String,
    package: Package,
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('.').map(|p| p.bytes().all(|b| b.is_ascii_digit()).then(|| p.parse().ok())?);
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

/// Yang lebih tua atau yang nomornya aneh nggak pernah dipasang.
pub fn is_newer(offered: &str, have: &str) -> bool {
    matches!((numbers(offered), numbers(have)), (Some(a), Some(b)) if a > b)
}

fn agent(base: &str) -> ureq::Agent {
    let tls =
        TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let wait = Some(Duration::from_secs(30));
    ureq::Agent::config_builder()
        .tls_config(tls)
        // Yang bukan https cuma server percobaan di komputer sendiri.
        .https_only(base.starts_with("https://"))
        .user_agent("Coretan")
        .timeout_resolve(wait)
        .timeout_connect(wait)
        .timeout_recv_response(wait)
        .timeout_per_read(wait)
        .build()
        .new_agent()
}

fn get(base: &str, path: &str, most: u64) -> Result<impl Read + use<>, String> {
    let r = agent(base).get(format!("{base}/{path}")).call().map_err(|e| e.to_string())?;
    Ok(r.into_body().into_with_config().limit(most).reader())
}

pub fn latest(base: &str) -> Result<Offer, String> {
    let mut text = String::new();
    get(base, "latest/download/update.json", 64 << 10)?
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    // Nomornya dipakai di alamat dan nama file, jadi bentuknya harus pasti.
    if numbers(&m.version).is_none() || m.package.size > LARGEST {
        return Err("update.json".into());
    }
    Ok(Offer { version: m.version, package: m.package })
}

fn digest(file: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut f = File::open(file)?;
    let mut part = vec![0; 1 << 16];
    loop {
        match f.read(&mut part)? {
            0 => break,
            n => hash.update(&part[..n]),
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Ambil paketnya ke `dir`. Yang dikembalikan sudah pasti utuh dan sama dengan yang dirilis.
pub fn download(base: &str, offer: &Offer, dir: &Path, progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
    let Offer { version, package } = offer;
    let file = dir.join(format!("{version}-{PACKAGE}"));
    let right = |f: &Path| digest(f).is_ok_and(|d| d.eq_ignore_ascii_case(&package.sha256));
    if right(&file) {
        return Ok(file);
    }
    // Dua jendela bisa mengambil bersamaan, jadi masing-masing menulis ke filenya sendiri.
    let tmp = dir.join(format!("{version}-{}.part", std::process::id()));
    let copy = || -> Result<(), String> {
        let mut from = get(base, &format!("download/v{version}/{PACKAGE}"), package.size + 1)?;
        let mut to = File::create(&tmp).map_err(|e| e.to_string())?;
        let (mut part, mut done, mut told) = (vec![0; 1 << 16], 0u64, 0);
        loop {
            let n = from.read(&mut part).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            to.write_all(&part[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            let percent = done * 100 / package.size.max(1);
            if percent != told {
                told = percent;
                progress(percent as f32 / 100.0);
            }
        }
        to.sync_all().map_err(|e| e.to_string())
    };
    let done = copy().and_then(|()| match right(&tmp) {
        true => fs::rename(&tmp, &file).map_err(|e| e.to_string()),
        false => Err(crate::lang::tr("The download was damaged").into()),
    });
    if let Err(e) = done {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(file)
}
