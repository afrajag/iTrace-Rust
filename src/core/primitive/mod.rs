mod triangle_mesh;
pub use triangle_mesh::TriangleMesh;

mod hair;
pub use hair::Hair;

pub mod box_shape;
pub mod plane_shape;
pub mod sphere_shape;
pub mod cylinder_shape;
pub mod sphere_flake;
pub mod cornell_box;
pub mod background;
pub mod banchoff_surface;
pub mod particle_surface;
pub mod julia_fractal;
pub mod torus;
pub mod quad_mesh;

pub use box_shape::BoxShape;
pub use plane_shape::PlaneShape;
pub use sphere_shape::SphereShape;
pub use cylinder_shape::CylinderShape;
pub use sphere_flake::SphereFlake;
pub use cornell_box::CornellBox;
pub use background::Background;
pub use banchoff_surface::BanchoffSurface;
pub use particle_surface::ParticleSurface;
pub use julia_fractal::JuliaFractal;
pub use torus::Torus;
pub use quad_mesh::QuadMesh;
