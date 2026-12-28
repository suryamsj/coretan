//! Template untuk kuliah.
use super::board::*;
use crate::domain::layout::Flow;
use crate::domain::*;
use crate::formats::text::{self, diagram::*};

/// Sebagian template ditulis sebagai teks, sama seperti yang bisa ditempel orang.
pub fn from_text(source: &str, look: &Style) -> Vec<Element> {
    match text::read(source) {
        Some(Ok(p)) => p.diagram.elements(look),
        _ => unreachable!("teks template selalu valid"),
    }
}

pub fn flowchart(look: &Style) -> Vec<Element> {
    from_text(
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
        look,
    )
}

pub fn er(look: &Style) -> Vec<Element> {
    from_text(
        "CREATE TABLE students (id INT PRIMARY KEY, name VARCHAR(100), email VARCHAR(100));
         CREATE TABLE lecturers (id INT PRIMARY KEY, name VARCHAR(100));
         CREATE TABLE courses (id INT PRIMARY KEY, title VARCHAR(100), credits INT,
           lecturer_id INT REFERENCES lecturers(id));
         CREATE TABLE enrollments (id INT PRIMARY KEY, student_id INT REFERENCES students(id),
           course_id INT REFERENCES courses(id), grade CHAR(2));",
        look,
    )
}

pub fn use_case(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    b.shape(ShapeKind::Rect, [160.0, 0.0, 400.0, 480.0], "", Some(GRAY));
    b.text(180.0, 14.0, 18.0, "Library system");
    let cases = ["Search books", "Borrow a book", "Return a book", "Manage the catalog"];
    let ids: Vec<Id> = cases
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let fill = if i == 3 { APRICOT } else { BLUE };
            b.shape(ShapeKind::Ellipse, [260.0, 60.0 + 100.0 * i as f32, 200.0, 70.0], c, Some(fill))
        })
        .collect();
    let member = b.shape(ShapeKind::Actor, [0.0, 140.0, 60.0, 100.0], "Member", None);
    let librarian = b.shape(ShapeKind::Actor, [660.0, 240.0, 60.0, 100.0], "Librarian", None);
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
        look,
    )
}

pub fn research(look: &Style) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Down);
    let mut add = |shape, text: &str, fill| d.node(Node::new(shape, text).fill(fill));
    let problem = add(ShapeKind::Rounded, "Research problem", ROSE);
    let theory = add(ShapeKind::Document, "Theory and past studies", SKY);
    let field = add(ShapeKind::Document, "Field observation", SKY);
    let hypothesis = add(ShapeKind::Hexagon, "Hypothesis", YELLOW);
    let method = add(ShapeKind::Rect, "Method and instruments", BLUE);
    let data = add(ShapeKind::Cylinder, "Data collection", BLUE);
    let analysis = add(ShapeKind::Rect, "Analysis", BLUE);
    let answer = add(ShapeKind::Diamond, "Hypothesis supported?", YELLOW);
    let conclusion = add(ShapeKind::Rounded, "Conclusion", GREEN);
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
    d.links.push(Link::new(answer, conclusion).label("Yes"));
    d.links.push(Link::new(answer, hypothesis).label("No, revise").dashed());
    d.elements(look)
}
