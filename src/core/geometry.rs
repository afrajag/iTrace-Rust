use std::sync::{Arc, Mutex, OnceLock};

use crate::core::{AccelerationStructure, AccelerationStructureFactory, IntersectionState, PrimitiveList, RenderObject, ShadingState, Tesselatable};
use crate::core::accel::NullAccelerator;
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4};
use crate::system::{Module, UI};
use crate::ITraceAPI;

struct GeometryData {
    tesselatable: Option<Box<dyn Tesselatable>>, // owns tesselatable until tessellated
    primitives: Option<Arc<dyn PrimitiveList>>,  // shared primitive aggregate
    accel: Option<Arc<dyn AccelerationStructure>>,
    built_accel: bool,
    built_tess: bool,
    accel_type: Option<String>,
}

impl GeometryData {
    fn new_from_tesselatable(tesselatable: Box<dyn Tesselatable>) -> Self {
        Self { tesselatable: Some(tesselatable), primitives: None, accel: None, built_accel: false, built_tess: false, accel_type: None }
    }

    fn new_from_primitives(primitives: Arc<dyn PrimitiveList>) -> Self {
        Self { tesselatable: None, primitives: Some(primitives), accel: None, built_accel: false, built_tess: true, accel_type: None }
    }
}

/// Geometric object in object space; lazily tesselates and builds accelerators.
pub struct Geometry {
    data: Mutex<GeometryData>,
    frozen_primitives: OnceLock<Arc<dyn PrimitiveList>>,
    frozen_accel: OnceLock<Arc<dyn AccelerationStructure>>,
}

impl Geometry {
    pub fn from_tesselatable(tesselatable: Box<dyn Tesselatable>) -> Self {
        Self {
            data: Mutex::new(GeometryData::new_from_tesselatable(tesselatable)),
            frozen_primitives: OnceLock::new(),
            frozen_accel: OnceLock::new(),
        }
    }

    pub fn from_primitives(primitives: Arc<dyn PrimitiveList>) -> Self {
        Self {
            data: Mutex::new(GeometryData::new_from_primitives(primitives)),
            frozen_primitives: OnceLock::new(),
            frozen_accel: OnceLock::new(),
        }
    }

    pub fn get_num_primitives(&self) -> i32 {
        let mut data = self.data.lock().unwrap();
        if !data.built_tess {
            self.tesselate(&mut data);
        }
        data.primitives.as_ref().map(|p| p.get_num_primitives()).unwrap_or(0)
    }

    pub fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut data = self.data.lock().unwrap();
        if data.primitives.is_none() {
            if let Some(tess) = data.tesselatable.as_ref() {
                if let Some(b) = tess.get_world_bounds(o2w) {
                    return Some(b);
                }
            }
            if !data.built_tess {
                self.tesselate(&mut data);
            }
            if data.primitives.is_none() {
                return None;
            }
        }
        data.primitives.as_ref().and_then(|p| p.get_world_bounds(o2w))
    }

    pub fn intersect(&self, ray: &mut Ray, state: &mut IntersectionState) {
        if let Some(accel) = self.frozen_accel.get() {
            accel.intersect(ray, state);
            return;
        }

        let mut data = self.data.lock().unwrap();
        if !data.built_tess {
            self.tesselate(&mut data);
        }
        if !data.built_accel {
            self.build(&mut data);
        }

        if self.frozen_primitives.get().is_none() {
            if let Some(prims) = data.primitives.clone() {
                let _ = self.frozen_primitives.set(prims);
            }
        }
        if self.frozen_accel.get().is_none() {
            if let Some(accel) = data.accel.clone() {
                let _ = self.frozen_accel.set(accel);
            }
        }

        if let Some(accel) = self.frozen_accel.get() {
            accel.intersect(ray, state);
        } else if let Some(accel) = data.accel.as_ref() {
            accel.intersect(ray, state);
        }
    }

    pub fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(prims) = self.frozen_primitives.get() {
            prims.prepare_shading_state(state);
            return;
        }
        let data = self.data.lock().unwrap();
        if let Some(prims) = data.primitives.as_ref() {
            prims.prepare_shading_state(state);
        }
    }

    pub fn get_baking_primitives(&self) -> Option<Arc<dyn PrimitiveList>> {
        let mut data = self.data.lock().unwrap();
        if !data.built_tess {
            self.tesselate(&mut data);
        }
        if let Some(prims) = data.primitives.as_ref() {
                return prims
                    .get_baking_primitives()
                    .map(|p| Arc::from(p) as Arc<dyn PrimitiveList>);
        }
        None
    }

    pub fn get_primitive_list(&self) -> Option<Arc<dyn PrimitiveList>> {
        if let Some(prims) = self.frozen_primitives.get() {
            return Some(prims.clone());
        }
        let data = self.data.lock().unwrap();
        data.primitives.clone()
    }

    fn tesselate(&self, data: &mut GeometryData) {
        if data.built_tess {
            return;
        }
        if let (Some(tess), None) = (data.tesselatable.as_mut(), data.primitives.as_ref()) {
            UI::print_info(Module::GEOM, "Tesselating geometry ...");
            let generated = tess.tesselate();
            match generated {
                Some(p) => {
                    let count = p.get_num_primitives();
                    UI::print_detailed(Module::GEOM, format!("Tesselation produced {} primitives", count));
                    data.primitives = Some(Arc::from(p));
                }
                None => UI::print_error(Module::GEOM, "Tesselation failed - geometry will be discarded".to_string()),
            }
        }
        data.built_tess = true;
    }

    fn build(&self, data: &mut GeometryData) {
        if data.built_accel {
            return;
        }
        if let Some(prims) = data.primitives.clone() {
            let n = prims.get_num_primitives();
            if n >= 1000 {
                UI::print_info(Module::GEOM, format!("Building acceleration structure for {} primitives ...", n));
            }
            let mut accel = AccelerationStructureFactory::create(data.accel_type.as_deref(), n, true);
            accel.build(prims);
            let accel: Arc<dyn AccelerationStructure> = Arc::from(accel);
            data.accel = Some(accel);
        } else {
            let mut accel = NullAccelerator::default();
            let empty = Arc::new(DummyEmptyPrimitives::default()) as Arc<dyn PrimitiveList>;
            accel.build(empty);
            let accel: Box<dyn AccelerationStructure> = Box::new(accel);
            let accel: Arc<dyn AccelerationStructure> = Arc::from(accel);
            data.accel = Some(accel);
        }
        data.built_accel = true;
    }
}

impl RenderObject for Geometry {
    fn update(&mut self, pl: &mut crate::core::ParameterList, api: &mut ITraceAPI) -> bool {
        let mut data = self.data.lock().unwrap();
        let acceltype_value = pl.get_string("accel", data.accel_type.clone().unwrap_or_else(|| "auto".to_string()));
        data.accel_type = Some(acceltype_value);
        if data.tesselatable.is_some() {
            data.primitives = None;
            data.built_tess = false;
        }
        data.accel = None;
        data.built_accel = false;

        if let Some(tess) = data.tesselatable.as_mut() {
            tess.update(pl, api)
        } else if let Some(prims) = data.primitives.as_mut() {
            // PrimitiveList is behind Arc; to stay close to Java semantics we don't forward updates for now.
            let _ = prims; // placeholder until primitive lists are ported with update support.
            true
        } else {
            true
        }
    }
}

/// Fallback empty primitive set to keep NullAccelerator usable when no geometry is present.
#[derive(Default)]
struct DummyEmptyPrimitives;

impl RenderObject for DummyEmptyPrimitives {
    fn update(&mut self, _pl: &mut crate::core::ParameterList, _api: &mut ITraceAPI) -> bool {
        true
    }
}

impl PrimitiveList for DummyEmptyPrimitives {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        None
    }

    fn get_num_primitives(&self) -> i32 {
        0
    }

    fn get_primitive_bound(&self, _prim_id: i32, _bound_index: i32) -> f32 {
        0.0
    }

    fn intersect_primitive(&self, _ray: &mut Ray, _prim_id: i32, _state: &mut IntersectionState) {}

    fn prepare_shading_state(&self, _state: &mut ShadingState) {}

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> {
        None
    }
}
