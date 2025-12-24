use std::collections::HashMap;
use std::sync::Arc;

use crate::core::{Instance, LightSource, Scene, Shader, Modifier, Geometry, Camera};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RenderObjectType {
    Shader,
    Modifier,
    Geometry,
    Instance,
    Light,
    Camera,
}

struct RenderObjectHandle {
    object: RenderObject,
    obj_type: RenderObjectType,
}

enum RenderObject {
    Shader(Arc<dyn Shader>),
    Modifier(Arc<dyn Modifier>),
    Geometry(Arc<Geometry>),
    Instance(Arc<Instance>),
    Light(Arc<dyn LightSource>),
    Camera(Arc<Camera>),
}

impl RenderObjectHandle {
    fn shader(&self) -> Option<Arc<dyn Shader>> {
        if let RenderObject::Shader(s) = &self.object { Some(s.clone()) } else { None }
    }

    fn modifier(&self) -> Option<Arc<dyn Modifier>> {
        if let RenderObject::Modifier(m) = &self.object { Some(m.clone()) } else { None }
    }

    fn geometry(&self) -> Option<Arc<Geometry>> {
        if let RenderObject::Geometry(g) = &self.object { Some(g.clone()) } else { None }
    }

    fn instance(&self) -> Option<Arc<Instance>> {
        if let RenderObject::Instance(i) = &self.object { Some(i.clone()) } else { None }
    }

    fn light(&self) -> Option<Arc<dyn LightSource>> {
        if let RenderObject::Light(l) = &self.object { Some(l.clone()) } else { None }
    }

    fn camera(&self) -> Option<Arc<Camera>> {
        if let RenderObject::Camera(c) = &self.object { Some(c.clone()) } else { None }
    }
}

/// Simplified port of RenderObjectMap: tracks named render objects and rebuild flags for scene assembly.
#[derive(Default)]
pub struct RenderObjectMap {
    render_objects: HashMap<String, RenderObjectHandle>,
    rebuild_instance_list: bool,
    rebuild_light_list: bool,
}

impl RenderObjectMap {
    pub fn new() -> Self {
        Self {
            render_objects: HashMap::new(),
            rebuild_instance_list: false,
            rebuild_light_list: false,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.render_objects.contains_key(name)
    }

    pub fn remove(&mut self, name: &str) {
        if let Some(handle) = self.render_objects.remove(name) {
            match handle.obj_type {
                RenderObjectType::Instance | RenderObjectType::Geometry => self.rebuild_instance_list = true,
                RenderObjectType::Light => self.rebuild_light_list = true,
                _ => {}
            }
        }
    }

    pub fn generate_unique_name(&self, prefix: &str) -> String {
        let mut count = 0;
        loop {
            let candidate = format!("{}{:02}", prefix, count);
            if !self.render_objects.contains_key(&candidate) {
                return candidate;
            }
            count += 1;
        }
    }

    pub fn put_shader(&mut self, name: impl Into<String>, shader: Arc<dyn Shader>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Shader(shader), obj_type: RenderObjectType::Shader });
    }

    pub fn put_modifier(&mut self, name: impl Into<String>, modifier: Arc<dyn Modifier>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Modifier(modifier), obj_type: RenderObjectType::Modifier });
    }

    pub fn put_geometry(&mut self, name: impl Into<String>, geometry: Arc<Geometry>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Geometry(geometry), obj_type: RenderObjectType::Geometry });
        self.rebuild_instance_list = true;
    }

    pub fn put_instance(&mut self, name: impl Into<String>, instance: Arc<Instance>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Instance(instance), obj_type: RenderObjectType::Instance });
        self.rebuild_instance_list = true;
    }

    pub fn put_light(&mut self, name: impl Into<String>, light: Arc<dyn LightSource>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Light(light), obj_type: RenderObjectType::Light });
        self.rebuild_light_list = true;
    }

    pub fn put_camera(&mut self, name: impl Into<String>, camera: Arc<Camera>) {
        self.render_objects.insert(name.into(), RenderObjectHandle { object: RenderObject::Camera(camera), obj_type: RenderObjectType::Camera });
    }

    pub fn lookup_shader(&self, name: &str) -> Option<Arc<dyn Shader>> {
        self.render_objects.get(name).and_then(|h| h.shader())
    }

    pub fn lookup_modifier(&self, name: &str) -> Option<Arc<dyn Modifier>> {
        self.render_objects.get(name).and_then(|h| h.modifier())
    }

    pub fn lookup_geometry(&self, name: &str) -> Option<Arc<Geometry>> {
        self.render_objects.get(name).and_then(|h| h.geometry())
    }

    pub fn lookup_instance(&self, name: &str) -> Option<Arc<Instance>> {
        self.render_objects.get(name).and_then(|h| h.instance())
    }

    pub fn lookup_light(&self, name: &str) -> Option<Arc<dyn LightSource>> {
        self.render_objects.get(name).and_then(|h| h.light())
    }

    pub fn lookup_camera(&self, name: &str) -> Option<Arc<Camera>> {
        self.render_objects.get(name).and_then(|h| h.camera())
    }

    /// Rebuild scene instance/light lists if needed based on current contents.
    pub fn update_scene(&mut self, scene: &mut Scene) {
        if self.rebuild_instance_list {
            let mut finite: Vec<Arc<Instance>> = Vec::new();
            let mut infinite: Vec<Arc<Instance>> = Vec::new();
            for handle in self.render_objects.values() {
                if let Some(inst) = handle.instance() {
                    if let Some(bounds) = inst.get_bounds() {
                        if bounds.is_empty() {
                            continue;
                        }
                        finite.push(inst.clone());
                    } else {
                        infinite.push(inst.clone());
                    }
                }
            }
            scene.set_instance_lists(finite, infinite);
            self.rebuild_instance_list = false;
        }

        if self.rebuild_light_list {
            let mut lights: Vec<Arc<dyn LightSource>> = Vec::new();
            for handle in self.render_objects.values() {
                if let Some(l) = handle.light() {
                    lights.push(l);
                }
            }
            scene.set_light_list(lights);
            self.rebuild_light_list = false;
        }
    }
}
