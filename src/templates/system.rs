//! Sistem dengan angka yang pas buat disimulasikan. Titik lemahnya sengaja beda-beda.
use super::board::*;
use crate::domain::layout::Flow;
use crate::domain::sim::{Role, Sim};
use crate::domain::*;
use crate::formats::text::diagram::*;
use crate::lang::pick;
use egui::vec2;

/// Tulisan, logo, dan cara kerjanya. Yang berlogo jadi kartu, sisanya memakai bentuk perannya.
type Part = (&'static str, Option<&'static str>, Sim);

fn system(look: &Style, parts: &[Part], links: &[(usize, usize)]) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Right);
    for (text, brand, sim) in parts {
        let fill = match sim.role {
            Role::Client | Role::Worker => APRICOT,
            Role::Balancer | Role::Cdn | Role::Limiter => SKY,
            Role::Service => BLUE,
            Role::Cache => ROSE,
            Role::Database => GREEN,
            Role::Queue => YELLOW,
            Role::External => GRAY,
        };
        let shape = if brand.is_some() { ShapeKind::Rounded } else { sim.role.shape() };
        d.node(Node {
            fill: Some(fill),
            brand: *brand,
            sim: Some(*sim),
            size: brand.map(|_| vec2(180.0, 80.0)),
            ..Node::new(shape, *text)
        });
    }
    d.links.extend(links.iter().map(|(a, b)| Link::new(*a, *b)));
    d.elements(look)
}

fn usual(role: Role) -> Sim {
    role.defaults()
}

/// Yang paling sederhana. Database yang pertama menyerah.
pub fn web_app(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Visitors", "Pengunjung"), None, usual(Role::Client)),
        (pick("Laravel app", "Aplikasi Laravel"), Some("laravel"), usual(Role::Service)),
        ("MySQL", Some("mysql"), usual(Role::Database)),
    ];
    system(look, &parts, &[(0, 1), (1, 2)])
}

/// Database menyerah duluan walau sudah dibantu cache, karena pesanan nggak lewat cache.
pub fn online_store(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Shoppers", "Pembeli"), None, usual(Role::Client)),
        ("NGINX", Some("nginx"), usual(Role::Balancer)),
        (pick("Catalog API", "API katalog"), Some("go"), usual(Role::Service)),
        (pick("Orders API", "API pesanan"), Some("node-js"), usual(Role::Service)),
        ("Redis", Some("redis"), usual(Role::Cache)),
        ("PostgreSQL", Some("postgresql"), usual(Role::Database)),
        ("RabbitMQ", Some("rabbitmq"), usual(Role::Queue)),
        (pick("Email worker", "Pengirim email"), Some("python"), Sim { copies: 8, ..usual(Role::Worker) }),
    ];
    system(look, &parts, &[(0, 1), (1, 2), (1, 3), (2, 4), (2, 5), (3, 5), (3, 6), (6, 7)])
}

/// Notifikasi dikirim langsung sambil ditunggu, jadi layanan luar yang lambat menahan semuanya.
pub fn mobile_app(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Flutter app", "Aplikasi Flutter"), Some("flutter"), usual(Role::Client)),
        ("Kong", Some("kong"), Sim { rate: 500.0, ..usual(Role::Limiter) }),
        ("NestJS API", Some("nestjs"), usual(Role::Service)),
        ("Redis", Some("redis"), usual(Role::Cache)),
        ("PostgreSQL", Some("postgresql"), usual(Role::Database)),
        (pick("Firebase push", "Notifikasi Firebase"), Some("firebase"), usual(Role::External)),
    ];
    system(look, &parts, &[(0, 1), (1, 2), (2, 3), (2, 4), (2, 5)])
}

/// Jawaban model AI lama, jadi dialah batasnya, jauh sebelum yang lain sibuk.
pub fn ai_chatbot(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Chat users", "Pengguna chat"), None, usual(Role::Client)),
        ("Next.js", Some("next-js"), Sim { slots: 200, ..usual(Role::Service) }),
        ("FastAPI", Some("fastapi"), Sim { slots: 100, ..usual(Role::Service) }),
        ("Qdrant", None, usual(Role::Database)),
        ("OpenAI", Some("openai"), Sim { slots: 40, ms: 1500.0, ..usual(Role::External) }),
    ];
    system(look, &parts, &[(0, 1), (1, 2), (2, 3), (2, 4)])
}

/// CDN menjawab sembilan dari sepuluh kunjungan, jadi server kecil pun kuat ribuan per detik.
pub fn blog(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Readers", "Pembaca"), None, usual(Role::Client)),
        ("Cloudflare", Some("cloudflare"), Sim { hit: 0.9, ..usual(Role::Cdn) }),
        ("WordPress", Some("wordpress"), Sim { slots: 16, ms: 50.0, ..usual(Role::Service) }),
        ("MariaDB", Some("mariadb"), Sim { ms: 10.0, ..usual(Role::Database) }),
    ];
    system(look, &parts, &[(0, 1), (1, 2), (2, 3)])
}

/// Antrean menampung lonjakan: pengemudi tetap cepat dilayani walau pekerjanya ketinggalan.
pub fn ride_tracking(look: &Style) -> Vec<Element> {
    let parts = [
        (pick("Drivers", "Pengemudi"), None, usual(Role::Client)),
        (pick("Location API", "API lokasi"), Some("go"), usual(Role::Service)),
        ("Kafka", Some("apache-kafka"), usual(Role::Queue)),
        (pick("Trip worker", "Pengolah trip"), Some("python"), Sim { copies: 3, ..usual(Role::Worker) }),
        ("ClickHouse", Some("clickhouse"), usual(Role::Database)),
    ];
    system(look, &parts, &[(0, 1), (1, 2), (2, 3), (3, 4)])
}
