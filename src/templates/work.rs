//! Template untuk kerja.
use super::board::*;
use super::study::from_text;
use crate::domain::layout::Flow;
use crate::domain::*;
use crate::formats::text::diagram::*;

pub fn org_chart(look: &Style) -> Vec<Element> {
    from_text(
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
        look,
    )
}

pub fn process(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    for (i, lane) in ["Employee", "Manager", "Finance"].iter().enumerate() {
        let y = i as f32 * 160.0;
        b.shape(ShapeKind::Rect, [0.0, y, 1000.0, 160.0], "", (i % 2 == 0).then_some(GRAY));
        b.text(16.0, y + 12.0, 16.0, lane);
    }
    use Side::*;
    let start = b.shape(ShapeKind::Terminator, [60.0, 50.0, 140.0, 60.0], "Start", Some(GREEN));
    let form = b.shape(ShapeKind::Document, [280.0, 40.0, 160.0, 80.0], "Purchase request", Some(BLUE));
    let check = b.shape(ShapeKind::Diamond, [280.0, 180.0, 160.0, 120.0], "Approved?", Some(YELLOW));
    let pay = b.shape(ShapeKind::Rect, [560.0, 360.0, 160.0, 80.0], "Pay the vendor", Some(BLUE));
    let file = b.shape(ShapeKind::Cylinder, [800.0, 350.0, 120.0, 100.0], "Records", None);
    let done = b.shape(ShapeKind::Terminator, [790.0, 50.0, 140.0, 60.0], "Received", Some(GREEN));
    b.link((start, Right), (form, Left), "");
    b.link((form, Bottom), (check, Top), "");
    b.link((check, Right), (pay, Top), "Yes");
    b.link((check, Left), (form, Left), "No");
    b.link((pay, Right), (file, Left), "");
    b.link((file, Top), (done, Bottom), "");
    b.elems
}

pub fn architecture(look: &Style) -> Vec<Element> {
    let mut d = Diagram::new(Flow::Right);
    d.groups.push(Group { title: "Services".into(), parent: None });
    let mut add =
        |shape, text: &str, fill: Option<Rgb>, group| d.node(Node { fill, group, ..Node::new(shape, text) });
    let user = add(ShapeKind::User, "Users", Some(APRICOT), None);
    let balancer = add(ShapeKind::LoadBalancer, "Load balancer", Some(SKY), None);
    let orders = add(ShapeKind::Rounded, "Orders API", Some(BLUE), Some(0));
    let accounts = add(ShapeKind::Rounded, "Accounts API", Some(BLUE), Some(0));
    let db = add(ShapeKind::Cylinder, "PostgreSQL", Some(GREEN), None);
    let queue = add(ShapeKind::Queue, "Email queue", Some(YELLOW), None);
    let worker = add(ShapeKind::Gear, "Worker", Some(APRICOT), None);
    d.links.push(Link::new(user, balancer).label("HTTPS"));
    let services = Spot::Group(0);
    d.links.push(Link { to: services, ..Link::new(balancer, orders) });
    d.links.push(Link { from: services, ..Link::new(accounts, db) });
    d.links.push(Link { from: services, ..Link::new(orders, queue) });
    d.links.push(Link::new(queue, worker));
    d.elements(look)
}

pub fn timeline(look: &Style) -> Vec<Element> {
    let mut b = Board::new(look);
    let phases = [
        ("Week 1", "Kickoff", "Goals and scope agreed", ROSE),
        ("Weeks 2-3", "Design", "Wireframes reviewed", APRICOT),
        ("Weeks 4-7", "Build", "Core features ready", YELLOW),
        ("Week 8", "Test", "Bugs fixed", GREEN),
        ("Week 9", "Launch", "Released to customers", BLUE),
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
