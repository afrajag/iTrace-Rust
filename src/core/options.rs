use crate::core::parameter_list::ParameterList;
use crate::core::render_object::RenderObject;
use crate::ITraceAPI;

#[derive(Clone)]
pub struct Options {
    pub list: ParameterList,
}

impl Options {
    pub fn new() -> Self {
        Self { list: ParameterList::new() }
    }

    pub fn get_int(&mut self, name: &str, default_value: i32) -> i32 {
        self.list.get_int(name, default_value)
    }

    pub fn get_float(&mut self, name: &str, default_value: f32) -> f32 {
        self.list.get_float(name, default_value)
    }

    pub fn get_bool(&mut self, name: &str, default_value: bool) -> bool {
        self.list.get_boolean(name, default_value)
    }

    pub fn get_string(&mut self, name: &str, default_value: Option<String>) -> Option<String> {
        if let Some(def) = default_value {
            Some(self.list.get_string(name, def))
        } else {
            self.list.get_optional_string(name)
        }
    }

    pub fn get_string_or_default(&mut self, name: &str, default_value: &str) -> String {
        self.list.get_string(name, default_value.to_string())
    }

    pub fn get_optional_string(&mut self, name: &str) -> Option<String> {
        self.list.get_optional_string(name)
    }

    pub fn get_color(&mut self, name: &str, default_value: crate::image::Color) -> crate::image::Color {
        self.list.get_color(name, default_value)
    }

    pub fn get_vector(&mut self, name: &str, default_value: crate::math::Vector3) -> crate::math::Vector3 {
        self.list.get_vector(name, default_value)
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderObject for Options {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.list.merge_from(pl);
        true
    }
}
