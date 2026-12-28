//! Lapisan dalam nggak boleh kenal lapisan luarnya. Aturannya dijelaskan di CONTRIBUTING.md.
use std::path::{Path, PathBuf};

/// Modul, dan modul lain yang boleh dipakainya.
const ALLOWED: &[(&str, &[&str])] = &[
    ("domain", &[]),
    ("command", &[]),
    ("agent", &[]),
    ("lang", &[]),
    ("render", &["domain"]),
    ("editor", &["domain", "render", "lang"]),
    ("formats", &["domain", "render", "lang"]),
    ("templates", &["domain", "formats", "lang"]),
    ("platform", &["domain", "command", "lang"]),
    ("ui", &["domain", "render", "lang"]),
    (
        "app",
        &["domain", "command", "agent", "render", "editor", "formats", "templates", "platform", "ui", "lang"],
    ),
];

fn sources(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        std::fs::read_dir(path).unwrap().for_each(|e| sources(&e.unwrap().path(), out));
    } else {
        out.push(path.to_owned());
    }
}

#[test]
fn layers_only_depend_inwards() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (layer, allowed) in ALLOWED {
        let mut files = vec![];
        let dir = src.join(layer);
        sources(&if dir.is_dir() { dir } else { src.join(format!("{layer}.rs")) }, &mut files);
        assert!(!files.is_empty(), "{layer}");
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for used in text.split("crate::").skip(1) {
                let name: String = used.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                assert!(
                    name == *layer || allowed.contains(&name.as_str()),
                    "{} memakai crate::{name}",
                    f.display()
                );
            }
        }
    }
}
