/// Disabled GI placeholder corresponding to Java DisabledGIParameter.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DisabledGIParameter;

impl DisabledGIParameter {
    pub fn new() -> Self { Self }
}
