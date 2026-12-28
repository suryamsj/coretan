//! Diagram contoh siap pakai.
mod board;
mod study;
mod work;

use crate::domain::{Element, Style};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Study,
    Work,
}

impl Topic {
    pub const ALL: [Topic; 2] = [Topic::Study, Topic::Work];

    pub fn label(self) -> &'static str {
        match self {
            Topic::Study => "For study",
            Topic::Work => "For work",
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
    Template { name: "Online store, ready to simulate", topic: Topic::Work, build: work::online_store },
    Template { name: "Project timeline", topic: Topic::Work, build: work::timeline },
];
