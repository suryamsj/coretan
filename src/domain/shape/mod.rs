//! Katalog shape. Satu shape = satu baris di tabel `shapes!` + satu fungsi gambar.
mod basic;
mod bpmn;
mod data;
mod figure;
mod flowchart;
mod infra;
mod software;

pub use figure::Path;
use figure::{Area, Figure, Label};
pub use software::lifeline_head;

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

labeled_enum!(Category {
    Basic => "Basic",
    Flowchart => "Flowchart",
    Bpmn => "Business process (BPMN)",
    Data => "Data and storage",
    Software => "Software and UML",
    Infra => "Devices and network",
});

/// Susun `ShapeKind` dari tabel. Nama varian ikut tersimpan di file, jadi jangan diganti.
macro_rules! shapes {
    ($($kind:ident: $label:literal, $category:expr, ($w:literal, $h:literal), $draw:path;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
        pub enum ShapeKind { $($kind),+ }

        impl ShapeKind {
            pub const ALL: &'static [ShapeKind] = &[$(ShapeKind::$kind),+];

            pub fn label(self) -> &'static str {
                match self { $(ShapeKind::$kind => $label),+ }
            }
            /// `None` = nggak tampil di palet, dibuat lewat jalan lain.
            pub fn category(self) -> Option<Category> {
                match self { $(ShapeKind::$kind => $category),+ }
            }
            /// Kelipatan 20, jadi titik tengahnya pas di grid dan konektor antar shape lurus.
            pub fn default_size(self) -> Vec2 {
                match self { $(ShapeKind::$kind => vec2($w as f32, $h as f32)),+ }
            }
            fn figure(self, a: &Area) -> Figure {
                match self { $(ShapeKind::$kind => $draw(a)),+ }
            }
        }
    };
}

use Category::*;

shapes! {
    Rect: "Rectangle", Some(Basic), (160, 80), basic::rect;
    Rounded: "Rounded", Some(Basic), (160, 80), basic::rounded;
    Ellipse: "Ellipse", Some(Basic), (160, 80), basic::ellipse;
    Triangle: "Triangle", Some(Basic), (140, 120), basic::triangle;
    Trapezoid: "Trapezoid", Some(Basic), (160, 80), basic::trapezoid;
    Pentagon: "Pentagon", Some(Basic), (120, 120), basic::pentagon;
    Octagon: "Octagon", Some(Basic), (120, 120), basic::octagon;
    Star: "Star", Some(Basic), (120, 120), basic::star;
    Heart: "Heart", Some(Basic), (120, 120), basic::heart;
    Plus: "Plus", Some(Basic), (120, 120), basic::plus;
    BlockArrow: "Block arrow", Some(Basic), (160, 80), basic::block_arrow;
    DoubleArrow: "Two-way arrow", Some(Basic), (160, 80), basic::double_arrow;
    Chevron: "Chevron", Some(Basic), (160, 80), basic::chevron;
    Step: "Step", Some(Basic), (160, 80), basic::step;
    Speech: "Speech bubble", Some(Basic), (160, 120), basic::speech;
    Text: "Text", None, (20, 40), basic::bare;
    Image: "Image", None, (160, 80), basic::image;

    Pool: "Swimlane", Some(Flowchart), (720, 360), flowchart::pool;
    Gantt: "Gantt chart", Some(Flowchart), (720, 220), basic::rect;
    Terminator: "Start / end", Some(Flowchart), (160, 60), flowchart::terminator;
    Diamond: "Decision", Some(Flowchart), (160, 120), flowchart::decision;
    Parallelogram: "Input / output", Some(Flowchart), (160, 80), flowchart::input_output;
    Process: "Subprocess", Some(Flowchart), (160, 80), flowchart::subprocess;
    Document: "Document", Some(Flowchart), (160, 80), flowchart::document;
    MultiDocument: "Documents", Some(Flowchart), (160, 100), flowchart::documents;
    Hexagon: "Preparation", Some(Flowchart), (160, 80), flowchart::preparation;
    ManualInput: "Manual input", Some(Flowchart), (160, 80), flowchart::manual_input;
    ManualOperation: "Manual operation", Some(Flowchart), (160, 80), flowchart::manual_operation;
    Delay: "Delay", Some(Flowchart), (120, 80), flowchart::delay;
    Display: "Display", Some(Flowchart), (160, 80), flowchart::display;
    InternalStorage: "Internal storage", Some(Flowchart), (120, 80), flowchart::internal_storage;
    PunchedCard: "Card", Some(Flowchart), (120, 80), flowchart::punched_card;
    Merge: "Merge", Some(Flowchart), (120, 100), flowchart::merge;
    Junction: "Summing junction", Some(Flowchart), (60, 60), flowchart::junction;
    Or: "Or", Some(Flowchart), (60, 60), flowchart::or;
    OnPage: "On-page connector", Some(Flowchart), (60, 60), flowchart::on_page;
    OffPage: "Off-page connector", Some(Flowchart), (80, 80), flowchart::off_page;

    StartEvent: "Start event", Some(Bpmn), (60, 60), bpmn::start;
    MessageStart: "Message event", Some(Bpmn), (60, 60), bpmn::message_start;
    TimerStart: "Timer event", Some(Bpmn), (60, 60), bpmn::timer_start;
    IntermediateEvent: "Intermediate event", Some(Bpmn), (60, 60), bpmn::intermediate;
    EndEvent: "End event", Some(Bpmn), (60, 60), bpmn::end;
    TerminateEvent: "Terminate event", Some(Bpmn), (60, 60), bpmn::terminate;
    Task: "Task", Some(Bpmn), (160, 80), bpmn::task;
    UserTask: "User task", Some(Bpmn), (160, 80), bpmn::user_task;
    ServiceTask: "Service task", Some(Bpmn), (160, 80), bpmn::service_task;
    Collapsed: "Collapsed subprocess", Some(Bpmn), (160, 80), bpmn::collapsed;
    Exclusive: "Exclusive gateway", Some(Bpmn), (60, 60), bpmn::exclusive;
    Parallel: "Parallel gateway", Some(Bpmn), (60, 60), bpmn::parallel;
    Inclusive: "Inclusive gateway", Some(Bpmn), (60, 60), bpmn::inclusive;
    EventGateway: "Event gateway", Some(Bpmn), (60, 60), bpmn::event_gateway;
    DataObject: "Data object", Some(Bpmn), (60, 80), bpmn::data_object;
    Message: "Message", Some(Bpmn), (80, 60), bpmn::message;
    Annotation: "Annotation", Some(Bpmn), (160, 80), bpmn::annotation;

    Cylinder: "Database", Some(Data), (120, 120), data::database;
    Queue: "Queue", Some(Data), (160, 80), data::queue;
    Card: "Table / class", Some(Data), (180, 160), data::table;
    StoredData: "Stored data", Some(Data), (160, 80), data::stored_data;
    Stack: "Data stack", Some(Data), (120, 120), data::stack;
    Bucket: "Bucket", Some(Data), (100, 100), data::bucket;
    Folder: "Folder", Some(Data), (140, 100), data::folder;
    File: "File", Some(Data), (80, 100), data::file;

    Actor: "Actor", Some(Software), (60, 100), software::actor;
    Note: "Note", Some(Software), (140, 120), software::note;
    Package: "Package", Some(Software), (160, 120), software::package;
    Component: "Component", Some(Software), (160, 80), software::component;
    Cube: "Node", Some(Software), (140, 120), software::cube;
    Lifeline: "Lifeline", Some(Software), (160, 320), software::lifeline;
    Browser: "Browser window", Some(Software), (200, 140), software::browser;
    Terminal: "Terminal", Some(Software), (160, 120), software::terminal;
    Gear: "Service", Some(Software), (80, 80), software::gear;

    Cloud: "Cloud", Some(Infra), (160, 80), infra::cloud;
    Server: "Server", Some(Infra), (80, 100), infra::server;
    Desktop: "Desktop", Some(Infra), (100, 80), infra::desktop;
    Laptop: "Laptop", Some(Infra), (120, 80), infra::laptop;
    Phone: "Phone", Some(Infra), (60, 100), infra::phone;
    Router: "Router", Some(Infra), (80, 80), infra::router;
    Switch: "Switch", Some(Infra), (120, 60), infra::switch;
    LoadBalancer: "Load balancer", Some(Infra), (80, 80), infra::load_balancer;
    Firewall: "Firewall", Some(Infra), (100, 80), infra::firewall;
    Globe: "Internet", Some(Infra), (80, 80), infra::globe;
    User: "User", Some(Infra), (80, 80), infra::user;
    Lock: "Lock", Some(Infra), (60, 80), infra::lock;
    Key: "Key", Some(Infra), (100, 60), infra::key;
    Shield: "Shield", Some(Infra), (80, 100), infra::shield;
}

impl ShapeKind {
    pub fn in_category(c: Category) -> impl Iterator<Item = ShapeKind> {
        Self::ALL.iter().copied().filter(move |k| k.category() == Some(c))
    }

    /// Sisi luar shape sebagai poligon tertutup.
    pub fn outline(self, r: Rect) -> Vec<Pos2> {
        self.figure(&Area::new(r, 0.0)).outline
    }

    /// Garis yang digambar. `title` = tinggi baris judul.
    pub fn strokes(self, r: Rect, title: f32) -> Vec<Path> {
        self.figure(&Area::new(r, title)).strokes
    }

    pub fn label_below(self) -> bool {
        let unit = Rect::from_min_size(Pos2::ZERO, self.default_size());
        matches!(self.figure(&Area::new(unit, 0.0)).label, Label::Below)
    }

    /// Area label, di dalam atau di bawah shape.
    pub fn label_rect(self, r: Rect) -> Rect {
        match self.figure(&Area::new(r, 0.0)).label {
            Label::Inside(area) => area,
            Label::Below => {
                let w = r.width().max(180.0);
                Rect::from_min_size(pos2(r.center().x - w / 2.0, r.max.y + 4.0), vec2(w, 28.0))
            }
        }
    }
}
