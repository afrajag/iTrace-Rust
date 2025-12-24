use std::collections::HashMap;
use std::fmt;

use crate::image::{Color, ColorFactory};
use crate::math::{Matrix4, MovingMatrix4, Point2, Point3, Vector3};
use crate::system::UI;
use crate::system::Module;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationType {
    NONE,
    FACE,
    VERTEX,
    FACEVARYING,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParameterType {
    STRING,
    INT,
    BOOL,
    FLOAT,
    POINT,
    VECTOR,
    TEXCOORD,
    MATRIX,
    COLOR,
}

#[derive(Clone, Default)]
pub struct ParameterList {
    list: HashMap<String, Parameter>,
    num_verts: i32,
    num_faces: i32,
    num_face_verts: i32,
}

impl ParameterList {
    pub const PARAM_COLOR: &'static str = "color";
    pub const PARAM_SHADERS: &'static str = "shaders";

    pub fn new() -> Self {
        Self {
            list: HashMap::new(),
            num_verts: 0,
            num_faces: 0,
            num_face_verts: 0,
        }
    }

    pub fn clear(&mut self, show_unused: bool) {
        if show_unused {
            for (name, param) in self.list.iter_mut() {
                if !param.checked {
                    UI::print_warning(Module::API, format!("Unused parameter: {} - {}", name, param));
                }
            }
        }
        self.list.clear();
        self.num_verts = 0;
        self.num_faces = 0;
        self.num_face_verts = 0;
    }

    /// Mark all parameters as used so they will not trigger unused warnings on clear.
    pub fn mark_all_checked(&mut self) {
        for param in self.list.values_mut() {
            param.checked = true;
        }
    }

    pub fn set_face_count(&mut self, num_faces: i32) {
        self.num_faces = num_faces;
    }

    pub fn set_vertex_count(&mut self, num_verts: i32) {
        self.num_verts = num_verts;
    }

    pub fn set_face_vertex_count(&mut self, num_face_verts: i32) {
        self.num_face_verts = num_face_verts;
    }

    pub fn add_string(&mut self, name: &str, value: &str) {
        self.add(name, Parameter::from_string(value.to_string()));
    }

    pub fn add_integer(&mut self, name: &str, value: i32) {
        self.add(name, Parameter::from_int(value));
    }

    pub fn add_boolean(&mut self, name: &str, value: bool) {
        self.add(name, Parameter::from_bool(value));
    }

    pub fn add_float(&mut self, name: &str, value: f32) {
        self.add(name, Parameter::from_float(value));
    }

    pub fn add_color(&mut self, name: &str, value: Color) {
        self.add(name, Parameter::from_color(value));
    }

    /// Convert a color specified by data and an optional colorspace using ColorFactory, then store it.
    pub fn add_color_from_data(&mut self, name: &str, colorspace: Option<&str>, data: &[f32]) -> bool {
        let required = ColorFactory::get_required_data_values(colorspace);
        if required == -2 {
            UI::print_error(Module::API, format!("Unknown colorspace {} -- ignoring parameter {}", colorspace.unwrap_or("<null>"), name));
            return false;
        }
        if required >= 0 && required as usize != data.len() {
            UI::print_error(Module::API, format!("Invalid data length for colorspace {}: expected {}, found {}", colorspace.unwrap_or("<null>"), required, data.len()));
            return false;
        }

        match ColorFactory::create_color(colorspace, data) {
            Ok(color) => {
                self.add_color(name, color);
                true
            }
            Err(err) => {
                UI::print_error(Module::API, format!("Unable to specify color: {} - ignoring parameter {}", err, name));
                false
            }
        }
    }

    pub fn add_integer_array(&mut self, name: &str, array: Vec<i32>) {
        self.add(name, Parameter::from_int_array(array));
    }

    pub fn add_string_array(&mut self, name: &str, array: Vec<String>) {
        self.add(name, Parameter::from_string_array(array));
    }

    pub fn add_floats(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        if data.is_empty() {
            UI::print_error(Module::API, format!("Cannot create float parameter {} -- invalid data length", name));
            return;
        }
        self.add(name, Parameter::from_typed(ParameterType::FLOAT, interp, data));
    }

    pub fn add_points(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        if data.is_empty() || data.len() % 3 != 0 {
            UI::print_error(Module::API, format!("Cannot create point parameter {} -- invalid data length", name));
            return;
        }
        self.add(name, Parameter::from_typed(ParameterType::POINT, interp, data));
    }

    pub fn add_vectors(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        if data.is_empty() || data.len() % 3 != 0 {
            UI::print_error(Module::API, format!("Cannot create vector parameter {} -- invalid data length", name));
            return;
        }
        self.add(name, Parameter::from_typed(ParameterType::VECTOR, interp, data));
    }

    pub fn add_texcoords(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        if data.is_empty() || data.len() % 2 != 0 {
            UI::print_error(Module::API, format!("Cannot create texcoord parameter {} -- invalid data length", name));
            return;
        }
        self.add(name, Parameter::from_typed(ParameterType::TEXCOORD, interp, data));
    }

    pub fn add_matrices(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        if data.is_empty() || data.len() % 16 != 0 {
            UI::print_error(Module::API, format!("Cannot create matrix parameter {} -- invalid data length", name));
            return;
        }
        self.add(name, Parameter::from_typed(ParameterType::MATRIX, interp, data));
    }

    fn add(&mut self, name: &str, param: Parameter) {
        if name.is_empty() {
            UI::print_error(Module::API, "Cannot declare parameter with empty name".to_string());
        } else if self.list.insert(name.to_string(), param).is_some() {
            UI::print_warning(Module::API, format!("Parameter {} was already defined -- overwriting", name));
        }
    }

    pub fn get_string(&mut self, name: &str, default_value: String) -> String {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::STRING, InterpolationType::NONE, 1, p) {
                return p.get_string_value();
            }
        }
        default_value
    }

    /// Returns an optional string if the parameter exists and is valid.
    pub fn get_optional_string(&mut self, name: &str) -> Option<String> {
        self.list.get_mut(name).and_then(|p| {
            if Self::is_valid_parameter(name, ParameterType::STRING, InterpolationType::NONE, 1, p) {
                Some(p.get_string_value())
            } else {
                None
            }
        })
    }

    pub fn get_string_array(&mut self, name: &str, default_value: Vec<String>) -> Vec<String> {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::STRING, InterpolationType::NONE, -1, p) {
                return p.get_strings();
            }
        }
        default_value
    }

    pub fn get_optional_string_array(&mut self, name: &str) -> Option<Vec<String>> {
        self.list.get_mut(name).and_then(|p| {
            if Self::is_valid_parameter(name, ParameterType::STRING, InterpolationType::NONE, -1, p) {
                Some(p.get_strings())
            } else {
                None
            }
        })
    }

    pub fn get_int(&mut self, name: &str, default_value: i32) -> i32 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::INT, InterpolationType::NONE, 1, p) {
                return p.get_int_value();
            }
        }
        default_value
    }

    pub fn get_int_array(&mut self, name: &str) -> Option<Vec<i32>> {
        self.list.get_mut(name).and_then(|p| {
            if Self::is_valid_parameter(name, ParameterType::INT, InterpolationType::NONE, -1, p) {
                Some(p.get_ints())
            } else {
                None
            }
        })
    }

    pub fn get_boolean(&mut self, name: &str, default_value: bool) -> bool {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::BOOL, InterpolationType::NONE, 1, p) {
                return p.get_bool_value();
            }
        }
        default_value
    }

    pub fn get_float(&mut self, name: &str, default_value: f32) -> f32 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::FLOAT, InterpolationType::NONE, 1, p) {
                return p.get_float_value();
            }
        }
        default_value
    }

    pub fn get_color(&mut self, name: &str, default_value: Color) -> Color {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::COLOR, InterpolationType::NONE, 1, p) {
                return p.get_color();
            }
        }

        if let Some(c) = self.try_color_from_float_param(name) {
            return c;
        }

        default_value
    }

    pub fn get_point(&mut self, name: &str, default_value: Point3) -> Point3 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::POINT, InterpolationType::NONE, 1, p) {
                return p.get_point();
            }
        }
        default_value
    }

    pub fn get_point_opt(&mut self, name: &str) -> Option<Point3> {
        self.list.get_mut(name).and_then(|p| {
            if Self::is_valid_parameter(name, ParameterType::POINT, InterpolationType::NONE, 1, p) {
                Some(p.get_point())
            } else {
                None
            }
        })
    }

    pub fn get_vector(&mut self, name: &str, default_value: Vector3) -> Vector3 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::VECTOR, InterpolationType::NONE, 1, p) {
                return p.get_vector();
            }
        }
        default_value
    }

    pub fn get_vector_opt(&mut self, name: &str) -> Option<Vector3> {
        self.list.get_mut(name).and_then(|p| {
            if Self::is_valid_parameter(name, ParameterType::VECTOR, InterpolationType::NONE, 1, p) {
                Some(p.get_vector())
            } else {
                None
            }
        })
    }

    pub fn get_texcoord(&mut self, name: &str, default_value: Point2) -> Point2 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::TEXCOORD, InterpolationType::NONE, 1, p) {
                return p.get_texcoord();
            }
        }
        default_value
    }

    pub fn get_matrix(&mut self, name: &str, default_value: Matrix4) -> Matrix4 {
        if let Some(p) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::MATRIX, InterpolationType::NONE, 1, p) {
                return p.get_matrix();
            }
        }
        default_value
    }

    pub fn get_float_array(&mut self, name: &str) -> Option<FloatParameter> {
        self.get_float_parameter(name, ParameterType::FLOAT)
    }

    pub fn get_point_array(&mut self, name: &str) -> Option<FloatParameter> {
        self.get_float_parameter(name, ParameterType::POINT)
    }

    pub fn get_vector_array(&mut self, name: &str) -> Option<FloatParameter> {
        self.get_float_parameter(name, ParameterType::VECTOR)
    }

    pub fn get_texcoord_array(&mut self, name: &str) -> Option<FloatParameter> {
        self.get_float_parameter(name, ParameterType::TEXCOORD)
    }

    pub fn get_matrix_array(&mut self, name: &str) -> Option<FloatParameter> {
        self.get_float_parameter(name, ParameterType::MATRIX)
    }

    fn is_valid_parameter(
        name: &str,
        ptype: ParameterType,
        interp: InterpolationType,
        requested_size: i32,
        p: &mut Parameter,
    ) -> bool {
        if p.ptype != ptype {
            UI::print_warning(
                Module::API,
                format!(
                    "Parameter {} requested as a {:?} - declared as {:?}",
                    name,
                    ptype,
                    p.ptype
                ),
            );
            return false;
        }
        if p.interp != interp {
            UI::print_warning(
                Module::API,
                format!(
                    "Parameter {} requested as a {:?} - declared as {:?}",
                    name,
                    interp,
                    p.interp
                ),
            );
            return false;
        }
        if requested_size > 0 && p.size() != requested_size {
            UI::print_warning(
                Module::API,
                format!(
                    "Parameter {} requires {} {} - declared with {}",
                    name,
                    requested_size,
                    if requested_size == 1 { "value" } else { "values" },
                    p.size()
                ),
            );
            return false;
        }
        p.checked = true;
        true
    }

    fn get_float_parameter(&mut self, name: &str, ptype: ParameterType) -> Option<FloatParameter> {
        let num_verts = self.num_verts;
        let num_faces = self.num_faces;
        let num_face_verts = self.num_face_verts;
        let Some(p) = self.list.get_mut(name) else { return None; };
        match p.interp {
            InterpolationType::NONE => {
                if !Self::is_valid_parameter(name, ptype, p.interp, -1, p) {
                    return None;
                }
            }
            InterpolationType::VERTEX => {
                if !Self::is_valid_parameter(name, ptype, p.interp, num_verts, p) {
                    return None;
                }
            }
            InterpolationType::FACE => {
                if !Self::is_valid_parameter(name, ptype, p.interp, num_faces, p) {
                    return None;
                }
            }
            InterpolationType::FACEVARYING => {
                if !Self::is_valid_parameter(name, ptype, p.interp, num_face_verts, p) {
                    return None;
                }
            }
        }
        Some(p.get_floats())
    }

    pub fn get_moving_matrix(&mut self, name: &str, mut default_value: MovingMatrix4) -> MovingMatrix4 {
        if let Some(m) = self.list.get_mut(name) {
            if Self::is_valid_parameter(name, ParameterType::MATRIX, InterpolationType::NONE, 1, m) {
                return MovingMatrix4::new_static(m.get_matrix());
            }
        }

        if let Some(times) = self.get_float_array(&format!("{}.times", name)) {
            if let Some(data) = times.data.as_ref() {
                if data.len() <= 1 {
                    default_value.update_times(0.0, 0.0);
                } else {
                    let t0 = data[0];
                    let t1 = data[data.len() - 1];
                    default_value.update_times(t0, t1);
                }
            }
        }

        let steps = self.get_int(&format!("{}.steps", name), 0);
        if steps > 0 {
            default_value.set_steps(steps as usize);
            for i in 0..steps {
                let key = format!("{}[{}]", name, i);
                let m = self.get_matrix(&key, default_value.data(i as usize));
                default_value.update_data(i as usize, m);
            }
        }
        default_value
    }

    pub fn merge_from(&mut self, other: &ParameterList) {
        for (k, v) in other.list.iter() {
            let mut param = v.clone();
            param.checked = true;
            self.list.insert(k.clone(), param);
        }
    }
}

impl ParameterList {
    /// Attempt to convert a float parameter plus optional colorspace string into a Color via ColorFactory.
    fn try_color_from_float_param(&mut self, name: &str) -> Option<Color> {
        let colorspace = self.get_optional_string(&format!("{}.colorspace", name));
        let data_ptr = {
            let Some(p) = self.list.get_mut(name) else { return None; };
            if p.ptype != ParameterType::FLOAT || p.interp != InterpolationType::NONE {
                return None;
            }
            let ParameterValue::Floats(data) = &p.obj else { return None; };
            data.clone()
        };

        let colorspace_str = colorspace.as_deref();
        let required = ColorFactory::get_required_data_values(colorspace_str);
        if required == -2 {
            UI::print_warning(Module::API, format!("Unrecognized color space: {}", colorspace_str.unwrap_or("<null>")));
            return None;
        }
        if required >= 0 && required as usize != data_ptr.len() {
            UI::print_warning(Module::API, format!("Parameter {} requires {} values for colorspace {} - declared with {}", name, required, colorspace_str.unwrap_or("<null>"), data_ptr.len()));
            return None;
        }

        match ColorFactory::create_color(colorspace_str, &data_ptr) {
            Ok(c) => {
                if let Some(p) = self.list.get_mut(name) {
                    p.ptype = ParameterType::COLOR;
                    p.interp = InterpolationType::NONE;
                    p.obj = ParameterValue::Color(c);
                    p.checked = true;
                }
                Some(c)
            }
            Err(err) => {
                UI::print_warning(Module::API, format!("Unable to parse color parameter {}: {}", name, err));
                None
            }
        }
    }
}

#[derive(Clone)]
pub struct FloatParameter {
    pub interp: InterpolationType,
    pub data: Option<Vec<f32>>,
}

impl FloatParameter {
    pub fn new(interp: InterpolationType, data: Option<Vec<f32>>) -> Self {
        Self { interp, data }
    }
}

#[derive(Clone)]
struct Parameter {
    ptype: ParameterType,
    interp: InterpolationType,
    obj: ParameterValue,
    checked: bool,
}

#[derive(Clone)]
enum ParameterValue {
    Strings(Vec<String>),
    Ints(Vec<i32>),
    Bool(bool),
    Floats(Vec<f32>),
    Color(Color),
}

impl Parameter {
    fn from_string(value: String) -> Self {
        Self { ptype: ParameterType::STRING, interp: InterpolationType::NONE, obj: ParameterValue::Strings(vec![value]), checked: false }
    }

    fn from_int(value: i32) -> Self {
        Self { ptype: ParameterType::INT, interp: InterpolationType::NONE, obj: ParameterValue::Ints(vec![value]), checked: false }
    }

    fn from_bool(value: bool) -> Self {
        Self { ptype: ParameterType::BOOL, interp: InterpolationType::NONE, obj: ParameterValue::Bool(value), checked: false }
    }

    fn from_float(value: f32) -> Self {
        Self { ptype: ParameterType::FLOAT, interp: InterpolationType::NONE, obj: ParameterValue::Floats(vec![value]), checked: false }
    }

    fn from_int_array(array: Vec<i32>) -> Self {
        Self { ptype: ParameterType::INT, interp: InterpolationType::NONE, obj: ParameterValue::Ints(array), checked: false }
    }

    fn from_string_array(array: Vec<String>) -> Self {
        Self { ptype: ParameterType::STRING, interp: InterpolationType::NONE, obj: ParameterValue::Strings(array), checked: false }
    }

    fn from_color(c: Color) -> Self {
        Self { ptype: ParameterType::COLOR, interp: InterpolationType::NONE, obj: ParameterValue::Color(c), checked: false }
    }

    fn from_typed(ptype: ParameterType, interp: InterpolationType, data: Vec<f32>) -> Self {
        Self { ptype, interp, obj: ParameterValue::Floats(data), checked: false }
    }

    fn size(&self) -> i32 {
        match (&self.ptype, &self.obj) {
            (ParameterType::STRING, ParameterValue::Strings(v)) => v.len() as i32,
            (ParameterType::INT, ParameterValue::Ints(v)) => v.len() as i32,
            (ParameterType::BOOL, ParameterValue::Bool(_)) => 1,
            (ParameterType::FLOAT, ParameterValue::Floats(v)) => v.len() as i32,
            (ParameterType::POINT, ParameterValue::Floats(v)) => (v.len() / 3) as i32,
            (ParameterType::VECTOR, ParameterValue::Floats(v)) => (v.len() / 3) as i32,
            (ParameterType::TEXCOORD, ParameterValue::Floats(v)) => (v.len() / 2) as i32,
            (ParameterType::MATRIX, ParameterValue::Floats(v)) => (v.len() / 16) as i32,
            (ParameterType::COLOR, ParameterValue::Color(_)) => 1,
            _ => -1,
        }
    }

    fn get_string_value(&mut self) -> String {
        match &self.obj {
            ParameterValue::Strings(v) => v[0].clone(),
            _ => String::new(),
        }
    }

    fn get_bool_value(&mut self) -> bool {
        match &self.obj {
            ParameterValue::Bool(v) => *v,
            _ => false,
        }
    }

    fn get_int_value(&mut self) -> i32 {
        match &self.obj {
            ParameterValue::Ints(v) => v[0],
            _ => 0,
        }
    }

    fn get_ints(&mut self) -> Vec<i32> {
        match &self.obj {
            ParameterValue::Ints(v) => v.clone(),
            _ => Vec::new(),
        }
    }

    fn get_strings(&mut self) -> Vec<String> {
        match &self.obj {
            ParameterValue::Strings(v) => v.clone(),
            _ => Vec::new(),
        }
    }

    fn get_float_value(&mut self) -> f32 {
        match &self.obj {
            ParameterValue::Floats(v) => v[0],
            _ => 0.0,
        }
    }

    fn get_floats(&mut self) -> FloatParameter {
        match &self.obj {
            ParameterValue::Floats(v) => FloatParameter::new(self.interp, Some(v.clone())),
            _ => FloatParameter::new(self.interp, None),
        }
    }

    fn get_point(&mut self) -> Point3 {
        match &self.obj {
            ParameterValue::Floats(v) => Point3::new(v[0], v[1], v[2]),
            _ => Point3::default(),
        }
    }

    fn get_vector(&mut self) -> Vector3 {
        match &self.obj {
            ParameterValue::Floats(v) => Vector3::new(v[0], v[1], v[2]),
            _ => Vector3::default(),
        }
    }

    fn get_texcoord(&mut self) -> Point2 {
        match &self.obj {
            ParameterValue::Floats(v) => Point2::new(v[0], v[1]),
            _ => Point2::default(),
        }
    }

    fn get_matrix(&mut self) -> Matrix4 {
        match &self.obj {
            ParameterValue::Floats(v) => Matrix4::from_array(v[..16].try_into().unwrap(), true).unwrap_or(Matrix4::ZERO),
            _ => Matrix4::ZERO,
        }
    }

    fn get_color(&mut self) -> Color {
        match &self.obj {
            ParameterValue::Color(c) => *c,
            _ => Color::BLACK,
        }
    }
}

impl fmt::Display for Parameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}{:?}[{}]", self.interp, self.ptype, self.size())
    }
}
