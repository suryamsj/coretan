//! Template untuk kerja.
use super::board::*;
use super::study::from_text;
use crate::domain::layout::Flow;
use crate::domain::sim::{Role, Sim};
use crate::domain::*;
use crate::formats::text::diagram::*;
use crate::lang::pick;
use egui::vec2;

pub fn org_chart(look: &Style) -> Vec<Element> {
    from_text(
        pick(
            "flowchart TD
        ceo(CEO) --- product(Head of Product)
        ceo --- tech(Head of Engineering)
        ceo --- ops(Head of Operations)
        product --- design(Designer)
        product --- pm(Product Manager)
        tech --- backend(Backend Team)
        tech --- mobile(Mobile Team)
        ops --- finance(Finance)
        ops --- people(People)
        style ceo fill:#ffe0ba
        style product fill:#d2deff
        style tech fill:#d2deff
        style ops fill:#d2deff",
            "flowchart TD
        ceo(Direktur Utama) --- product(Kepala Produk)
        ceo --- tech(Kepala Teknologi)
        ceo --- ops(Kepala Operasional)
        product --- design(Desainer)
        product --- pm(Manajer Produk)
        tech --- backend(Tim Backend)
        tech --- mobile(Tim Mobile)
        ops --- finance(Keuangan)
        ops --- people(SDM)
        style ceo fill:#ffe0ba
        style product fill:#d2deff
        style tech fill:#d2deff
        style ops fill:#d2deff",
        ),
        look,
    )
}

pub fn process(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    for (i, lane) in [pick("Employee", "Karyawan"), pick("Manager", "Manajer"), pick("Finance", "Keuangan")]
        .iter()
        .enumerate()
    {
        let y = i as f32 * 160.0;
        b.shape(ShapeKind::Rect, [0.0, y, 1000.0, 160.0], "", (i % 2 == 0).then_some(GRAY));
        b.text(16.0, y + 12.0, 16.0, lane);
    }
    use Side::*;
    let start =
        b.shape(ShapeKind::Terminator, [60.0, 50.0, 140.0, 60.0], pick("Start", "Mulai"), Some(GREEN));
    let form = b.shape(
        ShapeKind::Document,
        [280.0, 40.0, 160.0, 80.0],
        pick("Purchase request", "Pengajuan"),
        Some(BLUE),
    );
    let check = b.shape(
        ShapeKind::Diamond,
        [280.0, 180.0, 160.0, 120.0],
        pick("Approved?", "Disetujui?"),
        Some(YELLOW),
    );
    let pay = b.shape(
        ShapeKind::Rect,
        [560.0, 360.0, 160.0, 80.0],
        pick("Pay the vendor", "Bayar vendor"),
        Some(BLUE),
    );
    let file = b.shape(ShapeKind::Cylinder, [800.0, 350.0, 120.0, 100.0], pick("Records", "Arsip"), None);
    let done =
        b.shape(ShapeKind::Terminator, [790.0, 50.0, 140.0, 60.0], pick("Received", "Diterima"), Some(GREEN));
    b.link((start, Right), (form, Left), "");
    b.link((form, Bottom), (check, Top), "");
    b.link((check, Right), (pay, Top), pick("Yes", "Ya"));
    b.link((check, Left), (form, Left), pick("No", "Tidak"));
    b.link((pay, Right), (file, Left), "");
    b.link((file, Top), (done, Bottom), "");
    b.elems
}

pub fn architecture(look: &Style) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Right);
    d.groups.push(Group { title: pick("Services", "Layanan").into(), parent: None });
    let mut add =
        |shape, text: &str, fill: Option<Rgb>, group| d.node(Node { fill, group, ..Node::new(shape, text) });
    let user = add(ShapeKind::User, pick("Users", "Pengguna"), Some(APRICOT), None);
    let balancer = add(ShapeKind::LoadBalancer, "Load balancer", Some(SKY), None);
    let orders = add(ShapeKind::Rounded, pick("Orders API", "API pesanan"), Some(BLUE), Some(0));
    let accounts = add(ShapeKind::Rounded, pick("Accounts API", "API akun"), Some(BLUE), Some(0));
    let db = add(ShapeKind::Cylinder, "PostgreSQL", Some(GREEN), None);
    let queue = add(ShapeKind::Queue, pick("Email queue", "Antrean email"), Some(YELLOW), None);
    let worker = add(ShapeKind::Gear, "Worker", Some(APRICOT), None);
    d.links.push(Link::new(user, balancer).label("HTTPS"));
    let services = Spot::Group(0);
    d.links.push(Link { to: services, ..Link::new(balancer, orders) });
    d.links.push(Link { from: services, ..Link::new(accounts, db) });
    d.links.push(Link { from: services, ..Link::new(orders, queue) });
    d.links.push(Link::new(queue, worker));
    d.elements(look)
}

/// Toko online dengan logo dan angka yang pas buat dicoba simulasinya: database yang pertama menyerah.
pub fn online_store(look: &Style) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Right);
    let mut add = |shape, text: &str, fill: Rgb, brand, sim: Sim| {
        let size = (shape == ShapeKind::Rounded).then_some(vec2(180.0, 80.0));
        d.node(Node { fill: Some(fill), brand, sim: Some(sim), size, ..Node::new(shape, text) })
    };
    let card = ShapeKind::Rounded;
    let users = add(ShapeKind::Laptop, pick("Shoppers", "Pembeli"), APRICOT, None, Role::Client.defaults());
    let front = add(card, "NGINX", SKY, Some("nginx"), Role::Balancer.defaults());
    let service = Role::Service.defaults();
    let catalog = add(card, pick("Catalog API", "API katalog"), BLUE, Some("go"), service);
    let orders = add(card, pick("Orders API", "API pesanan"), BLUE, Some("node-js"), service);
    let cache = add(card, "Redis", ROSE, Some("redis"), Role::Cache.defaults());
    let db = add(card, "PostgreSQL", GREEN, Some("postgresql"), Role::Database.defaults());
    let queue = add(card, "RabbitMQ", YELLOW, Some("rabbitmq"), Role::Queue.defaults());
    let worker = Sim { copies: 8, ..Role::Worker.defaults() };
    let worker = add(card, pick("Email worker", "Pengirim email"), APRICOT, Some("python"), worker);
    let links = [
        (users, front),
        (front, catalog),
        (front, orders),
        (catalog, cache),
        (catalog, db),
        (orders, db),
        (orders, queue),
        (queue, worker),
    ];
    d.links.extend(links.map(|(a, b)| Link::new(a, b)));
    d.elements(look)
}

pub fn timeline(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    let phases = [
        (
            pick("Week 1", "Minggu 1"),
            pick("Kickoff", "Mulai proyek"),
            pick("Goals and scope agreed", "Tujuan dan lingkup disepakati"),
            ROSE,
        ),
        (
            pick("Weeks 2-3", "Minggu 2-3"),
            pick("Design", "Desain"),
            pick("Wireframes reviewed", "Wireframe direview"),
            APRICOT,
        ),
        (
            pick("Weeks 4-7", "Minggu 4-7"),
            pick("Build", "Bikin"),
            pick("Core features ready", "Fitur inti siap"),
            YELLOW,
        ),
        (pick("Week 8", "Minggu 8"), pick("Test", "Uji coba"), pick("Bugs fixed", "Bug dibereskan"), GREEN),
        (
            pick("Week 9", "Minggu 9"),
            pick("Launch", "Rilis"),
            pick("Released to customers", "Sampai ke pelanggan"),
            BLUE,
        ),
    ];
    for (i, (when, name, result, fill)) in phases.into_iter().enumerate() {
        let x = i as f32 * 180.0;
        let shape = if i == 0 { ShapeKind::Step } else { ShapeKind::Chevron };
        b.text(x + 20.0, 0.0, 16.0, when);
        b.shape(shape, [x, 30.0, 190.0, 80.0], name, Some(fill));
        let note = b.shape(ShapeKind::Note, [x + 10.0, 150.0, 150.0, 100.0], result, None);
        b.elems[note as usize - 1].style.font_size = 16.0;
    }
    b.elems
}
