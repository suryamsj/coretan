//! Program kecil yang dijalankan agent: satu pesan per baris di stdin, jawabannya di stdout.
use super::{link, protocol};
use std::io::{BufRead, Write};
use std::path::Path;

pub fn run(dir: Option<&Path>) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let call = |tool: &str, args| link::call(dir, tool, args);
        if let Some(answer) = protocol::answer(&line, call) {
            writeln!(out, "{answer}")?;
            out.flush()?;
        }
    }
    Ok(())
}
