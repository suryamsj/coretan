//! Simulasi beban dan logo teknologi.
use super::*;
use crate::command::Command;
use crate::domain::brand::{BRANDS, Brand};
use crate::domain::sim::{Engine, Level, Link, Network, NodeState, Role, Sim, limit};
use crate::lang::{self, Lang};
use crate::render::scene::{Paint, Prim};
use crate::templates;

/// Jaringan dari daftar komponen dan panah `(dari, ke)`. Id komponen = urutannya.
fn net(nodes: &[Sim], links: &[(usize, usize)]) -> Network {
    let link =
        |(i, (from, to)): (usize, &(usize, usize))| Link { id: 100 + i as Id, from: *from, to: vec![*to] };
    Network {
        nodes: nodes.iter().enumerate().map(|(i, s)| (i as Id, *s)).collect(),
        links: links.iter().enumerate().map(link).collect(),
    }
}

fn run(net: Network, load: f32, seconds: f64) -> Engine {
    let mut e = Engine::new(net, load);
    (0..(seconds * 20.0) as usize).for_each(|_| e.advance(0.05));
    e
}

fn state(e: &Engine, i: Id) -> NodeState {
    e.nodes().find(|n| n.0 == i).unwrap().1
}

fn d(role: Role) -> Sim {
    role.defaults()
}

fn near(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() <= b.abs() * tolerance, "{a} harusnya sekitar {b}");
}

const CHAIN: [(usize, usize); 2] = [(0, 1), (1, 2)];

#[test]
fn light_load_matches_the_arithmetic() {
    let e = run(net(&[d(Role::Client), d(Role::Service), d(Role::Database)], &CHAIN), 50.0, 20.0);
    near(e.total().done, 50.0, 0.25);
    assert_eq!(e.total().failed, 0.0);
    // 50 per detik x 30 ms = 1,5 dari 6 slot.
    near(state(&e, 2).busy, 0.25, 0.35);
    assert!(e.total().p99 > 60.0 && e.total().p99 < 260.0, "{}", e.total().p99);
    assert_eq!(e.culprit(), None);
}

/// Database yang habis kapasitasnya membatasi semuanya, dan dialah yang ditunjuk, bukan API-nya.
#[test]
fn overload_backs_up_and_names_the_culprit() {
    let e = run(net(&[d(Role::Client), d(Role::Service), d(Role::Database)], &CHAIN), 600.0, 20.0);
    near(e.total().done, 200.0, 0.1);
    near(state(&e, 2).busy, 1.0, 0.03);
    assert_eq!(state(&e, 1).level(), Level::Full);
    assert_eq!(e.culprit(), Some(2));
    assert!(e.total().failed > 200.0);
    // Dua kali slot, dua kali hasilnya.
    let wide = Sim { copies: 2, ..d(Role::Database) };
    let service = Sim { copies: 4, ..d(Role::Service) };
    let e = run(net(&[d(Role::Client), service, wide], &CHAIN), 600.0, 20.0);
    near(e.total().done, 400.0, 0.1);
}

#[test]
fn cache_takes_load_off_the_database() {
    // Dua cara menggambarnya: cache di samping database, atau di depannya.
    let parts = [d(Role::Client), d(Role::Service), d(Role::Cache), d(Role::Database)];
    for links in [&[(0, 1), (1, 3), (1, 2)], &[(0, 1), (1, 2), (2, 3)]] {
        let e = run(net(&parts, links), 500.0, 20.0);
        near(e.total().done, 500.0, 0.1);
        near(state(&e, 3).stats.done, 100.0, 0.25);
    }
}

#[test]
fn queue_lets_the_caller_go_and_keeps_the_work() {
    let parts = [d(Role::Client), d(Role::Service), d(Role::Queue), d(Role::Worker)];
    let e = run(net(&parts, &[(0, 1), (1, 2), (2, 3)]), 100.0, 20.0);
    near(e.total().done, 100.0, 0.2);
    assert!(e.total().p99 < 120.0, "{}", e.total().p99);
    // Worker cuma sanggup 40 per detik, sisanya menumpuk.
    near(state(&e, 3).stats.done, 40.0, 0.15);
    near(state(&e, 2).waiting as f32, 1200.0, 0.2);
    assert_eq!(e.culprit(), Some(3));
}

#[test]
fn balancer_shares_and_limiter_holds_back() {
    let parts = [d(Role::Client), d(Role::Balancer), d(Role::Service), d(Role::Service)];
    let e = run(net(&parts, &[(0, 1), (1, 2), (1, 3)]), 200.0, 10.0);
    near(state(&e, 2).stats.done, 100.0, 0.2);
    near(state(&e, 3).stats.done, 100.0, 0.2);
    let e = run(net(&[d(Role::Client), d(Role::Limiter), d(Role::Service)], &CHAIN), 400.0, 10.0);
    near(e.total().done, 100.0, 0.1);
    near(e.total().failed, 300.0, 0.15);
}

/// Yang cuma meneruskan juga punya batas, dan salinannya menaikkannya.
#[test]
fn passing_on_has_a_limit_too() {
    let fast = Sim { slots: 1000, ..d(Role::Service) };
    let small = |role: Role, copies| Sim { copies, pace: 100.0, rate: 1000.0, ..d(role) };
    for role in [Role::Balancer, Role::Limiter, Role::Queue] {
        let e = run(net(&[d(Role::Client), small(role, 1), fast], &CHAIN), 250.0, 15.0);
        near(e.total().done, 100.0, 0.1);
        assert_eq!(e.culprit(), Some(1), "{role:?}");
        let e = run(net(&[d(Role::Client), small(role, 4), fast], &CHAIN), 250.0, 15.0);
        near(e.total().done, 250.0, 0.15);
        assert_eq!(e.culprit(), None, "{role:?}");
        near(state(&e, 1).busy, 0.625, 0.15);
    }
    // Batas rate limiter dipakai bersama: salinan lebih banyak nggak melonggarkannya.
    let shared = Sim { copies: 5, ..d(Role::Limiter) };
    let e = run(net(&[d(Role::Client), shared, fast], &CHAIN), 400.0, 10.0);
    near(e.total().done, 100.0, 0.1);
}

#[test]
fn broken_copies_are_worked_around() {
    let dead = |role: Role| Sim { down: 1, ..d(role) };
    // Load balancer melewati yang mati, dan sisanya dibagi rata.
    let parts = [d(Role::Client), d(Role::Balancer), dead(Role::Service), d(Role::Service), d(Role::Service)];
    let e = run(net(&parts, &[(0, 1), (1, 2), (1, 3), (1, 4)]), 200.0, 10.0);
    assert_eq!((e.total().failed, state(&e, 2).stats.done), (0.0, 0.0));
    near(state(&e, 3).stats.done, 100.0, 0.2);
    near(state(&e, 4).stats.done, 100.0, 0.2);

    // Cache mati: semuanya jatuh ke database, yang tadinya cuma kebagian seperlima.
    let links = [(0, 1), (1, 2), (1, 3)];
    let parts = [d(Role::Client), d(Role::Service), dead(Role::Cache), d(Role::Database)];
    let e = run(net(&parts, &links), 100.0, 10.0);
    assert_eq!(e.total().failed, 0.0);
    near(state(&e, 3).stats.done, 100.0, 0.2);

    // Database mati selagi jalan: semua gagal dan dia yang ditunjuk; dihidupkan lagi, pulih.
    let mut parts = [d(Role::Client), d(Role::Service), d(Role::Database)];
    let mut e = run(net(&parts, &CHAIN), 100.0, 5.0);
    parts[2].down = 1;
    e.follow(net(&parts, &CHAIN));
    (0..100).for_each(|_| e.advance(0.05));
    assert_eq!((e.total().done, e.culprit()), (0.0, Some(2)));
    parts[2].down = 0;
    e.follow(net(&parts, &CHAIN));
    (0..100).for_each(|_| e.advance(0.05));
    near(e.total().done, 100.0, 0.2);
    assert_eq!(e.culprit(), None);

    // Worker mati: pesannya tersimpan di queue, bukan hilang.
    let parts = [d(Role::Client), d(Role::Queue), dead(Role::Worker)];
    let e = run(net(&parts, &CHAIN), 50.0, 10.0);
    assert_eq!((e.total().failed, e.lost()), (0.0, 0.0));
    near(state(&e, 1).waiting as f32, 500.0, 0.2);
}

#[test]
fn clients_give_up_and_try_again() {
    // Kerjanya sedetik, sabarnya setengah detik: hampir semuanya terlambat walau servernya longgar.
    let slow = Sim { slots: 1000, ms: 1000.0, ..d(Role::Service) };
    let hasty = Sim { patience: 0.2, ..d(Role::Client) };
    let e = run(net(&[hasty, slow], &[(0, 1)]), 100.0, 10.0);
    assert!(e.total().fail_share() > 0.8);
    assert_eq!((e.culprit(), e.too_slow()), (None, Some(1)));

    // Satu dari dua server mati tanpa load balancer: separuh gagal, dan mencoba lagi menutupinya.
    let parts =
        |retries| [Sim { retries, ..d(Role::Client) }, Sim { down: 1, ..d(Role::Service) }, d(Role::Service)];
    let links = [(0, 1), (0, 2)];
    near(run(net(&parts(0), &links), 100.0, 10.0).total().fail_share(), 0.5, 0.1);
    assert!(run(net(&parts(4), &links), 100.0, 10.0).total().fail_share() < 0.12);

    // Saat database sudah penuh, mencoba lagi cuma menambah beban.
    let tries = |retries| {
        let parts = [Sim { retries, ..d(Role::Client) }, d(Role::Service), d(Role::Database)];
        let s = state(&run(net(&parts, &CHAIN), 400.0, 15.0), 1).stats;
        s.done + s.failed
    };
    assert!(tries(3) > tries(0) * 1.5, "{} {}", tries(3), tries(0));
}

/// File yang disimpan sebelum ada salinan mati dan percobaan ulang tetap kebaca.
#[test]
fn older_settings_still_open() {
    let old = r#"{"role":"Balancer","copies":1,"slots":1,"ms":0.0,"hit":0.8,"room":0,"rate":50.0}"#;
    assert_eq!(serde_json::from_str::<Sim>(old).unwrap(), Role::Balancer.defaults());
}

/// Panah melingkar dan queue yang saling mengisi nggak bikin mesinnya macet.
#[test]
fn loops_end() {
    let parts = [d(Role::Client), d(Role::Service), d(Role::Service), d(Role::Queue), d(Role::Queue)];
    let links = [(0, 1), (1, 2), (2, 1), (2, 3), (3, 4), (4, 3)];
    let start = std::time::Instant::now();
    let e = run(net(&parts, &links), 200.0, 5.0);
    near(e.total().done, 200.0, 0.2);
    assert!(start.elapsed().as_secs() < 20);
}

#[test]
fn changing_numbers_keeps_it_running() {
    let parts = [d(Role::Client), d(Role::Service), d(Role::Database)];
    let mut e = run(net(&parts, &CHAIN), 400.0, 10.0);
    let faster = Sim { slots: 40, ..parts[2] };
    e.follow(net(&[parts[0], parts[1], faster], &CHAIN));
    assert!(e.now > 9.0);
    (0..200).for_each(|_| e.advance(0.05));
    near(e.total().done, 400.0, 0.1);
    e.follow(net(&parts[..2], &CHAIN[..1]));
    assert_eq!(e.now, 0.0);
}

#[test]
fn logos_are_found_by_name() {
    let named = |s: &str| Brand::named_in(s).map(|b| b.id);
    assert_eq!(named("PostgreSQL utama"), Some("postgresql"));
    assert_eq!(named("Redis cache"), Some("redis"));
    assert_eq!(named("GitHub Actions"), Some("github-actions"));
    assert_eq!(named("Go"), Some("go"));
    // Kata biasa di tengah kalimat bukan nama teknologi.
    for s in ["Ready to go", "Render the page", "Kirim email", ""] {
        assert_eq!(named(s), None, "{s}");
    }
    for (i, b) in BRANDS.iter().enumerate() {
        assert!(BRANDS[..i].iter().all(|o| o.id != b.id), "dobel: {}", b.id);
    }
}

fn store() -> Doc {
    let mut doc = Doc::default();
    let t = templates::ALL.iter().find(|t| t.name == "Online store").unwrap();
    doc.pages[0].elements = (t.build)(&Style { sketch: 0, font: Font::Sans, ..Style::default() });
    doc
}

fn by_text(h: &H, text: &str) -> Id {
    h.state().editor.elems().iter().find(|e| e.text == text).unwrap().id
}

#[test]
fn limit_finds_what_gives_first() {
    let doc = store();
    let elems = &doc.pages[0].elements;
    let l = limit(&Network::read(elems));
    let name = &elems.iter().find(|e| Some(e.id) == l.gives).unwrap().text;
    assert_eq!(name, "PostgreSQL");
    // Setengah katalog (20% lolos dari cache) + setengah pesanan = 0,6 query per request, 200 per detik.
    near(l.load, 333.0, 0.15);
}

#[test]
fn gallery_offers_systems_and_says_how_to_start() {
    let mut h = harness(Doc::default());
    h.state_mut().queue.push(Command::Templates);
    h.run_steps(3);
    h.get_by_label("AI chatbot").scroll_to_me();
    h.run_steps(20);
    shot(&mut h, "gallery-systems.png");
    h.get_by_label("AI chatbot").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("to simulate it").is_some());
    h.state_mut().queue.push(Command::Simulate);
    h.run_steps(120);
    assert!(h.state().sim.is_some());
    assert!(h.query_by_label_contains("to simulate it").is_none());
    shot(&mut h, "simulate-chatbot.png");
}

#[test]
fn copies_look_stacked() {
    let mut doc = store();
    let sizes = [("Catalog API", 2), ("Orders API", 3), ("PostgreSQL", 12)];
    for e in &mut doc.pages[0].elements {
        if let Some((_, n)) = sizes.iter().find(|s| s.0 == e.text) {
            e.sim = Some(Sim { copies: *n, ..Sim::of(e).unwrap() });
        }
        match e.text.as_str() {
            "Catalog API" => e.style.fill = None,
            "Orders API" => e.style.sketch = 1,
            "Email worker" => e.style.width = 0.0,
            "RabbitMQ" => e.sim = Some(Sim { copies: 3, down: 1, ..Role::Queue.defaults() }),
            // Client nggak punya salinan, jadi tetap satu.
            "Shoppers" => e.sim = Some(Sim { copies: 5, ..Role::Client.defaults() }),
            _ => {}
        }
    }
    let mut h = harness(doc);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    let extra = |h: &H, text: &str| {
        let e = h.state().editor.get(by_text(h, text)).unwrap().clone();
        let shown = h.state().editor.scene.get(e.id).unwrap().bounds;
        e.shape().unwrap().1.min.y - shown.min.y
    };
    assert!(extra(&h, "Shoppers") < 1.0);
    assert!(extra(&h, "RabbitMQ") > 5.0);
    assert!(extra(&h, "Catalog API") > 5.0);
    // Alas kertas: satu per lembar, ditambah satu untuk lencananya. Yang mengintip paling banyak tiga.
    let sheets = |text: &str| {
        let shown = h.state().editor.scene.get(by_text(&h, text)).unwrap();
        let paper = |p: &&Prim| matches!(p, Prim::Fill { paint: Paint::Paper, .. });
        shown.prims.iter().filter(paper).count()
    };
    assert_eq!(["Catalog API", "Orders API", "PostgreSQL"].map(sheets), [3, 4, 5]);
    shot(&mut h, "copies.png");
    h.state_mut().queue.push(Command::Simulate);
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(120);
    shot(&mut h, "copies-simulating.png");

    // Ada yang mati: kartunya bilang begitu, dan panelnya punya pengaturannya.
    let (api, proxy) = (by_text(&h, "Catalog API"), by_text(&h, "NGINX"));
    let kill = |h: &mut H, id: Id, copies: u32, down: u32| {
        let e = h.state_mut().editor.get_mut(id).unwrap();
        e.sim = Some(Sim { copies, down, ..Sim::of(e).unwrap() });
    };
    kill(&mut h, api, 2, 2);
    kill(&mut h, proxy, 2, 1);
    h.state_mut().queue.push(Command::DarkMode);
    h.state_mut().editor.selection = vec![proxy];
    h.run_steps(300);
    assert_eq!(h.state().sim.as_ref().unwrap().engine.total().failed, 0.0);
    assert!(h.query_all_by_label("Handles").count() > 0);
    shot(&mut h, "broken.png");
    h.state_mut().editor.selection = vec![by_text(&h, "Shoppers")];
    kill(&mut h, proxy, 2, 2);
    h.run_steps(300);
    assert!(h.query_all_by_label("Retries").count() > 0);
    shot(&mut h, "broken-client.png");
}

#[test]
fn arrows_stop_at_the_outermost_copy() {
    // Masuk dari atas, lalu keluar dari kanan: dua sisi yang ada salinannya.
    for (flow, link) in [("TD", "a(Browser) --> b(Orders API)"), ("LR", "a(Orders API) --> b(Browser)")] {
        let source = format!("flowchart {flow}\n {link}");
        let mut doc = crate::formats::detect(&source).unwrap().ok().unwrap().doc;
        let find = |doc: &mut Doc, copies| {
            let e = doc.pages[0].elements.iter_mut().find(|e| e.text == "Orders API").unwrap();
            e.sim = Some(Sim { copies, ..Role::Service.defaults() });
        };
        let end = |doc: Doc| {
            let mut h = harness(doc);
            h.state_mut().editor.fit(false);
            h.run_steps(3);
            shot(&mut h, &format!("copies-{flow}.png"));
            let ed = &h.state().editor;
            let line = ed.elems().iter().find(|e| e.connector().is_some()).unwrap().id;
            let path = &ed.scene.get(line).unwrap().path;
            (path[0], path[path.len() - 1])
        };
        find(&mut doc, 1);
        let one = end(doc.clone());
        find(&mut doc, 4);
        let four = end(doc);
        // Tiga salinan mengintip, masing-masing 6 px. Ujung satunya nggak ikut bergeser.
        let (moved, still) = if flow == "TD" {
            (one.1.y - four.1.y, one.0.distance(four.0))
        } else {
            (four.0.x - one.0.x, one.1.distance(four.1))
        };
        near(moved, 17.0, 0.2);
        assert_eq!(still, 0.0);
    }
}

/// Tiap template menyerah di titik lemah yang diceritakannya.
#[test]
fn system_templates_break_where_they_should() {
    let expected = [
        ("Simple web app", "MySQL", 200.0),
        ("Mobile app", "Firebase push", 100.0),
        ("AI chatbot", "OpenAI", 26.7),
        ("Blog behind a CDN", "WordPress", 2667.0),
        ("Ride tracking", "Trip worker", 92.0),
    ];
    for (name, gives, load) in expected {
        let elems = (templates::ALL.iter().find(|t| t.name == name).unwrap().build)(&Style::default());
        let l = limit(&Network::read(&elems));
        assert_eq!(elems.iter().find(|e| Some(e.id) == l.gives).unwrap().text, gives, "{name}");
        near(l.load, load, 0.2);
    }
}

#[test]
fn arrows_into_a_box_reach_everything_inside() {
    let mut doc = Doc::default();
    let t = templates::ALL.iter().find(|t| t.name == "System architecture").unwrap();
    doc.pages[0].elements = (t.build)(&Style::default());
    let elems = &doc.pages[0].elements;
    let net = Network::read(elems);
    let id = |s: &str| elems.iter().find(|e| e.text == s).unwrap().id;
    let ix = |s: &str| net.nodes.iter().position(|n| n.0 == id(s)).unwrap();
    assert_eq!(net.nodes.len(), 7);
    let out = net.links.iter().find(|l| l.from == ix("Load balancer")).unwrap();
    let mut to = out.to.clone();
    to.sort();
    let mut both = vec![ix("Orders API"), ix("Accounts API")];
    both.sort();
    assert_eq!(to, both);
    assert_eq!(net.sources(), [ix("Users")]);
}

#[test]
fn simulating_in_the_app() {
    let mut h = harness(store());
    h.state_mut().editor.fit(false);
    h.state_mut().queue.push(Command::Simulate);
    h.run_steps(5);
    h.state_mut().sim.as_mut().unwrap().engine.load = 600.0;
    h.run_steps(300);
    let db = by_text(&h, "PostgreSQL");
    assert_eq!(h.state().sim.as_ref().unwrap().engine.culprit(), Some(db));
    assert!(!h.state().editor.has_unsaved_changes(), "cuma menonton nggak mengubah dokumen");
    shot(&mut h, "simulate.png");

    // Mengubah angkanya langsung terasa, dan bisa diurungkan.
    h.state_mut().editor.selection = vec![db];
    h.run_steps(2);
    assert!(h.query_all_by_label("Slots").count() > 0);
    // Angka simulasi dan gaya nggak pernah tampil bareng.
    assert!(h.query_by_label("Solid line").is_none());
    shot(&mut h, "simulate-form.png");
    h.get_by_label("Style").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Slots").count(), 0);
    assert!(h.query_by_label("Solid line").is_some());
    shot(&mut h, "simulate-style.png");
    h.get_by_label("Simulation").click();
    h.run_steps(3);
    assert!(h.query_all_by_label("Slots").count() > 0);
    let e = h.state_mut().editor.get_mut(db).unwrap();
    e.sim = Some(Sim { copies: 6, ..Role::Database.defaults() });
    h.run_steps(300);
    assert_ne!(h.state().sim.as_ref().unwrap().engine.culprit(), Some(db));
    assert!(h.state().editor.can_undo());
    h.get_by_label("Find the limit").click();
    h.run_steps(3);
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(3);
    shot(&mut h, "simulate-dark.png");

    h.get_by_label("Pause").click();
    h.run_steps(2);
    let now = h.state().sim.as_ref().unwrap().engine.now;
    h.run_steps(5);
    assert_eq!(h.state().sim.as_ref().unwrap().engine.now, now);
    h.get_by_label("Stop simulating").click();
    h.run_steps(2);
    assert!(h.state().sim.is_none());
}

/// Cuma diagram sistem yang boleh jalan; angka di atas langkah flowchart nggak ada artinya.
#[test]
fn only_system_diagrams_simulate() {
    for lang in [Lang::English, Lang::Indonesian] {
        lang::set(lang);
        let mut ready = vec![];
        for t in templates::ALL {
            let elems = (t.build)(&Style::default());
            let ok = Network::is_system(&elems);
            if ok != (t.topic == templates::Topic::System) {
                ready.push(t.name);
            }
        }
        assert_eq!(ready, ["System architecture"], "{lang:?}");
    }
    lang::set(Lang::English);
    // Tanpa logo dan nama produk pun tetap dikenal.
    let elems = |s: &str| crate::formats::detect(s).unwrap().ok().unwrap().doc.pages[0].elements.clone();
    for (source, yes) in [
        ("flowchart LR\n a(User browser) --> b(Orders API)", true),
        ("flowchart LR\n a(Pengguna) --> b(Server)", true),
        ("flowchart LR\n a(Pelanggan) --> b(Susun rapi)", false),
        ("flowchart LR\n a(Orders API) --> b[(Database)]", false),
    ] {
        let e = elems(source);
        assert_eq!(Network::is_system(&e), yes, "{source}");
    }
}

#[test]
fn simulate_is_off_for_other_diagrams() {
    let mut doc = Doc::default();
    doc.pages[0].elements = (templates::ALL[0].build)(&Style::default());
    let before = doc.pages[0].elements.len();
    let mut h = harness(doc);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    use egui_kittest::kittest::NodeT;
    let button = h.get_by_label("Simulate load");
    assert!(button.accesskit_node().is_disabled());
    button.hover();
    h.run_steps(60);
    shot(&mut h, "simulate-off.png");
    h.get_by_label("Simulate load").click();
    h.state_mut().queue.push(Command::Simulate);
    h.run_steps(4);
    assert!(h.state().sim.is_none() && h.state().dialog.is_none());

    // Begitu halamannya diagram sistem, tombolnya nyala.
    h.state_mut().editor.add_page();
    h.state_mut().editor.doc.pages[1].elements = store().pages[0].elements.clone();
    h.run_steps(3);
    h.get_by_label("Simulate load").click();
    h.run_steps(5);
    assert!(h.state().sim.is_some());

    // Contohnya dibuka di halaman baru.
    h.get_by_label("How simulating works").click();
    h.run_steps(3);
    h.get_by_label("Try the example").click();
    h.run_steps(60);
    assert!(h.state().sim.is_some() && h.state().dialog.is_none());
    let pages = &h.state().editor.doc.pages;
    assert_eq!((pages.len(), pages[0].elements.len()), (3, before));
    // Balik ke flowchart: simulasinya berhenti sendiri.
    h.state_mut().editor.go_to_page(0);
    h.run_steps(3);
    assert!(h.state().sim.is_none());
}

#[test]
fn logos_from_the_drawer_and_the_panel() {
    let mut h = harness(Doc::default());
    h.state_mut().prefs.left = true;
    h.state_mut().panels.drawer = crate::app::Drawer::Tech;
    h.run_steps(3);
    shot(&mut h, "tech.png");
    h.state_mut().panels.search = "laravel".into();
    h.run_steps(2);
    h.get_by_label("Laravel").click();
    h.run_steps(2);
    click(&mut h, pos2(300.0, 100.0));
    h.run_steps(2);
    let e = h.state().editor.elems()[0].clone();
    assert_eq!((e.brand.as_deref(), e.text.as_str()), (Some("laravel"), "Laravel"));
    assert_eq!(e.shape().unwrap().1.size(), vec2(180.0, 80.0));

    // Disarankan dari namanya, dan dipasang ke semuanya sekaligus.
    let id = shape(&mut h, ShapeKind::Cylinder, 0.0, 200.0, 120.0, 120.0);
    h.state_mut().editor.get_mut(id).unwrap().text = "MySQL".into();
    h.state_mut().editor.selection = vec![id];
    h.run_steps(2);
    h.get_by_label("Use the MySQL logo").click();
    h.run_steps(2);
    assert_eq!(h.state().editor.get(id).unwrap().brand.as_deref(), Some("mysql"));
    h.get_all_by_label("Logo").last().unwrap().click();
    h.run_steps(3);
    shot(&mut h, "logo-picker.png");
    let id = shape(&mut h, ShapeKind::Server, 200.0, 200.0, 80.0, 100.0);
    h.state_mut().editor.get_mut(id).unwrap().text = "Ubuntu server".into();
    h.state_mut().editor.selection.clear();
    assert_eq!(h.state_mut().editor.logos_by_name(), 1);
}

/// Logo ikut tersimpan, ikut diexport, dan tampil di semua macam shape.
#[test]
fn logos_everywhere() {
    let mut h = harness(Doc::default());
    use ShapeKind::*;
    let kinds = [Rounded, Cylinder, Server, Card, Ellipse, Diamond, Cloud, Hexagon, Gear, Queue];
    for (i, k) in kinds.into_iter().enumerate() {
        let (x, y) = ((i % 5) as f32 * 240.0, (i / 5) as f32 * 220.0);
        let size = k.default_size();
        let id = shape(&mut h, k, x, y, size.x, size.y);
        let e = h.state_mut().editor.get_mut(id).unwrap();
        e.brand = Some(["react", "postgresql", "docker", "mysql", "github"][i % 5].into());
        e.text = ["React app", "PostgreSQL", "Docker", "users\nid: int PK", "GitHub"][i % 5].into();
        e.style.font_size = 16.0;
        if i == 5 {
            e.text.clear();
        }
        if i == 7 {
            e.angle = 0.3;
        }
    }
    h.run_steps(2);
    h.state_mut().editor.fit(false);
    h.run_steps(2);
    shot(&mut h, "logos.png");
    std::fs::write(shots().join("logos-export.png"), h.state().render_png(false, true).unwrap()).unwrap();
    h.state_mut().queue.push(Command::DarkMode);
    h.run_steps(3);
    shot(&mut h, "logos-dark.png");
    let doc = &h.state().editor.doc;
    let back: Doc = serde_json::from_str(&serde_json::to_string(doc).unwrap()).unwrap();
    assert!(back == *doc);
}
