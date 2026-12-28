//! Geometri murni: posisi shape, garis, dan jalur konektor.
mod connector;
mod ortho;
mod placed;
mod polyline;

pub use connector::{COPY_STEP, Spot, connector_path, exit_dir};
pub use placed::{Geo, rotated_aabb};
pub use polyline::*;
