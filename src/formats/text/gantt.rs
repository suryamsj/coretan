//! Mermaid `gantt`.
use super::cannot_read;
use super::names::label;
use crate::domain::{Date, Element, Gantt, Kind, MAX_DAYS, MAX_TASKS, ShapeKind, Style, Task};
use crate::lang::{Lang, current, trf};
use egui::{Pos2, Rect};

/// Selesainya ditulis sebagai lama atau tanggal; yang tanggal baru bisa dihitung setelah mulainya ketemu.
enum Until {
    Days(u32),
    Date(Date),
    Start(String),
}

struct Entry {
    id: String,
    /// Nama-nama yang ditunggu.
    after: Vec<String>,
    /// Tanggal mulainya ditulis.
    dated: bool,
    until: Until,
    line: usize,
}

/// Urutan tahun, bulan, dan hari di `dateFormat`.
fn order(format: &str) -> Option<[usize; 3]> {
    let mut at = ['Y', 'M', 'D'].map(|c| (format.find(c), c));
    if at.iter().any(|a| a.0.is_none()) {
        return None;
    }
    at.sort();
    Some(['Y', 'M', 'D'].map(|c| at.iter().position(|a| a.1 == c).unwrap_or(0)))
}

fn date(s: &str, order: [usize; 3]) -> Option<Date> {
    // Jamnya diabaikan; satuan terkecil di sini hari.
    let s = s.split([' ', 'T']).next()?;
    let n: Vec<u32> = s.split(['-', '/', '.']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d] = order.map(|i| n.get(i).copied());
    let y = y? as i32;
    Date::new(if y < 100 { 2000 + y } else { y }, m?, d?).filter(|_| n.len() == 3)
}

/// `30d`, `2w`, `36h`. Yang kurang dari sehari dibulatkan ke atas.
fn days(s: &str) -> Option<u32> {
    let at = s.find(|c: char| c.is_ascii_alphabetic())?;
    let n: f32 = s[..at].trim().parse().ok().filter(|n: &f32| *n >= 0.0)?;
    let unit = match &s[at..] {
        "ms" => 1.0 / 86_400_000.0,
        "s" => 1.0 / 86_400.0,
        "m" => 1.0 / 1440.0,
        "h" => 1.0 / 24.0,
        "d" => 1.0,
        "w" => 7.0,
        "M" => 30.0,
        "y" => 365.0,
        _ => return None,
    };
    Some((n * unit).ceil().min(MAX_DAYS as f32) as u32)
}

pub fn read(lines: &[(usize, String)]) -> Result<(String, Gantt), String> {
    let mut title = String::new();
    let mut g = Gantt { indonesian: current() == Lang::Indonesian, ..Gantt::default() };
    let mut entries: Vec<Option<Entry>> = vec![];
    let mut form = [0, 1, 2];
    for (n, line) in lines {
        let s = line.trim().trim_end_matches(';');
        let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        match word {
            "title" => title = label(rest),
            "dateFormat" => form = order(rest).ok_or_else(|| cannot_read(*n, line))?,
            "excludes" => g.workdays |= rest.to_lowercase().contains("weekend"),
            "section" => {
                g.tasks.push(Task::section(label(rest)));
                entries.push(None);
            }
            "axisFormat" | "tickInterval" | "todayMarker" | "includes" | "inclusiveEndDates" | "topAxis"
            | "weekday" | "weekend" | "click" | "accTitle:" | "accDescr:" | "displayMode" => {}
            _ => {
                let (task, entry) = task(s, form, *n).ok_or_else(|| cannot_read(*n, line))?;
                g.tasks.push(task);
                entries.push(Some(entry));
            }
        }
    }
    if g.tasks.len() > MAX_TASKS {
        return Err(trf("This has {} shapes. The limit is {}.", &[&g.tasks.len(), &MAX_TASKS]));
    }
    link(&mut g, &entries)?;
    Ok((title, g))
}

/// `Nama :crit, done, id, mulai, selesai`; semuanya kecuali yang terakhir boleh nggak ada.
fn task(s: &str, form: [usize; 3], line: usize) -> Option<(Task, Entry)> {
    let (name, rest) = s.split_once(':')?;
    let mut t = Task::new(label(name), Date::today(), 1);
    let mut parts: Vec<&str> = rest.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    let mut milestone = false;
    while let Some(tag) = parts.first() {
        match *tag {
            "done" => t.done = 100,
            "active" => t.done = t.done.max(50),
            "crit" => t.critical = true,
            "milestone" => milestone = true,
            "vert" => {}
            _ => break,
        }
        parts.remove(0);
    }
    let (id, start, end) = match parts[..] {
        [end] => ("", "", end),
        [start, end] => ("", start, end),
        [id, start, end] => (id, start, end),
        _ => return None,
    };
    let mut after = vec![];
    let mut dated = false;
    if let Some(list) = start.strip_prefix("after ") {
        after = list.split_whitespace().map(str::to_owned).collect();
    } else if !start.is_empty() {
        t.start = date(start, form)?;
        dated = true;
    }
    let until = match end.strip_prefix("until ") {
        Some(id) => Until::Start(id.trim().to_owned()),
        None => days(end).map(Until::Days).or_else(|| Some(Until::Date(date(end, form)?)))?,
    };
    // Tonggak selalu satu titik, berapa pun lama yang ditulis.
    let until = if milestone { Until::Days(0) } else { until };
    Some((t, Entry { id: id.to_owned(), after, dated, until, line }))
}

/// Sambungkan `after`, lalu ubah tanggal selesai jadi lama.
fn link(g: &mut Gantt, entries: &[Option<Entry>]) -> Result<(), String> {
    let find = |id: &str| entries.iter().position(|e| e.as_ref().is_some_and(|e| e.id == id));
    for (i, e) in entries.iter().enumerate() {
        if let Some(Entry { until: Until::Days(n), .. }) = e {
            g.tasks[i].days = *n;
        }
    }
    let mut last = None;
    for (i, e) in entries.iter().enumerate() {
        let Some(e) = e else { continue };
        let mut waits = vec![];
        for id in &e.after {
            let missing = || trf("Line {}: there is no task called \"{}\"", &[&e.line, id]);
            waits.push(find(id).ok_or_else(missing)?);
        }
        if waits.is_empty() && !e.dated {
            // Tanpa tanggal mulai: menyambung pekerjaan sebelumnya.
            waits.extend(last);
        }
        // Kalau menunggu beberapa, yang dicatat cuma yang selesai paling akhir.
        g.tasks[i].after = waits.first().copied();
        g.settle();
        g.tasks[i].after = waits.into_iter().max_by_key(|w| g.end(&g.tasks[*w]));
        g.settle();
        last = Some(i);
    }
    for (i, e) in entries.iter().enumerate() {
        let Some(e) = e else { continue };
        let to = match &e.until {
            Until::Days(_) => continue,
            Until::Date(to) => *to,
            Until::Start(id) => {
                let missing = || trf("Line {}: there is no task called \"{}\"", &[&e.line, id]);
                g.tasks[find(id).ok_or_else(missing)?].start
            }
        };
        g.tasks[i].days = g.days_until(g.tasks[i].start, to).max(1);
        g.settle();
    }
    Ok(())
}

pub fn element(title: &str, g: &Gantt, look: &Style) -> Element {
    let style = Style { font: look.font, sketch: look.sketch, font_size: 16.0, ..Style::default() };
    // Tingginya disesuaikan sendiri begitu masuk halaman.
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 200.0));
    let kind = Kind::Shape { shape: ShapeKind::Gantt, rect, wrap: false };
    let mut page =
        crate::domain::Page { elements: vec![Element::new(1, style, title, kind)], ..Default::default() };
    page.elements[0].gantt = Some(g.clone());
    page.settle_charts();
    page.elements.remove(0)
}
