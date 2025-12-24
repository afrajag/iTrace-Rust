/// Base modifier parameter constants mirroring Java ModifierParameter.
#[derive(Clone, Debug, PartialEq)]
pub struct ModifierParameter {
    pub name: String,
}

impl Default for ModifierParameter {
    fn default() -> Self {
        Self { name: String::new() }
    }
}

impl ModifierParameter {
    pub const TYPE_BUMP_MAP: &'static str = "bump_map";
    pub const TYPE_NORMAL_MAP: &'static str = "normal_map";
    pub const TYPE_PERLIN: &'static str = "perlin";

    pub fn new(name: Option<String>) -> Self {
        let mut base = Self::default();
        if let Some(n) = name { base.name = n; }
        base
    }
}
