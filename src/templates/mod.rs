//! Diagram contoh siap pakai.
mod board;
mod study;
mod system;
mod work;

use crate::domain::{Element, Style};
pub use system::online_store;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Study,
    Work,
    /// Bisa langsung disimulasikan.
    System,
}

impl Topic {
    pub const ALL: [Topic; 3] = [Topic::Study, Topic::Work, Topic::System];

    pub fn label(self) -> &'static str {
        match self {
            Topic::Study => "For study",
            Topic::Work => "For work",
            Topic::System => "Ready to simulate",
        }
    }
}

pub struct Template {
    pub name: &'static str,
    pub topic: Topic,
    /// `Style` dipakai untuk font dan tingkat coretannya.
    pub build: fn(&Style) -> Vec<Element>,
}

pub const ALL: &[Template] = &[
    Template { name: "Flowchart", topic: Topic::Study, build: study::flowchart },
    Template { name: "ER diagram", topic: Topic::Study, build: study::er },
    Template { name: "Use case diagram", topic: Topic::Study, build: study::use_case },
    Template { name: "Mind map", topic: Topic::Study, build: study::mind_map },
    Template { name: "Research framework", topic: Topic::Study, build: study::research },
    Template { name: "Org chart", topic: Topic::Work, build: work::org_chart },
    Template { name: "Business process", topic: Topic::Work, build: work::process },
    Template { name: "System architecture", topic: Topic::Work, build: work::architecture },
    Template { name: "Project timeline", topic: Topic::Work, build: work::timeline },
    Template { name: "Gantt chart", topic: Topic::Work, build: work::gantt },
    Template { name: "Simple web app", topic: Topic::System, build: system::web_app },
    Template { name: "Online store", topic: Topic::System, build: system::online_store },
    Template { name: "Mobile app", topic: Topic::System, build: system::mobile_app },
    Template { name: "AI chatbot", topic: Topic::System, build: system::ai_chatbot },
    Template { name: "Blog behind a CDN", topic: Topic::System, build: system::blog },
    Template { name: "Ride tracking", topic: Topic::System, build: system::ride_tracking },
];
