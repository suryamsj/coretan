//! Teks jadi diagram, template, PDF, dan salin gambar.
use super::*;
use crate::command::Command;
use crate::formats::text::{self, Body, Diagram, diagram::Spot};
use crate::templates;

fn ok(s: &str) -> Diagram {
    match text::read(s) {
        Some(Ok(p)) => match p.body {
            Body::Graph(d) => d,
            _ => panic!("bukan diagram biasa"),
        },
        Some(Err(e)) => panic!("{e}\n{s}"),
        None => panic!("nggak dikenali: {s}"),
    }
}

fn err(s: &str) -> String {
    text::read(s).expect("dikenali").err().expect("harusnya gagal")
}

fn texts(d: &Diagram) -> Vec<&str> {
    d.nodes.iter().map(|n| n.text.as_str()).collect()
}

fn pairs(d: &Diagram) -> Vec<(Spot, Spot)> {
    d.links.iter().map(|l| (l.from, l.to)).collect()
}

#[test]
fn flowchart_shapes_links_and_labels() {
    let d = ok("```mermaid\n---\ntitle: x\n---\nflowchart LR\n%% komentar\n\
        A[Satu] -->|ya| B{\"Dua; (2)\"} -- tidak --> C([Tiga<br/>baris]); C -.-> D[(DB)]\n\
        A & B ==> E((E)) & F{{F}}\nE --- G[/miring/]\nG --o my-node\nD <--> A\nclassDef x fill:#fff\nstyle A fill:#ff0000\n```");
    use ShapeKind::*;
    assert_eq!(texts(&d), ["Satu", "Dua; (2)", "Tiga\nbaris", "DB", "E", "F", "miring", "my-node"]);
    let kinds: Vec<_> = d.nodes.iter().map(|n| n.shape).collect();
    assert_eq!(kinds, [Rect, Diamond, Terminator, Cylinder, OnPage, Hexagon, Parallelogram, Rect]);
    assert_eq!(d.links.len(), 3 + 4 + 3);
    assert_eq!((d.links[0].text.as_str(), d.links[1].text.as_str()), ("ya", "tidak"));
    assert_eq!(d.links[2].dash, Dash::Dashed);
    assert!(d.links[3].width > 2.0);
    assert_eq!(d.links[7].heads, (Head::None, Head::None));
    assert_eq!(d.links[8].heads.1, Head::Dot);
    assert_eq!(d.links[9].heads, (Head::Arrow, Head::Arrow));
    assert_eq!(d.nodes[0].fill, Some([255, 0, 0]));
}

#[test]
fn compact_arrows_and_edge_names() {
    let d = ok("graph TD\nA-->B\nB-->orders\nB---x1\nA--teks-->C\nA-.titik.->C\nA==tebal==>C");
    assert_eq!(texts(&d), ["A", "B", "orders", "x1", "C"]);
    let labels: Vec<_> = d.links.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(labels, ["", "", "", "teks", "titik", "tebal"]);
}

#[test]
fn subgraphs_hold_their_shapes() {
    let d =
        ok("flowchart TD\nsubgraph one [Pertama]\nA --> B\nsubgraph two\nC\nend\nend\nX --> one\nB --> C");
    assert_eq!(d.groups.len(), 2);
    assert_eq!(d.groups[1].parent, Some(0));
    assert_eq!(pairs(&d)[1].1, Spot::Group(0));
    let elems = d.elements(&Style::default());
    let rect = |id: Id| elems.iter().find(|e| e.id == id).unwrap().shape().unwrap().1;
    let n = d.nodes.len() as Id;
    let c = texts(&d).iter().position(|t| *t == "C").unwrap() as Id + 1;
    assert!(rect(n + 1).contains_rect(rect(n + 2)) && rect(n + 2).contains_rect(rect(c)));
    assert!(rect(n + 1).contains_rect(rect(1)) && !rect(n + 1).intersects(rect(n)));
}

/// Beberapa diagram ruwet untuk dilihat mata.
#[test]
fn screenshot_messy_texts() {
    let sources = [
        "flowchart LR\nA[Lint] --> B[Build]\nB --> C[Test]\nC --> D{Ok?}\nD -->|yes| E[Deploy]\nD -->|no| A\nA --> E\nE --> F[Done]\nB --> F\nC --> C",
        "flowchart TD\nsubgraph api [Backend]\nauth[Auth] --> user[User service]\nuser --> db[(Database)]\nend\nsubgraph web [Frontend]\nhome[Home] --> login[Login]\nend\nlogin --> auth\nhome --> cdn[CDN]\nweb --> log[Logs]\napi --> log",
        "stateDiagram-v2\n[*] --> Idle\nIdle --> Running : start\nRunning --> Idle : stop\nRunning --> Paused : pause\nPaused --> Running : resume\nRunning --> [*]\nstate Paused {\n[*] --> Waiting\n}",
    ];
    for (i, s) in sources.iter().enumerate() {
        let mut doc = Doc::default();
        doc.pages[0].elements = ok(s).elements(&Style::default());
        let h = harness(doc);
        std::fs::write(shots().join(format!("text-{i}.png")), h.state().render_png(false, true).unwrap())
            .unwrap();
    }
}

#[test]
fn states_er_and_mindmap() {
    let d = ok(
        "stateDiagram-v2\n[*] --> Still\nStill --> Moving : go\nMoving --> [*]\nstate \"Long name\" as L\nL --> Still",
    );
    assert_eq!(d.nodes.len(), 5);
    assert!(texts(&d).contains(&"Long name"));
    let d = ok(
        "erDiagram\nCUSTOMER ||--o{ ORDER : places\nCUSTOMER {\nstring name PK \"the name\"\nint age\n}\nORDER }|..|| ITEM : has",
    );
    assert_eq!(d.nodes[0].text, "CUSTOMER\nname: string PK\nage: int");
    assert_eq!(d.links[0].heads, (Head::One, Head::ZeroMany));
    assert_eq!(d.links[1].heads, (Head::OneMany, Head::One));
    let d = ok("mindmap\n  root((Akar))\n    A\n      A1\n    B\n");
    assert_eq!(texts(&d), ["Akar", "A", "A1", "B"]);
    assert_eq!(pairs(&d)[1], (Spot::Node(1), Spot::Node(2)));
}

#[test]
fn sql_tables_keys_and_relations() {
    let d = ok(
        "-- skema\nCREATE TABLE IF NOT EXISTS `shop`.`users` (\n `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,\n \
        name varchar(100) DEFAULT 'a, b; c', price DECIMAL(10,2), key VARCHAR(5),\n PRIMARY KEY (`id`), KEY idx_name (name)\n) ENGINE=InnoDB;\n\
        create table orders (id serial primary key, user_id int references users(id) on delete cascade, boss int,\n\
        CONSTRAINT fk FOREIGN KEY (boss) REFERENCES orders (id));\n\
        CREATE TABLE [dbo].[tags] ([id] INT);\nALTER TABLE ONLY public.tags ADD CONSTRAINT t FOREIGN KEY (id) REFERENCES public.users(id);",
    );
    assert_eq!(
        d.nodes[0].text,
        "users\nid: bigint PK\nname: varchar(100)\nprice: decimal(10,2)\nkey: varchar(5)"
    );
    assert_eq!(d.nodes[1].text, "orders\nid: serial PK\nuser_id: int FK\nboss: int FK");
    assert_eq!(d.nodes[2].text, "tags\nid: int FK");
    let s = Spot::Node;
    assert_eq!(pairs(&d), [(s(0), s(1)), (s(1), s(1)), (s(0), s(2))]);
}

#[test]
fn errors_name_the_line_and_plain_text_is_left_alone() {
    assert!(err("flowchart TD\nA --> B\nA --> [").contains("Line 3"));
    assert!(err("journey\ntitle A").contains("journey"));
    assert!(err("sequenceDiagram\nA->>B: hi\napa ini").contains("Line 3"));
    assert!(err("classDiagram\nA <|-- B\nclass").contains("Line 3"));
    assert!(err("mindmap\n a\n b").contains("one root"));
    assert!(err("CREATE TABLE a (id int").contains("closing"));
    assert!(err("graph TD\nend").contains("Line 2"));
    for s in [
        "",
        "halo",
        "graph paper is nice",
        "timeline kita mepet",
        "pie",
        "we create a table (big)",
        "state",
        "{",
    ] {
        if s != "pie" {
            assert!(text::read(s).is_none(), "{s:?}");
        }
    }
    // Potongan acak nggak boleh bikin panik.
    let full = "flowchart TD\nA[\"é\"] -- ñ --> B{x} & C[/y\\]:::k@{ a: b }\nsubgraph s [t]\nend";
    let sql = "CREATE TABLE a (id int primary key, constraint, b int references c(d), key, foreign key (x) references);";
    for source in [
        full,
        sql,
        "erDiagram\nA ||--o{ B : é\nC {\nint é\n}",
        SEQUENCE,
        CLASSES,
        "stateDiagram\nstate \"é\" as X {\n[*] --> Y : z\n}",
    ] {
        for (i, _) in source.char_indices() {
            if let Some(Ok(p)) = text::read(&source[..i]) {
                p.elements(&Style::default());
            }
        }
    }
}

#[test]
fn pasting_mermaid_makes_shapes_and_undo_removes_them() {
    let mut h = harness(Doc::default());
    h.event(Event::Paste("flowchart TD\nA --> B".into()));
    h.run_steps(4);
    assert_eq!(h.state().editor.elems().len(), 3);
    h.state_mut().queue.push(Command::Undo);
    h.run_steps(3);
    assert!(h.state().editor.elems().is_empty());
    let old = shape(&mut h, ShapeKind::Rect, -400.0, -400.0, 2000.0, 1600.0);
    h.event(Event::Paste("mindmap\n  A\n    B".into()));
    h.run_steps(4);
    let ed = &h.state().editor;
    let used = ed.get(old).unwrap().shape().unwrap().1;
    let mut rest = ed.elems().iter().filter(|e| e.id != old).filter_map(|e| e.shape());
    assert!(rest.all(|s| !s.1.intersects(used)), "menumpuk isi yang sudah ada");
    for _ in 0..2 {
        h.state_mut().queue.push(Command::Undo);
        h.run_steps(3);
    }
    h.event(Event::Paste("just a note".into()));
    h.run_steps(4);
    assert_eq!(h.state().editor.elems().len(), 1);
}

#[test]
fn text_dialog_previews_and_inserts() {
    let mut h = harness(Doc::default());
    h.get_by_label("Diagram from text").click();
    h.run_steps(4);
    h.get_by_label("Tables").click();
    h.run_steps(4);
    shot(&mut h, "text-dialog.png");
    h.get_by_label("Insert").click();
    h.run_steps(4);
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().editor.elems().len(), 3);
    shot(&mut h, "text-inserted.png");
}

#[test]
fn templates_never_replace_work() {
    let mut h = harness(Doc::default());
    h.get_by_label("Browse templates").click();
    h.run_steps(4);
    shot(&mut h, "templates.png");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Flowchart").click();
    h.run_steps(4);
    let ed = &h.state().editor;
    assert_eq!((ed.doc.pages.len(), ed.doc.pages[0].name.as_str()), (1, "Flowchart"));
    let first = ed.elems().len();
    h.state_mut().queue.push(Command::Templates);
    h.run_steps(4);
    h.get_by_label("Org chart").click();
    h.run_steps(4);
    let ed = &h.state().editor;
    assert_eq!((ed.doc.pages.len(), ed.doc.pages[1].name.as_str()), (2, "Org chart"));
    assert_eq!(ed.doc.pages[0].elements.len(), first);
}

#[test]
fn every_template_draws() {
    for (i, t) in templates::ALL.iter().enumerate() {
        let elems = (t.build)(&Style::default());
        let ids: std::collections::HashSet<Id> = elems.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), elems.len(), "{} punya id kembar", t.name);
        let mut doc = Doc::default();
        doc.pages[0].elements = elems;
        let mut h = harness(doc);
        h.state_mut().editor.fit(false);
        h.run_steps(3);
        std::fs::write(shots().join(format!("template-{i}.png")), h.state().render_png(false, true).unwrap())
            .unwrap();
    }
}

#[test]
fn pdf_has_one_page_per_drawing() {
    let mut doc = demo();
    doc.pages.push(Page { name: "Kosong".into(), ..Page::default() });
    let mut er = (templates::ALL[1].build)(&Style::default());
    er[0].text = "Nilai é → 你好".into();
    doc.pages.push(Page { name: "ER".into(), elements: er, ..Page::default() });
    let h = harness(doc);
    let pdf = h.state().render_pdf(&h.ctx).unwrap();
    std::fs::write(shots().join("export.pdf"), &pdf).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let raw = String::from_utf8_lossy(&pdf);
    assert_eq!(raw.matches("/MediaBox").count(), 2);
    let h = harness(Doc::default());
    assert!(h.state().render_pdf(&h.ctx).is_err());
}

#[test]
fn copy_as_image_puts_a_picture_on_the_clipboard() {
    let mut h = harness(demo());
    h.state_mut().editor.selection = vec![2];
    h.state_mut().queue.push(Command::CopyImage);
    let mut found = None;
    for _ in 0..3 {
        h.step();
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyImage(i) = c {
                found = Some(i.clone());
            }
        }
    }
    let img = found.expect("gambar tersalin");
    assert!(img.resolution()[0] > 100 && img.pixels()[0] == egui::Color32::WHITE);
}

const SEQUENCE: &str = "sequenceDiagram
    autonumber
    actor U as Pelanggan é
    participant A as Aplikasi
    participant S as Server
    U->>+A: Tekan bayar
    A->>S: Buat pembayaran
    Note over A,S: Token berlaku 5 menit
    loop tiap 2 detik
        A->>S: Cek status
        S-->>A: Status
    end
    alt lunas
        S-->>A: Struk
        A->>A: Simpan struk
    else ditolak
        S--xA: Alasan
    end
    A-->>-U: Hasil";

const CLASSES: &str = "classDiagram
    direction TD
    class Akun~T~ {
        <<abstract>>
        +pemilik: String
        -saldo: int
        +setor(jumlah: int) bool
    }
    class Tabungan[\"Tabungan é\"]
    Tabungan : +bunga() float
    Akun <|-- Tabungan
    Akun <|.. Giro : punya
    Bank \"1\" o-- \"*\" Akun
    Bank *-- Cabang";

fn elements(s: &str) -> Vec<Element> {
    text::read(s).unwrap().unwrap().elements(&Style::default())
}

fn picture(name: &str, elements: Vec<Element>) -> Vec<Element> {
    let mut doc = Doc::default();
    doc.pages[0].elements = elements;
    let h = harness(doc);
    std::fs::write(shots().join(name), h.state().render_png(false, true).unwrap()).unwrap();
    h.state().editor.elems().to_vec()
}

#[test]
fn sequence_diagram_keeps_its_order() {
    let v = picture("sequence.png", elements(SEQUENCE));
    let lines: Vec<&Element> = v.iter().filter(|e| e.is_lifeline()).collect();
    assert_eq!(
        lines.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
        ["Pelanggan é", "Aplikasi", "Server"]
    );
    let messages: Vec<(&str, usize)> =
        v.iter().filter_map(|e| Some((e.text.as_str(), e.connector()?.a.bind?.row?))).collect();
    assert_eq!(messages.len(), 8);
    assert_eq!(messages[0].0, "1. Tekan bayar");
    assert!(messages.windows(2).all(|w| w[0].1 < w[1].1), "{messages:?}");
    // Semuanya muat di sepanjang garisnya.
    let r = lines[0].shape().unwrap().1;
    assert!(lines[0].row_middle(messages[7].1).unwrap() < r.max.y);
}

#[test]
fn class_diagram_members_and_relations() {
    let v = picture("class.png", elements(CLASSES));
    let of = |t: &str| v.iter().find(|e| e.text.starts_with(t)).unwrap_or_else(|| panic!("{t}"));
    assert_eq!(
        of("«abstract»").text,
        "«abstract» Akun<T>\n+pemilik: String\n-saldo: int\n--\n+setor(jumlah: int) bool"
    );
    assert_eq!(of("Tabungan").text, "Tabungan é\n+bunga() float");
    let links: Vec<&Element> = v.iter().filter(|e| e.connector().is_some()).collect();
    let heads: Vec<Head> = links.iter().map(|e| e.connector().unwrap().a.head).collect();
    assert_eq!(heads, [Head::Hollow, Head::Hollow, Head::OpenDiamond, Head::Diamond]);
    assert_eq!(links[2].connector().unwrap().ends, ["1", "*"]);
}

/// Ditulis jadi Mermaid lalu dibaca lagi, isinya harus sama.
#[test]
fn mermaid_export_reads_back_the_same() {
    let sources = [
        "flowchart LR\nA([Mulai]) --> B{\"Oke? \\\"ya\\\"\"}\nB -->|ya| C[Simpan]\nB -.->|tidak| A\nC === D[(DB)]\nC <--> E((x))\nstyle A fill:#c8f0d0\nsubgraph S [Kotak]\nC\nD\nend",
        "erDiagram\nCUSTOMER ||--o{ ORDER : places\nCUSTOMER {\n int id PK\n text name\n}\nORDER {\n int id PK\n int customer_id FK\n}",
        "stateDiagram-v2\n[*] --> A\nA --> B : go",
        CLASSES,
        SEQUENCE,
    ];
    for s in sources {
        let first = picture("export.png", elements(s));
        let one = crate::formats::mermaid::write(&first).unwrap();
        assert_eq!(one.skipped, 0, "{}", one.text);
        let second = picture("export.png", elements(&one.text));
        let two = crate::formats::mermaid::write(&second).unwrap();
        let sorted = |s: &str| {
            let mut v: Vec<String> = s.lines().map(|l| l.trim().to_owned()).collect();
            v.sort();
            v
        };
        println!("{}", one.text);
        let labels = |v: &[Element]| {
            let mut v: Vec<String> = v.iter().map(|e| e.text.clone()).collect();
            v.sort();
            v
        };
        assert_eq!(labels(&first), labels(&second), "{}", one.text);
        assert_eq!(sorted(&one.text).len(), sorted(&two.text).len(), "{}\n{}", one.text, two.text);
    }
    assert!(crate::formats::mermaid::write(&[]).is_none());
}

#[test]
fn copy_as_mermaid_has_a_fence() {
    let mut h = harness(demo());
    h.state_mut().queue.push(Command::CopyMermaid);
    h.step();
    let copied = h.output().platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(t) => Some(t.clone()),
        _ => None,
    });
    let copied = copied.unwrap();
    assert!(copied.starts_with("```mermaid\nflowchart LR\n") && copied.ends_with("```\n"), "{copied}");
    assert!(copied.contains("|\"yes\"|"));
}

#[test]
fn messages_slide_along_their_lifelines() {
    let mut doc = Doc::default();
    doc.pages[0].elements = elements("sequenceDiagram\nA->>B: satu\nB->>A: dua");
    let mut h = harness(doc);
    let id = h.state().editor.elems().iter().find(|e| e.text == "satu").unwrap().id;
    let before = path(&h, id);
    let p = before[0].lerp(before[1], 0.2);
    drag(&mut h, p, p + vec2(0.0, 40.0));
    let after = path(&h, id);
    assert_eq!(after[0].y, before[0].y + 40.0);
    assert_eq!(after[1].y, before[1].y + 40.0);
    // Peserta digeser: pesannya ikut.
    let a = h.state().editor.elems().iter().find(|e| e.is_lifeline()).unwrap().id;
    h.state_mut().editor.shift(&[a], vec2(-100.0, 0.0));
    h.run_steps(2);
    assert_eq!(path(&h, id)[0].x, after[0].x - 100.0);
}
