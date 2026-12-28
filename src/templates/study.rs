//! Template untuk kuliah.
use super::board::*;
use crate::domain::layout::Flow;
use crate::domain::*;
use crate::formats::text::{self, diagram::*};
use crate::lang::pick;

/// Sebagian template ditulis sebagai teks, sama seperti yang bisa ditempel orang.
pub fn from_text(source: &str, look: &Style) -> Vec<Element> {
    match text::read(source) {
        Some(Ok(p)) => p.elements(look),
        _ => unreachable!("teks template selalu valid"),
    }
}

pub fn flowchart(look: &Style) -> Vec<Element> {
    from_text(
        pick(
            "flowchart TD
        start([Start]) --> input[/Enter score/]
        input --> valid{Score between 0 and 100?}
        valid -->|No| error[Show an error]
        error --> input
        valid -->|Yes| pass{Score at least 60?}
        pass -->|Yes| passed[Passed]
        pass -->|No| retake[Retake the exam]
        passed --> stop([End])
        retake --> stop
        style start fill:#c8f0d0
        style stop fill:#c8f0d0
        style input fill:#d2deff
        style valid fill:#fff0ad
        style pass fill:#fff0ad
        style error fill:#ffd6d6",
            "flowchart TD
        start([Mulai]) --> input[/Masukkan nilai/]
        input --> valid{Nilai antara 0 dan 100?}
        valid -->|Tidak| error[Tampilkan pesan salah]
        error --> input
        valid -->|Ya| pass{Nilai minimal 60?}
        pass -->|Ya| passed[Lulus]
        pass -->|Tidak| retake[Ikut remedial]
        passed --> stop([Selesai])
        retake --> stop
        style start fill:#c8f0d0
        style stop fill:#c8f0d0
        style input fill:#d2deff
        style valid fill:#fff0ad
        style pass fill:#fff0ad
        style error fill:#ffd6d6",
        ),
        look,
    )
}

pub fn er(look: &Style) -> Vec<Element> {
    from_text(
        pick(
            "CREATE TABLE students (id INT PRIMARY KEY, name VARCHAR(100), email VARCHAR(100));
         CREATE TABLE lecturers (id INT PRIMARY KEY, name VARCHAR(100));
         CREATE TABLE courses (id INT PRIMARY KEY, title VARCHAR(100), credits INT,
           lecturer_id INT REFERENCES lecturers(id));
         CREATE TABLE enrollments (id INT PRIMARY KEY, student_id INT REFERENCES students(id),
           course_id INT REFERENCES courses(id), grade CHAR(2));",
            "CREATE TABLE mahasiswa (id INT PRIMARY KEY, nama VARCHAR(100), email VARCHAR(100));
         CREATE TABLE dosen (id INT PRIMARY KEY, nama VARCHAR(100));
         CREATE TABLE mata_kuliah (id INT PRIMARY KEY, nama VARCHAR(100), sks INT,
           dosen_id INT REFERENCES dosen(id));
         CREATE TABLE krs (id INT PRIMARY KEY, mahasiswa_id INT REFERENCES mahasiswa(id),
           mata_kuliah_id INT REFERENCES mata_kuliah(id), nilai CHAR(2));",
        ),
        look,
    )
}

pub fn use_case(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    b.shape(ShapeKind::Rect, [160.0, 0.0, 400.0, 480.0], "", Some(GRAY));
    b.text(180.0, 14.0, 18.0, pick("Library system", "Sistem perpustakaan"));
    let cases = [
        pick("Search books", "Cari buku"),
        pick("Borrow a book", "Pinjam buku"),
        pick("Return a book", "Kembalikan buku"),
        pick("Manage the catalog", "Kelola katalog"),
    ];
    let ids: Vec<Id> = cases
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let fill = if i == 3 { APRICOT } else { BLUE };
            b.shape(ShapeKind::Ellipse, [260.0, 60.0 + 100.0 * i as f32, 200.0, 70.0], c, Some(fill))
        })
        .collect();
    let member = b.shape(ShapeKind::Actor, [0.0, 140.0, 60.0, 100.0], pick("Member", "Anggota"), None);
    let librarian =
        b.shape(ShapeKind::Actor, [660.0, 240.0, 60.0, 100.0], pick("Librarian", "Pustakawan"), None);
    for c in &ids[..3] {
        b.line(member, *c);
    }
    for c in &ids[1..] {
        b.line(librarian, *c);
    }
    b.elems
}

pub fn mind_map(look: &Style) -> Vec<Element> {
    from_text(
        pick(
            "mindmap
  root((Final project))
    Topic
      Interests
      Data available
    Literature
      Journals
      Past theses
    Method
      Sampling
      Analysis
    Schedule
      Proposal
      Defense",
            "mindmap
  root((Tugas akhir))
    Topik
      Minat
      Data yang ada
    Pustaka
      Jurnal
      Skripsi terdahulu
    Metode
      Sampel
      Analisis
    Jadwal
      Seminar proposal
      Sidang",
        ),
        look,
    )
}

pub fn research(look: &Style) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Down);
    let mut add = |shape, text: &str, fill| d.node(Node::new(shape, text).fill(fill));
    let problem = add(ShapeKind::Rounded, pick("Research problem", "Rumusan masalah"), ROSE);
    let theory = add(ShapeKind::Document, pick("Theory and past studies", "Kajian pustaka"), SKY);
    let field = add(ShapeKind::Document, pick("Field observation", "Observasi lapangan"), SKY);
    let hypothesis = add(ShapeKind::Hexagon, pick("Hypothesis", "Hipotesis"), YELLOW);
    let method = add(ShapeKind::Rect, pick("Method and instruments", "Metode dan instrumen"), BLUE);
    let data = add(ShapeKind::Cylinder, pick("Data collection", "Pengumpulan data"), BLUE);
    let analysis = add(ShapeKind::Rect, pick("Analysis", "Analisis"), BLUE);
    let answer = add(ShapeKind::Diamond, pick("Hypothesis supported?", "Hipotesis terbukti?"), YELLOW);
    let conclusion = add(ShapeKind::Rounded, pick("Conclusion", "Kesimpulan"), GREEN);
    for (a, b) in [
        (problem, theory),
        (problem, field),
        (theory, hypothesis),
        (field, hypothesis),
        (hypothesis, method),
        (method, data),
        (data, analysis),
        (analysis, answer),
    ] {
        d.links.push(Link::new(a, b));
    }
    d.links.push(Link::new(answer, conclusion).label(pick("Yes", "Ya")));
    d.links.push(Link::new(answer, hypothesis).label(pick("No, revise", "Tidak, perbaiki")).dashed());
    d.elements(look)
}
