//! Geometri murni: posisi shape, garis, dan jalur konektor.
mod connector;
mod ortho;
mod placed;
mod polyline;

pub use connector::{COPY_STEP, CORNER, Spot, connector_path, elbow_corners, exit_dir};
pub use placed::{Geo, rotated_aabb};
pub use polyline::*;
