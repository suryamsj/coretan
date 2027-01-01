use super::fetch::{PACKAGE, download, is_newer, latest};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

/// Server kecil dengan susunan alamat yang sama dengan halaman Releases.
fn serve(json: String, package: Vec<u8>) -> String {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", door.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in door.incoming() {
            let mut s = s.unwrap();
            let mut lines = BufReader::new(s.try_clone().unwrap()).lines().map_while(Result::ok);
            let first = lines.next().unwrap_or_default();
            lines.by_ref().take_while(|l| !l.is_empty()).for_each(drop);
            let path = first.split(' ').nth(1).unwrap_or_default();
            let (code, body) = match path {
                "/latest/download/update.json" => ("200 OK", json.as_bytes()),
                p if p == format!("/download/v9.8.7/{PACKAGE}") => ("200 OK", &package[..]),
                _ => ("404 Not Found", &b""[..]),
            };
            let head =
                format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(head.as_bytes()).and_then(|()| s.write_all(body));
        }
    });
    base
}

fn manifest(version: &str, size: usize, of: &[u8]) -> String {
    let sum: String = Sha256::digest(of).iter().map(|b| format!("{b:02x}")).collect();
    let p = serde_json::json!({ "size": size, "sha256": sum });
    serde_json::json!({ "version": version, "mac": p, "windows": p }).to_string()
}

#[test]
fn only_newer_versions_count() {
    assert!(is_newer("0.1.1", "0.1.0") && is_newer("0.10.0", "0.9.9") && is_newer("1.0.0", "0.99.99"));
    for v in ["0.1.0", "0.0.9", "0.2", "0.2.0.1", "0.2.0-beta", "v0.2.0", "+1.0.0", "../../x", ""] {
        assert!(!is_newer(v, "0.1.0"), "{v}");
    }
}

#[test]
fn downloads_only_what_was_released() {
    let dir = std::env::temp_dir().join(format!("coretan-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();

    let base = serve(manifest("9.8.7", data.len(), b"lain"), data.clone());
    let offer = latest(&base).unwrap();
    assert!(download(&base, &offer, &dir, &|_| ()).is_err(), "isinya beda");
    let base = serve(manifest("9.8.7", 1000, &data), data.clone());
    assert!(download(&base, &latest(&base).unwrap(), &dir, &|_| ()).is_err(), "lebih besar dari katanya");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "yang rusak dibuang");

    let base = serve(manifest("9.8.7", data.len(), &data), data.clone());
    let seen = std::cell::RefCell::new(vec![]);
    let offer = latest(&base).unwrap();
    let file = download(&base, &offer, &dir, &|p| seen.borrow_mut().push(p)).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), data);
    assert!(seen.borrow().is_sorted() && seen.borrow().last() == Some(&1.0));
    // Yang sudah ada nggak diambil dua kali.
    seen.borrow_mut().clear();
    assert_eq!(download(&base, &offer, &dir, &|p| seen.borrow_mut().push(p)).unwrap(), file);
    assert!(seen.borrow().is_empty());

    assert!(latest(&serve(manifest("../9.8.7", 1, b""), vec![])).is_err());
    assert!(latest(&serve("bukan json".into(), vec![])).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Lewat internet sungguhan: TLS, sertifikat sistem, dan pengalihan alamat GitHub.
#[test]
#[ignore = "butuh internet"]
fn github_answers() {
    eprintln!("{:?}", latest(super::RELEASES));
}

#[cfg(target_os = "macos")]
#[test]
fn a_failed_swap_keeps_the_old_app() {
    use super::install::swap;
    let dir = std::env::temp_dir().join(format!("coretan-swap-{}", std::process::id()));
    let (app, new) = (dir.join("Coretan.app"), dir.join("lain/new.app"));
    for (d, text) in [(&app, "lama"), (&new, "baru")] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("isi"), text).unwrap();
    }
    let inside = || std::fs::read_to_string(app.join("isi")).unwrap();
    assert!(swap(&dir.join("nggak-ada.app"), &app).is_err());
    assert_eq!(inside(), "lama");
    swap(&new, &app).unwrap();
    assert_eq!(inside(), "baru");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left.len(), 2, "{left:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn gives_up_after_failing_twice() {
    let dir = std::env::temp_dir().join(format!("coretan-tries-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(super::tries(&dir, "9.8.7"), 0);
    std::fs::write(super::tried(&dir), "9.8.6\n9.8.7\n9.8.7\n").unwrap();
    assert!(super::tries(&dir, "9.8.7") >= super::TRIES && super::tries(&dir, "9.8.6") < super::TRIES);
    std::fs::remove_dir_all(dir).unwrap();
}
