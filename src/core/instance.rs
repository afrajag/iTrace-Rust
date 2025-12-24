use std::sync::Arc;

use crate::core::{Geometry, Modifier, ParameterList, PrimitiveList, RenderObject, Shader};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, MovingMatrix4};
use crate::system::{Module, UI};
use crate::ITraceAPI;
use crate::core::{IntersectionState, ShadingState};

/// Represents an instanced geometry with its own transform and shader/modifier lists.
#[derive(Clone)]
pub struct Instance {
    o2w: MovingMatrix4,
    w2o: MovingMatrix4,
    bounds: Option<BoundingBox>,
    geometry: Option<Arc<Geometry>>,
    shaders: Vec<Option<Arc<dyn Shader>>>,
    modifiers: Vec<Option<Arc<dyn Modifier>>>,
}

impl Default for Instance {
    fn default() -> Self {
        Self {
            o2w: MovingMatrix4::new_static(Matrix4::IDENTITY),
            w2o: MovingMatrix4::new_static(Matrix4::IDENTITY),
            bounds: None,
            geometry: None,
            shaders: Vec::new(),
            modifiers: Vec::new(),
        }
    }
}

impl Instance {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create_temporary(primitives: Arc<dyn PrimitiveList>, transform: Matrix4, shader: Arc<dyn Shader>) -> Option<Arc<Self>> {
        let mut inst = Instance::default();
        inst.o2w = MovingMatrix4::new_static(transform);
        inst.w2o = match inst.o2w.inverse() {
            Some(inv) => inv,
            None => {
                UI::print_error(Module::GEOM, "Unable to compute transform inverse".to_string());
                return None;
            }
        };
        let geom = Geometry::from_primitives(primitives);
        inst.geometry = Some(Arc::new(geom));
        inst.shaders = vec![Some(shader)];
        inst.update_bounds();
        Some(Arc::new(inst))
    }

    pub fn set_geometry(&mut self, geometry: Arc<Geometry>) {
        self.geometry = Some(geometry);
    }

    pub fn set_shaders(&mut self, shaders: Vec<Arc<dyn Shader>>) {
        self.shaders = shaders.into_iter().map(Some).collect();
    }

    pub fn set_modifiers(&mut self, modifiers: Vec<Arc<dyn Modifier>>) {
        self.modifiers = modifiers.into_iter().map(Some).collect();
    }

    pub fn update_bounds(&mut self) {
        if let Some(geom) = &self.geometry {
            if let Some(mut b) = geom.get_world_bounds(Some(&self.o2w.data(0))) {
                for i in 1..self.o2w.num_segments() {
                    if let Some(bb) = geom.get_world_bounds(Some(&self.o2w.data(i))) {
                        b.include_box(&bb);
                    }
                }
                self.bounds = Some(b);
            }
        }
    }

    pub fn has_geometry(&self, g: &Arc<Geometry>) -> bool {
        self.geometry.as_ref().map_or(false, |geo| Arc::ptr_eq(geo, g))
    }

    pub fn get_bounds(&self) -> Option<&BoundingBox> {
        self.bounds.as_ref()
    }

    pub fn get_num_primitives(&self) -> i32 {
        self.geometry.as_ref().map(|g| g.get_num_primitives()).unwrap_or(0)
    }

    pub fn intersect(self: &Arc<Self>, ray: &mut Ray, state: &mut IntersectionState) {
        let mut local_ray = ray.transform(Some(&self.w2o.sample(state.time)));
        state.current = Arc::as_ptr(self);
        if let Some(geom) = &self.geometry {
            geom.intersect(&mut local_ray, state);
        }
        ray.set_max(local_ray.max());
    }

    pub fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(geom) = &self.geometry {
            geom.prepare_shading_state(state);
        }
        if state.normal().is_some() && state.geo_normal().is_some() {
            state.correct_shading_normal();
        }
        // Attach default shader if geometry didn't set one
        if state.shader().is_none() {
            if let Some(shader) = self.get_shader(0) {
                state.set_shader(Some(shader));
            }
        }
        // Attach default modifier if none was set by geometry
        if state.modifier().is_none() {
            if let Some(modifier) = self.get_modifier(0) {
                state.set_modifier(Some(modifier));
            }
        }
        if let Some(modifier) = state.modifier().cloned() {
            modifier.modify(state);
        }
    }

    pub fn get_shader(&self, idx: usize) -> Option<Arc<dyn Shader>> {
        self.shaders.get(idx).and_then(|s| s.clone())
    }

    pub fn get_modifier(&self, idx: usize) -> Option<Arc<dyn Modifier>> {
        self.modifiers.get(idx).and_then(|m| m.clone())
    }

    pub fn object_to_world(&self, time: f32) -> Matrix4 {
        self.o2w.sample(time)
    }

    pub fn world_to_object(&self, time: f32) -> Matrix4 {
        self.w2o.sample(time)
    }

    pub fn get_baking_primitives(&self) -> Option<Arc<dyn PrimitiveList>> {
        self.geometry.as_ref().and_then(|g| g.get_baking_primitives())
    }

    pub fn geometry(&self) -> Option<&Arc<Geometry>> {
        self.geometry.as_ref()
    }
}

impl RenderObject for Instance {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        // Geometry selection
        if let Some(gname) = pl.get_optional_string("geometry") {
            if let Some(g) = api.lookup_geometry(&gname) {
                self.geometry = Some(g);
            } else {
                UI::print_error(Module::GEOM, format!("Geometry \"{}\" was not declared yet - instance is invalid", gname));
                return false;
            }

            // If shaders are not specified explicitly, attach any geometry-provided defaults.
            if pl.get_optional_string_array("shaders").is_none() {
                if let Some(default_names) = api.lookup_geometry_default_shaders(&gname) {
                    self.shaders.clear();
                    for name in default_names {
                        let shader = api.lookup_shader(name);
                        if shader.is_none() {
                            UI::print_warning(Module::GEOM, format!("Shader \"{}\" was not declared yet - ignoring", name));
                        }
                        self.shaders.push(shader);
                    }
                }
            }
        } else if self.geometry.is_none() {
            UI::print_error(Module::GEOM, "geometry parameter missing - unable to create instance".to_string());
            return false;
        }

        if let Some(shader_names) = pl.get_optional_string_array("shaders") {
            self.shaders.clear();
            for name in shader_names {
                let shader = api.lookup_shader(&name);
                if shader.is_none() {
                    UI::print_warning(Module::GEOM, format!("Shader \"{}\" was not declared yet - ignoring", name));
                }
                self.shaders.push(shader);
            }
        }

        if let Some(modifier_names) = pl.get_optional_string_array("modifiers") {
            self.modifiers.clear();
            for name in modifier_names {
                let modifier = api.lookup_modifier(&name);
                if modifier.is_none() {
                    UI::print_warning(Module::GEOM, format!("Modifier \"{}\" was not declared yet - ignoring", name));
                }
                self.modifiers.push(modifier);
            }
        }

        self.o2w = pl.get_moving_matrix("transform", self.o2w.clone());
        self.w2o = match self.o2w.inverse() {
            Some(inv) => inv,
            None => {
                UI::print_error(Module::GEOM, "Unable to compute transform inverse".to_string());
                return false;
            }
        };
        self.update_bounds();
        true
    }
}