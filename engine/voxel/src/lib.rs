//! Reusable block worlds for authoring, simulation and rendering.
//!
//! One block occupies a unit cube with its lower corner at the integer cell.
//! Y points up. A chunk spans the full height, with signed (x, z) coordinates.
//! Serialize [WorldData] for scene files and saves. [World] is the live state.

mod mesh;
mod motion;
mod ray;
mod sandbox;
mod world;

pub use mesh::Quad;
pub use motion::*;
pub use ray::Hit;
pub use sandbox::*;
pub use world::*;
