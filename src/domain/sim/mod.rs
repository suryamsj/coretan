//! Simulasi beban: peran tiap komponen, jaringan yang dibaca dari diagram, dan mesinnya.
mod compare;
mod engine;
mod limit;
mod meter;

pub use compare::{Figures, MEASURED, Verdict, judge, measure};
pub use engine::{Engine, Level, NodeState};
pub use limit::{HIGHEST, Limit, limit};
pub use meter::Stats;

use super::brand::{Brand, BrandGroup};
use super::element::{Element, Id};
use super::shape::ShapeKind;
use super::style::Head;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

labeled_enum!(Role {
    Client => "Client",
    Balancer => "Load balancer",
    Cdn => "CDN",
    Limiter => "Rate limiter",
    Service => "Service",
    Cache => "Cache",
    Database => "Database",
    Queue => "Queue",
    Worker => "Worker",
    External => "Outside service",
});

/// Cara kerja satu komponen saat disimulasikan.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sim {
    pub role: Role,
    /// Berapa salinan yang jalan.
    pub copies: u32,
    /// Yang bisa dikerjakan satu salinan pada saat bersamaan.
    pub slots: u32,
    /// Rata-rata lama kerjanya sendiri, dalam milidetik.
    pub ms: f32,
    /// Bagian yang ketemu di cache, 0..1.
    pub hit: f32,
    /// Yang boleh antre sebelum sisanya ditolak.
    pub room: u32,
    /// Client: porsi beban. Rate limiter: batas per detik, untuk semua salinannya bersama-sama.
    pub rate: f32,
    /// Yang cuma meneruskan: sanggupnya satu salinan, per detik.
    #[serde(default = "usual_pace")]
    pub pace: f32,
    /// Salinan yang lagi mati.
    #[serde(default)]
    pub down: u32,
    /// Client: berapa detik menunggu sebelum menyerah, dan berapa kali mencoba lagi.
    #[serde(default = "usual_patience")]
    pub patience: f32,
    #[serde(default)]
    pub retries: u32,
}

fn usual_pace() -> f32 {
    5000.0
}

fn usual_patience() -> f32 {
    10.0
}

impl Role {
    pub fn defaults(self) -> Sim {
        let sim = |slots, ms, room| Sim {
            role: self,
            copies: 1,
            slots,
            ms,
            hit: 0.8,
            room,
            rate: 50.0,
            pace: usual_pace(),
            down: 0,
            patience: usual_patience(),
            retries: 0,
        };
        match self {
            Role::Client | Role::Balancer => sim(1, 0.0, 0),
            Role::Limiter => Sim { rate: 100.0, ..sim(1, 0.0, 0) },
            Role::Cdn => sim(500, 5.0, 500),
            Role::Service => sim(32, 20.0, 200),
            Role::Cache => sim(50, 1.0, 500),
            Role::Database => sim(6, 30.0, 200),
            Role::Queue => sim(1, 0.0, 10_000),
            Role::Worker => sim(4, 100.0, 50),
            Role::External => sim(20, 200.0, 100),
        }
    }

    /// Mengerjakan sesuatu sendiri, dan memegang slotnya sampai yang dipanggilnya selesai.
    pub fn works(self) -> bool {
        self != Role::Client && !self.passes()
    }

    /// Cuma meneruskan: sibuk sebentar per request, lalu langsung siap untuk yang berikutnya.
    pub fn passes(self) -> bool {
        matches!(self, Role::Balancer | Role::Limiter | Role::Queue)
    }

    pub fn caches(self) -> bool {
        matches!(self, Role::Cache | Role::Cdn)
    }

    pub fn shape(self) -> ShapeKind {
        match self {
            Role::Client => ShapeKind::Laptop,
            Role::Balancer => ShapeKind::LoadBalancer,
            Role::Cdn => ShapeKind::Globe,
            Role::Limiter => ShapeKind::Firewall,
            Role::Service => ShapeKind::Rounded,
            Role::Cache => ShapeKind::Stack,
            Role::Database => ShapeKind::Cylinder,
            Role::Queue => ShapeKind::Queue,
            Role::Worker => ShapeKind::Gear,
            Role::External => ShapeKind::Cloud,
        }
    }

    fn of_brand(b: &Brand) -> Role {
        match (b.id, b.group) {
            ("redis", _) => Role::Cache,
            ("apache-kafka" | "rabbitmq" | "natsdotio" | "mqtt", _) => Role::Queue,
            ("celery" | "apache-airflow" | "apachespark", _) => Role::Worker,
            ("prisma" | "strapi", _) => Role::Service,
            ("cloudflare" | "akamai" | "fastly" | "cloudinary", _) => Role::Cdn,
            ("supabase" | "neon" | "firebase" | "pocketbase", _) => Role::Database,
            ("nginx" | "caddy" | "traefikproxy" | "envoyproxy", _) => Role::Balancer,
            ("react" | "vue" | "svelte" | "angular" | "flutter" | "expo", _) => Role::Client,
            ("android" | "apple" | "googlechrome" | "firefoxbrowser", _) => Role::Client,
            (_, BrandGroup::Data) => Role::Database,
            (_, BrandGroup::Ai | BrandGroup::Business | BrandGroup::Social) => Role::External,
            _ => Role::Service,
        }
    }

    fn of_text(text: &str) -> Option<Role> {
        const WORDS: &[(Role, &[&str])] = &[
            (Role::Limiter, &["rate limit"]),
            (Role::Balancer, &["load balancer", "penyeimbang beban"]),
            (Role::Cdn, &["cdn"]),
            (Role::Cache, &["cache"]),
            (Role::Queue, &["queue", "antrean", "antrian"]),
            (Role::Worker, &["worker", "pekerja"]),
            (Role::Database, &["database", "basis data"]),
            (Role::Client, &["client", "klien", "users", "pengguna", "browser", "customer", "pelanggan"]),
        ];
        // Pendek dan gampang nyangkut di kata lain ("rapi"), jadi harus utuh satu kata.
        const SERVICE: &[&str] = &["api", "server", "backend", "service", "microservice", "layanan"];
        let text = text.to_lowercase();
        let found = WORDS.iter().find(|(_, words)| words.iter().any(|w| text.contains(w))).map(|w| w.0);
        let service = || text.split(|c: char| !c.is_alphanumeric()).any(|w| SERVICE.contains(&w));
        found.or_else(|| service().then_some(Role::Service))
    }

    /// `None` = bentuk umum, yang bisa berarti apa saja.
    fn of_shape(kind: ShapeKind) -> Option<Role> {
        use ShapeKind::*;
        Some(match kind {
            Cylinder | StoredData | Bucket | Stack => Role::Database,
            ShapeKind::Queue => Role::Queue,
            LoadBalancer | Router | Switch => Role::Balancer,
            User | Actor | Desktop | Laptop | Phone | Browser | Globe => Role::Client,
            Cloud => Role::External,
            Gear => Role::Worker,
            Server => Role::Service,
            _ => return None,
        })
    }
}

impl Sim {
    /// Yang diatur orangnya, atau tebakan dari logo, tulisan, lalu bentuknya.
    pub fn of(e: &Element) -> Option<Sim> {
        let (kind, _) = e.shape()?;
        use ShapeKind::*;
        if matches!(kind, Text | Image | Lifeline | Note | Pool | Gantt) {
            return None;
        }
        Some(Self::known(e).unwrap_or(Role::Service.defaults()))
    }

    /// Yang diatur orangnya, untuk digambar. Client nggak punya salinan.
    pub fn set_on(e: &Element) -> Option<Sim> {
        e.sim.filter(|s| s.role != Role::Client && e.stack.is_none())
    }

    /// Salinan yang masih jalan.
    pub fn alive(&self) -> u32 {
        self.copies.saturating_sub(self.down)
    }

    /// Berapa salinan yang perlu digambar. Yang belum diatur orangnya cuma satu.
    pub fn copies_of(e: &Element) -> u32 {
        Self::set_on(e).map_or(1, |s| s.copies)
    }

    /// Seperti `of`, tapi `None` kalau nggak ada tanda-tanda ini bagian dari sebuah sistem.
    fn known(e: &Element) -> Option<Sim> {
        let role = || {
            let brand = e.logo().map(Role::of_brand);
            brand.or_else(|| Role::of_text(&e.text)).or_else(|| Role::of_shape(e.shape()?.0))
        };
        e.sim.or_else(|| Some(role()?.defaults()))
    }

    /// Yang bisa diselesaikan per detik kalau nggak menunggu komponen lain.
    pub fn capacity(&self) -> Option<f32> {
        let alive = self.alive() as f32;
        match self.role {
            Role::Client => None,
            Role::Limiter => Some((alive * self.pace).min(if self.alive() > 0 { self.rate } else { 0.0 })),
            r if r.passes() => Some(alive * self.pace),
            _ => Some(alive * self.slots as f32 * 1000.0 / self.ms.max(0.1)),
        }
    }
}

/// Satu konektor. Lebih dari satu tujuan = menunjuk ke kotak auto layout, isinya dipakai bergantian.
#[derive(Clone, PartialEq, Debug)]
pub struct Link {
    pub id: Id,
    pub from: usize,
    pub to: Vec<usize>,
}

/// Komponen yang tersambung di satu halaman.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Network {
    pub nodes: Vec<(Id, Sim)>,
    pub links: Vec<Link>,
}

impl Network {
    pub fn read(elems: &[Element]) -> Self {
        let by_id: HashMap<Id, &Element> = elems.iter().map(|e| (e.id, e)).collect();
        let mut out = Self::default();
        let mut index: HashMap<Id, usize> = HashMap::new();
        let mut add = |id: Id, sim: Sim, nodes: &mut Vec<(Id, Sim)>| {
            *index.entry(id).or_insert_with(|| {
                nodes.push((id, sim));
                nodes.len() - 1
            })
        };
        for e in elems {
            let Some((a, b)) = flow(e) else { continue };
            let mut ends = [a, b].map(|id| {
                let units = by_id.get(&id).map(|e| units(e, elems)).unwrap_or_default();
                units.into_iter().map(|(id, s)| add(id, s, &mut out.nodes)).collect::<Vec<_>>()
            });
            let to = std::mem::take(&mut ends[1]);
            if !to.is_empty() {
                out.links.extend(ends[0].iter().map(|from| Link { id: e.id, from: *from, to: to.clone() }));
            }
        }
        out
    }

    /// Diagramnya memang menggambarkan sistem: ada client, dan yang dikirimi ada yang dikenal.
    /// Flowchart dan mind map juga kotak dan panah, tapi isinya langkah atau gagasan.
    /// Ditanya tiap frame untuk menyalakan tombolnya, jadi berhenti begitu jawabannya ketemu.
    pub fn is_system(elems: &[Element]) -> bool {
        let client = |s: Sim| s.role == Role::Client;
        // Kebanyakan diagram lain gugur di sini, sebelum isi tiap kotak perlu dicari.
        let has = |want: bool| elems.iter().filter_map(Sim::known).any(|s| client(s) == want);
        if !has(true) || !has(false) {
            return false;
        }
        let by_id: HashMap<Id, &Element> = elems.iter().map(|e| (e.id, e)).collect();
        let ends = |e: &Element| {
            let (a, b) = flow(e)?;
            Some((units(by_id.get(&a)?, elems), units(by_id.get(&b)?, elems)))
        };
        let known = |(id, s): &(Id, Sim)| !client(*s) && Sim::known(by_id[id]).is_some();
        let (mut sends, mut reaches) = (false, false);
        elems.iter().filter_map(ends).any(|(from, to)| {
            sends |= !to.is_empty() && from.iter().any(|(_, s)| client(*s));
            reaches |= !from.is_empty() && to.iter().any(known);
            sends && reaches
        })
    }

    /// Dari mana beban datang: client yang punya tujuan.
    pub fn sources(&self) -> Vec<usize> {
        let sends = |i: &usize| self.links.iter().any(|l| l.from == *i);
        (0..self.nodes.len()).filter(|i| self.nodes[*i].1.role == Role::Client).filter(sends).collect()
    }

    pub fn same_shape(&self, other: &Network) -> bool {
        self.links == other.links
            && self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(a, b)| a.0 == b.0 && a.1.role == b.1.role)
    }
}

/// Yang dimaksud panah ke `e`: dirinya, atau isinya kalau dia kotak pengelompok.
/// Kotak pengelompok yang kosong tetap dianggap komponen biasa.
fn units(e: &Element, elems: &[Element]) -> Vec<(Id, Sim)> {
    let inside = contents(e, elems);
    if inside.is_empty() { Sim::of(e).map(|s| (e.id, s)).into_iter().collect() } else { inside }
}

/// Komponen di dalam kotak pengelompok, dari auto layout ataupun yang cuma ditaruh di atasnya.
fn contents(host: &Element, elems: &[Element]) -> Vec<(Id, Sim)> {
    let Some(area) = host.geo().map(|g| g.aabb()) else { return vec![] };
    let held = |e: &&Element| {
        e.id != host.id && e.geo().is_some_and(|g| area.contains_rect(g.aabb()) && g.aabb() != area)
    };
    elems.iter().filter(held).filter_map(|e| Some((e.id, Sim::of(e)?))).collect()
}

/// Arah request di konektor `e`: mengikuti kepala panahnya.
pub fn flow(e: &Element) -> Option<(Id, Id)> {
    let c = e.connector()?;
    let (a, b) = (c.a.bind?.id, c.b.bind?.id);
    let backwards = c.a.head != Head::None && c.b.head == Head::None;
    (a != b).then_some(if backwards { (b, a) } else { (a, b) })
}
