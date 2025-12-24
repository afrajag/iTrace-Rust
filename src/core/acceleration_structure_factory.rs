use std::sync::Arc;

use crate::core::{AccelerationStructure, PrimitiveList};
use crate::system::{Module, UI};

use crate::core::accel::{BoundingIntervalHierarchy, KDTree, NullAccelerator, UniformGrid};

/// Factory that instantiates accelerators; currently only the null accelerator is available.
pub struct AccelerationStructureFactory;

impl AccelerationStructureFactory {
    pub fn create(name: Option<&str>, n: i32, primitives: bool) -> Box<dyn AccelerationStructure> {
        let mut accel_name = name.unwrap_or("auto");
        if accel_name == "auto" {
            accel_name = if primitives {
                if n > 20_000_000 {
                    "uniformgrid"
                } else if n > 2_000_000 {
                    "bih"
                } else if n > 1 {
                    "kdtree"
                } else {
                    "null"
                }
            } else {
                if n > 1 {
                    "bih"
                } else {
                    "null"
                }
            };
        }

        match accel_name {
            "uniformgrid" => Box::new(UniformGrid::default()),
            "kdtree" => Box::new(KDTree::default()),
            "bih" => Box::new(BoundingIntervalHierarchy::default()),
            "null" => Box::new(NullAccelerator::default()),
            other => {
                UI::print_warning(Module::ACCEL, format!("Unrecognized accelerator \"{}\" - using auto fallback", other));
                Self::create(Some("auto"), n, primitives)
            }
        }
    }
}

// Helper to build a NullAccelerator when primitives are absent.
pub fn empty_accelerator(primitives: Arc<dyn PrimitiveList>) -> Box<dyn AccelerationStructure> {
    let mut accel = NullAccelerator::default();
    accel.build(primitives);
    Box::new(accel)
}
