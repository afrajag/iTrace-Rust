use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::core::texture::Texture;
use crate::system::{Module, UI};

/// Shared cache for texture bitmaps to avoid redundant IO.
pub struct TextureCache;

impl TextureCache {
    fn cache() -> &'static Mutex<HashMap<String, Arc<Texture>>> {
        static CACHE: OnceLock<Mutex<HashMap<String, Arc<Texture>>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn get_texture(filename: &str, is_linear: bool) -> Arc<Texture> {
        let mut cache = Self::cache().lock().unwrap();
        if let Some(tex) = cache.get(filename) {
            UI::print_info(Module::TEX, format!("Using cached copy for file \"{}\" ...", filename));
            return tex.clone();
        }
        UI::print_info(Module::TEX, format!("Using file \"{}\" ...", filename));
        let tex = Arc::new(Texture::new(filename.to_string(), is_linear));
        cache.insert(filename.to_string(), tex.clone());
        tex
    }

    pub fn flush() {
        UI::print_info(Module::TEX, "Flushing texture cache".to_string());
        Self::cache().lock().unwrap().clear();
    }
}
