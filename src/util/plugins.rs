use std::collections::HashMap;

use crate::system::{Module, UI};

/// Generic plugin registry backed by name -> factory mappings.
/// Factories return boxed trait objects or owned values of `T`.
pub struct Plugins<T: ?Sized + 'static> {
    factories: HashMap<String, Box<dyn Fn() -> Box<T> + Send + Sync>>, 
}

impl<T: ?Sized + 'static> Default for Plugins<T> {
    fn default() -> Self {
        Self { factories: HashMap::new() }
    }
}

impl<T: ?Sized + 'static> Plugins<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a plugin factory under a name; overwrites existing.
    pub fn register_plugin<F>(&mut self, name: &str, factory: F) -> bool
    where
        F: Fn() -> Box<T> + Send + Sync + 'static,
    {
        if self.factories.contains_key(name) {
            UI::print_warning(Module::API, format!("Plugin \"{}\" was already defined - overwriting previous definition", name));
        }
        self.factories.insert(name.to_string(), Box::new(factory));
        true
    }

        /// Access a plugin by name without instantiating it, returning a boxed instance on demand.
        pub fn get(&self, name: &str) -> Option<Box<T>> {
            self.factories.get(name).map(|c| c())
        }

    /// Create a plugin instance by name; returns None if unknown.
    pub fn create_object(&self, name: &str) -> Option<Box<T>> {
        if name.is_empty() || name == "none" {
            return None;
        }
        self.factories.get(name).map(|f| f())
    }

    /// Check if a name is registered.
    pub fn has_type(&self, name: &str) -> bool {
        self.factories.contains_key(name)
    }

    /// Generate a unique plugin name with a prefix.
    pub fn generate_unique_name(&self, prefix: &str) -> String {
        let mut idx = 1;
        loop {
            let candidate = format!("{}_{}", prefix, idx);
            if !self.factories.contains_key(&candidate) {
                return candidate;
            }
            idx += 1;
        }
    }
}
