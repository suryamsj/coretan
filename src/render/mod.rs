//! Elemen jadi primitif gambar, lalu dilukis ke layar.
pub mod color;
pub mod fonts;
mod gantt;
pub mod paint;
mod rough;
pub mod scene;
pub mod text;
pub mod textures;
mod view;

pub use color::{logo_color, themed};
pub use scene::Scene;
pub use textures::Textures;
pub use view::View;
