use std::fs;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::system::{Module, UI};

/// Resolves resource paths using a prioritized list of search roots.
#[derive(Default, Clone, Debug)]
pub struct SearchPath {
    search_path: Vec<PathBuf>,
    path_type: String,
}

impl SearchPath {
    pub fn new(path_type: &str) -> Self {
        Self {
            search_path: Vec::new(),
            path_type: path_type.to_string(),
        }
    }

    /// Clear all configured search roots.
    pub fn reset_search_path(&mut self) {
        self.search_path.clear();
    }

    /// Add a directory to the search list if it exists and is unique.
    pub fn add_search_path(&mut self, path: &str) {
        let candidate = Path::new(path);
        if candidate.is_dir() {
            match fs::canonicalize(candidate) {
                Ok(canon) => {
                    if self.search_path.iter().any(|p| p == &canon) {
                        return;
                    }
                    UI::print_info(Module::SYS, format!("Adding {} search path: \"{}\"", self.path_type, canon.display()));
                    self.search_path.push(canon);
                }
                Err(err) => UI::print_error(Module::SYS, format!(
                    "Invalid {} search path specification: \"{}\" - {}",
                    self.path_type, path, err
                )),
            }
        } else {
            UI::print_error(Module::SYS, format!(
                "Invalid {} search path specification: \"{}\" - invalid directory",
                self.path_type, path
            ));
        }
    }

    /// Try to resolve the given filename against the registered search roots.
    pub fn resolve_path(&self, filename: &str) -> String {
        let mut name = filename;
        if filename.starts_with("//") {
            name = &filename[2..];
        }

        // Some third-party exporters (and common asset packs) may emit Windows-style
        // separators inside relative paths (e.g. `textures\\albedo.png`). On
        // non-Windows platforms, `std::path::Path` treats '\\' as a normal
        // character, which prevents search-path resolution.
        let name: Cow<'_, str> = if name.contains('\\') {
            Cow::Owned(name.replace('\\', "/"))
        } else {
            Cow::Borrowed(name)
        };

        if !UI::java_log_style() {
            UI::print_detailed(Module::SYS, format!("Resolving {} path \"{}\" ...", self.path_type, name));
        }
        let candidate = Path::new(name.as_ref());
        if !candidate.is_absolute() {
            for prefix in &self.search_path {
                if !UI::java_log_style() {
                    UI::print_detailed(Module::SYS, format!("  * searching: \"{}\" ...", prefix.display()));
                }
                let joined = prefix.join(name.as_ref());
                if joined.exists() {
                    return joined.to_string_lossy().into_owned();
                }
            }
        }

        // Not found in search paths; return the filename itself (like Java).
        name.into_owned()
    }
}
