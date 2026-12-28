//! Sambungan lokal antara `coretan mcp` dan jendela Coretan: satu panggilan per sambungan.
//!
//! Alamatnya cuma 127.0.0.1, dan tiap panggilan harus membawa kunci acak dari file di folder data
//! aplikasi. Jadi komputer lain dan halaman web nggak bisa ikut masuk.
use super::Reply;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const FILE: &str = "agent.json";
/// Selama ini jendelanya boleh menunggu orangnya selesai menggeser atau mengetik.
const PATIENCE: Duration = Duration::from_secs(25);
/// Sedikit lebih lama, supaya jawaban "masih sibuk" sempat sampai.
const REPLY: Duration = Duration::from_secs(30);
const QUICK: Duration = Duration::from_secs(5);
const LARGEST: u64 = 16 * 1024 * 1024;
const MOST: usize = 16;

const CLOSED: &str = "Coretan is not open, or it does not let AI agents in. Ask the person to open Coretan and turn on Settings > AI agents, then try again.";
const BUSY: &str = "Coretan did not answer in time. The person may be in the middle of dragging or typing. Nothing was changed; try again in a moment.";

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Address {
    port: u16,
    key: String,
}

/// Panggilan yang menunggu dikerjakan di thread antarmuka.
pub struct Call {
    pub tool: String,
    pub args: Value,
    until: Instant,
    answer: Sender<Reply>,
}

impl Call {
    /// Agent-nya sudah menyerah, jadi jangan dikerjakan lagi.
    pub fn expired(&self) -> bool {
        Instant::now() >= self.until
    }

    pub fn answer(self, r: Reply) {
        let _ = self.answer.send(r);
    }
}

/// Pintu masuk untuk agent. Tertutup sendiri begitu dibuang.
pub struct Host {
    calls: Receiver<Call>,
    file: PathBuf,
    address: Address,
    stop: Arc<AtomicBool>,
}

fn random_key() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Cuma bisa dibaca pemiliknya.
fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&tmp)?.write_all(text.as_bytes())?;
    fs::rename(tmp, path)
}

fn read_address(file: &Path) -> Option<Address> {
    serde_json::from_str(&fs::read_to_string(file).ok()?).ok()
}

impl Host {
    /// `wake` dipanggil tiap ada panggilan baru, dari thread lain.
    pub fn start(dir: &Path, wake: impl Fn() + Send + Sync + 'static) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = Address { port: listener.local_addr()?.port(), key: random_key()? };
        let (send, calls) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (key, stopped, wake) = (address.key.clone(), stop.clone(), Arc::new(wake));
        let open = Arc::new(AtomicUsize::new(0));
        std::thread::Builder::new().name("agents".into()).spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                if open.load(Ordering::Relaxed) >= MOST {
                    continue;
                }
                let (key, send, wake, open) = (key.clone(), send.clone(), wake.clone(), open.clone());
                open.fetch_add(1, Ordering::Relaxed);
                std::thread::spawn(move || {
                    let _ = serve(stream, &key, &send, &*wake);
                    open.fetch_sub(1, Ordering::Relaxed);
                });
            }
        })?;
        let host = Self { calls, file: dir.join(FILE), address, stop };
        host.claim()?;
        Ok(host)
    }

    /// Agent berikutnya masuk ke jendela ini, bukan ke jendela Coretan yang lain.
    pub fn claim(&self) -> io::Result<()> {
        if read_address(&self.file).as_ref() == Some(&self.address) {
            return Ok(());
        }
        write_private(&self.file, &serde_json::to_string(&self.address)?)
    }

    pub fn take(&self) -> Vec<Call> {
        self.calls.try_iter().collect()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Bangunkan thread yang lagi menunggu sambungan supaya bisa selesai.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.address.port));
        if read_address(&self.file).as_ref() == Some(&self.address) {
            let _ = fs::remove_file(&self.file);
        }
    }
}

/// Bandingkan seluruhnya, supaya lamanya nggak membocorkan bagian yang sudah benar.
fn same_key(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn serve(stream: TcpStream, key: &str, send: &Sender<Call>, wake: &dyn Fn()) -> io::Result<()> {
    stream.set_read_timeout(Some(QUICK))?;
    stream.set_write_timeout(Some(QUICK))?;
    let mut out = stream.try_clone()?;
    let mut input = BufReader::new(stream);
    let mut line = String::new();
    input.by_ref().take(256).read_line(&mut line)?;
    if !same_key(line.trim_end(), key) {
        return Ok(());
    }
    line.clear();
    input.take(LARGEST).read_line(&mut line)?;
    let (tool, args): (String, Value) = serde_json::from_str(&line)?;
    let (answer, answered) = channel();
    let _ = send.send(Call { tool, args, until: Instant::now() + PATIENCE, answer });
    wake();
    let r = answered.recv_timeout(REPLY).unwrap_or_else(|_| Reply::error(BUSY));
    writeln!(out, "{}", json!([r.content, r.failed]))
}

/// Program yang dijalankan agent. Di Mac dan Linux berupa jalan pintas di folder data yang
/// diperbarui tiap Coretan dibuka, jadi perintahnya tetap berlaku walau aplikasinya dipindah.
/// Di Windows bikin jalan pintas butuh izin khusus, jadi dipakai alamat aslinya.
pub fn program(dir: Option<&Path>) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| "coretan".into());
    #[cfg(unix)]
    if let Some(dir) = dir {
        let link = dir.join("coretan-mcp");
        let current = || fs::read_link(&link).is_ok_and(|to| to == exe);
        if !current() {
            let tmp = dir.join(format!("coretan-mcp.{}.tmp", std::process::id()));
            let _ = fs::remove_file(&tmp);
            let _ = std::os::unix::fs::symlink(&exe, &tmp).and_then(|()| fs::rename(&tmp, &link));
        }
        if current() {
            return link;
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
    exe
}

/// Dari sisi agent.
pub fn call(dir: Option<&Path>, tool: &str, args: Value) -> Reply {
    let Some(address) = dir.and_then(|d| read_address(&d.join(FILE))) else { return Reply::error(CLOSED) };
    let to = SocketAddr::from((Ipv4Addr::LOCALHOST, address.port));
    let Ok(stream) = TcpStream::connect_timeout(&to, QUICK) else { return Reply::error(CLOSED) };
    let ask = || -> io::Result<Reply> {
        stream.set_read_timeout(Some(REPLY + QUICK))?;
        let mut out = &stream;
        out.write_all(format!("{}\n{}\n", address.key, json!([tool, args])).as_bytes())?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line)?;
        let (content, failed) = serde_json::from_str(&line)?;
        Ok(Reply { content, failed })
    };
    ask().unwrap_or_else(|_| Reply::error(BUSY))
}
