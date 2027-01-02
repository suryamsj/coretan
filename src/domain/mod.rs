//! Aturan inti Coretan. Nggak kenal layar, file, atau sistem operasi;
//! dari egui cuma dipakai tipe matematikanya (`Pos2`, `Rect`, `Vec2`).

/// Enum yang tiap variannya punya nama untuk ditampilkan.
macro_rules! labeled_enum {
    ($name:ident { $($var:ident => $label:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum $name { $($var),+ }
        #[allow(dead_code)] // Nggak semua enum butuh daftar dan namanya.
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str { match self { $($name::$var => $label),+ } }
        }
    };
}

pub mod brand;
mod document;
mod element;
mod gantt;
pub mod geometry;
pub mod images;
mod lanes;
pub mod layout;
mod link;
pub mod notes;
mod relation;
mod reveal;
mod shape;
pub mod sim;
mod stack;
mod style;
mod table;

pub use document::*;
pub use element::*;
pub use gantt::*;
pub use lanes::*;
pub use link::*;
pub use relation::*;
pub use reveal::*;
pub use shape::*;
pub use stack::*;
pub use style::*;
pub use table::*;
