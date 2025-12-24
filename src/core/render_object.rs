use crate::core::parameter_list::ParameterList;
use crate::ITraceAPI;

pub trait RenderObject {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool;
}
