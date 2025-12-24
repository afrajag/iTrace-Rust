use crate::core::parameter_list::ParameterList;
use crate::image::Color;

/// Constants for constructing a background geometry/instance pair matching the Java background parameter.
pub struct BackgroundParameter;

impl BackgroundParameter {
    pub const PARAM_BACKGROUND: &'static str = "background";
    pub const PARAM_BACKGROUND_SHADER: &'static str = "background.shader";
    pub const PARAM_BACKGROUND_INSTANCE: &'static str = "background.instance";
    pub const PARAM_TYPE_BACKGROUND: &'static str = "background";
    pub const PARAM_COLOR: &'static str = ParameterList::PARAM_COLOR;
    pub const PARAM_SHADERS: &'static str = ParameterList::PARAM_SHADERS;
}

/// Simple data holder for background color.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackgroundColor(pub Color);
