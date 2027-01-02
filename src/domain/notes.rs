//! Catatan halaman: teks biasa dengan format ala Markdown yang sederhana.
//! Yang dikenal: judul, daftar, daftar bernomor, checklist, kutipan, garis pemisah, dan tulisan
//! tebal, miring, atau dicoret.
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Block {
    Text,
    /// Tingkat 1 sampai 3.
    Heading(u8),
    Bullet,
    Number,
    Check(bool),
    Quote,
    /// Garis pemisah; seluruh barisnya jadi penanda.
    Divider,
}

/// Satu baris yang sudah dikenali jenisnya.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line<'a> {
    pub block: Block,
    /// Spasi di depannya.
    pub indent: &'a str,
    /// Penandanya, termasuk spasi sesudahnya.
    pub marker: &'a str,
    pub body: &'a str,
}

pub fn read(line: &str) -> Line<'_> {
    let rest = line.trim_start_matches([' ', '\t']);
    let indent = &line[..line.len() - rest.len()];
    let make = |block, len: usize| Line { block, indent, marker: &rest[..len], body: &rest[len..] };
    let dashes = rest.trim_end();
    if dashes.len() >= 3 && dashes.bytes().all(|b| b == b'-') {
        return make(Block::Divider, rest.len());
    }
    for (marker, block) in [
        ("- [ ] ", Block::Check(false)),
        ("- [x] ", Block::Check(true)),
        ("- [X] ", Block::Check(true)),
        ("- ", Block::Bullet),
        ("* ", Block::Bullet),
        ("> ", Block::Quote),
        ("# ", Block::Heading(1)),
        ("## ", Block::Heading(2)),
        ("### ", Block::Heading(3)),
    ] {
        if rest.starts_with(marker) {
            return make(block, marker.len());
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=4).contains(&digits) && rest[digits..].starts_with(". ") {
        return make(Block::Number, digits + 2);
    }
    make(Block::Text, 0)
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Bold,
    Italic,
    Strike,
}

impl Mark {
    fn sign(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Strike => "~~",
        }
    }

    pub fn is_on(self, look: Look) -> bool {
        match self {
            Mark::Bold => look.bold,
            Mark::Italic => look.italic,
            Mark::Strike => look.strike,
        }
    }

    fn add(self, mut look: Look) -> Look {
        match self {
            Mark::Bold => look.bold = true,
            Mark::Italic => look.italic = true,
            Mark::Strike => look.strike = true,
        }
        look
    }

    /// Letak penutupnya di `inside`, yaitu teks sesudah pembukanya.
    fn close(self, inside: &str) -> Option<usize> {
        let found = match self {
            Mark::Strike => inside.find("~~")?,
            Mark::Bold => {
                let at = inside.find("**")?;
                // Di `***a***`, bintang terdepan milik tulisan miring di dalamnya.
                at + usize::from(inside[at + 2..].starts_with('*'))
            }
            Mark::Italic => {
                let mut at = 0;
                loop {
                    at += inside[at..].find('*')?;
                    if !inside[at..].starts_with("**") {
                        break at;
                    }
                    at += 2;
                }
            }
        };
        // `2 * 3 * 4` itu perkalian, bukan tulisan miring.
        let body = &inside[..found];
        let tight = !body.starts_with(' ') && !body.ends_with(' ');
        (found > 0 && (tight || self != Mark::Italic)).then_some(found)
    }
}

/// Potongan isi baris. Tanda formatnya ikut sebagai potongan sendiri dengan `mark`, supaya
/// gabungan semua potongan selalu sama dengan aslinya.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span<'a> {
    pub text: &'a str,
    pub look: Look,
    pub mark: bool,
}

pub fn spans(body: &str) -> Vec<Span<'_>> {
    let mut out = vec![];
    split(body, Look::default(), &mut out);
    out
}

fn split<'a>(body: &'a str, look: Look, out: &mut Vec<Span<'a>>) {
    // Awal teks biasa yang belum dikeluarkan, dan letak pencariannya.
    let (mut from, mut at) = (0, 0);
    while let Some(i) = body[at..].find(['*', '~']) {
        at += i;
        let rest = &body[at..];
        let kind = [Mark::Bold, Mark::Strike, Mark::Italic].into_iter().find(|m| rest.starts_with(m.sign()));
        let Some(kind) = kind else {
            at += 1;
            continue;
        };
        let sign = kind.sign().len();
        let Some(len) = kind.close(&rest[sign..]) else {
            at += sign;
            continue;
        };
        if from < at {
            out.push(Span { text: &body[from..at], look, mark: false });
        }
        let (inner, end) = (at + sign, at + sign + len);
        out.push(Span { text: &body[at..inner], look, mark: true });
        split(&body[inner..end], kind.add(look), out);
        out.push(Span { text: &body[end..end + sign], look, mark: true });
        (from, at) = (end + sign, end + sign);
    }
    if from < body.len() {
        out.push(Span { text: &body[from..], look, mark: false });
    }
}

/// Jenis baris dan gaya tulisan di `at`.
pub fn state_at(text: &str, at: usize) -> (Block, Look) {
    let whole = lines_at(text, &(at..at));
    let line = read(&text[whole.clone()]);
    let mut pos = whole.start + line.indent.len() + line.marker.len();
    for s in spans(line.body) {
        pos += s.text.len();
        if at <= pos && !s.mark {
            return (line.block, s.look);
        }
    }
    (line.block, Look::default())
}

/// Satu baris tanpa tanda formatnya.
pub fn plain(line: &str) -> String {
    spans(read(line).body).iter().filter(|s| !s.mark).map(|s| s.text).collect()
}

/// Awal dan akhir baris-baris yang kena `range`, tanpa baris baru di ujungnya.
fn lines_at(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[range.end..].find('\n').map_or(text.len(), |i| range.end + i);
    start..end
}

/// Enter baru saja ditekan dan kursornya di `at`: teruskan daftarnya, atau sudahi kalau barisnya
/// dibiarkan kosong. Return letak kursor yang baru.
pub fn after_enter(text: &mut String, at: usize) -> Option<usize> {
    let before = text[..at].strip_suffix('\n')?;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = read(&before[start..]);
    let marker = match line.block {
        Block::Text | Block::Heading(_) | Block::Divider => return None,
        Block::Bullet | Block::Quote => line.marker.to_owned(),
        Block::Check(_) => "- [ ] ".to_owned(),
        Block::Number => {
            let n: u32 = line.marker.trim_end_matches(". ").parse().ok()?;
            format!("{}. ", n + 1)
        }
    };
    let tail = text[at..].split('\n').next().unwrap_or_default();
    if line.body.trim().is_empty() && tail.trim().is_empty() {
        text.replace_range(start..at, "");
        return Some(start);
    }
    let marker = format!("{}{marker}", line.indent);
    text.insert_str(at, &marker);
    Some(at + marker.len())
}

/// Centang atau kosongkan checklist kalau `at` ada di kotaknya.
pub fn toggle_check(text: &mut String, at: usize) -> bool {
    let whole = lines_at(text, &(at..at));
    let line = read(&text[whole.clone()]);
    let Block::Check(done) = line.block else { return false };
    let start = whole.start + line.indent.len() + 2;
    if !(start..=start + 3).contains(&at) {
        return false;
    }
    text.replace_range(start..start + 3, if done { "[ ]" } else { "[x]" });
    true
}

/// Jadikan semua baris di `range` berjenis `to`, atau kembalikan jadi teks biasa kalau semuanya
/// sudah begitu. Return pilihan yang baru.
pub fn set_block(text: &mut String, range: Range<usize>, to: Block) -> Range<usize> {
    let whole = lines_at(text, &range);
    let old = &text[whole.clone()];
    let same = |b: Block| b == to || matches!((b, to), (Block::Check(_), Block::Check(_)));
    let several = old.contains('\n');
    // Baris kosong di antara yang dipilih dibiarkan kosong.
    let counts = |l: &str| !several || !l.trim().is_empty();
    let undo = old.split('\n').filter(|l| counts(l)).all(|l| same(read(l).block));
    let mut number = 0;
    let new: Vec<String> = old
        .split('\n')
        .map(|l| {
            if !counts(l) {
                return l.to_owned();
            }
            let line = read(l);
            number += 1;
            let marker = match to {
                _ if undo => String::new(),
                Block::Text | Block::Divider => String::new(),
                Block::Quote => "> ".into(),
                Block::Heading(level) => "#".repeat(level.into()) + " ",
                Block::Bullet => "- ".into(),
                Block::Number => format!("{number}. "),
                Block::Check(_) => "- [ ] ".into(),
            };
            format!("{}{marker}{}", line.indent, line.body)
        })
        .collect();
    let new = new.join("\n");
    let end = whole.start + new.len();
    // Jarak ke ujung baris tetap, karena yang berubah cuma bagian depannya.
    let cursor = end.saturating_sub(whole.end - range.end).max(whole.start);
    text.replace_range(whole.clone(), &new);
    if range.is_empty() { cursor..cursor } else { whole.start..end }
}

/// Beri gaya ke pilihan, atau lepaskan kalau sudah. Tanpa pilihan, yang kena kata di kursornya.
/// Return pilihan yang baru.
pub fn toggle_mark(text: &mut String, range: Range<usize>, mark: Mark) -> Range<usize> {
    let letter = |c: char| c.is_alphanumeric();
    let (start, end) = if range.is_empty() {
        let before = text[..range.start].trim_end_matches(letter).len();
        let after = text.len() - text[range.end..].trim_start_matches(letter).len();
        (before, after)
    } else {
        // Spasi di ujung nggak ikut.
        let picked = &text[range.clone()];
        let start = range.start + (picked.len() - picked.trim_start().len());
        (start, start + picked.trim().len())
    };
    // Gaya nggak bisa menyeberang baris.
    if text[start..end].contains('\n') {
        return range;
    }
    let sign = mark.sign();
    let n = sign.len();
    let star = sign.as_bytes()[0] as char;
    // Jumlah tanda yang mengapit: 1 = miring, 2 = tebal, 3 = dua-duanya.
    let wears = |count: usize| match mark {
        Mark::Italic => count % 2 == 1,
        _ => count >= 2,
    };
    let ahead = |s: &str| s.len() - s.trim_start_matches(star).len();
    let behind = |s: &str| s.len() - s.trim_end_matches(star).len();
    if wears(behind(&text[..start])) && wears(ahead(&text[end..])) {
        text.replace_range(end..end + n, "");
        text.replace_range(start - n..start, "");
        return if range.is_empty() { range.start - n..range.start - n } else { start - n..end - n };
    }
    let inner = &text[start..end];
    if inner.len() > n * 2 && wears(ahead(inner)) && wears(behind(inner)) {
        text.replace_range(end - n..end, "");
        text.replace_range(start..start + n, "");
        return start..end - n * 2;
    }
    text.insert_str(end, sign);
    text.insert_str(start, sign);
    if range.is_empty() { range.start + n..range.start + n } else { start + n..end + n }
}

/// Judul makin kecil tiap diklik, lalu kembali jadi teks biasa.
pub fn next_heading(now: Block) -> Block {
    match now {
        Block::Heading(level @ 1..=2) => Block::Heading(level + 1),
        Block::Heading(_) => Block::Text,
        _ => Block::Heading(1),
    }
}

/// Satu tingkat menjorok di daftar.
const STEP: &str = "    ";

/// Jorokkan baris-baris di `range`, atau tarik balik. Return pilihan yang baru.
pub fn indent(text: &mut String, range: Range<usize>, back: bool) -> Range<usize> {
    let whole = lines_at(text, &range);
    let (mut start, mut end) = (range.start, range.end);
    let mut at = whole.start;
    let mut new = vec![];
    for line in text[whole.clone()].split('\n') {
        let next = at + line.len() + 1;
        // Yang dibuang paling banyak satu tingkat.
        let extra = line.bytes().take(STEP.len()).take_while(|b| *b == b' ').count();
        let extra = if line.starts_with('\t') { 1 } else { extra };
        if back {
            new.push(line[extra..].to_owned());
            // Kursor yang ada di dalam spasinya berhenti di awal baris.
            start -= extra.min(range.start.saturating_sub(at));
            end -= extra.min(range.end.saturating_sub(at));
        } else if line.is_empty() && whole.len() > line.len() {
            new.push(String::new());
        } else {
            new.push(format!("{STEP}{line}"));
            start += if range.start >= at { STEP.len() } else { 0 };
            end += if range.end >= at { STEP.len() } else { 0 };
        }
        at = next;
    }
    text.replace_range(whole, &new.join("\n"));
    start..end
}

/// Backspace di awal isi baris melepas penandanya sekaligus. Return letak kursor yang baru.
pub fn drop_marker(text: &mut String, at: usize) -> Option<usize> {
    let whole = lines_at(text, &(at..at));
    let line = read(&text[whole.clone()]);
    let start = whole.start + line.indent.len();
    let hit = !line.marker.is_empty() && line.block != Block::Divider && at == start + line.marker.len();
    hit.then(|| {
        text.replace_range(start..at, "");
        start
    })
}

/// Garis pemisah di bawah baris `at`, dengan kursor di baris sesudahnya.
pub fn add_divider(text: &mut String, at: usize) -> usize {
    let whole = lines_at(text, &(at..at));
    let blank = text[whole.clone()].trim().is_empty();
    let new = if blank { "---\n" } else { "\n---\n" };
    let start = if blank { whole.start } else { whole.end };
    text.replace_range(start..whole.end, new);
    start + new.len()
}
