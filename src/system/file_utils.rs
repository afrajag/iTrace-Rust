use std::path::Path;

/// File utility helpers mirroring the Java FileUtils helper.
pub struct FileUtils;

impl FileUtils {
    /// Extract a lowercase extension from a filename if present and not a directory.
    pub fn get_extension(filename: &str) -> Option<String> {
        if filename.is_empty() {
            return None;
        }
        let path = Path::new(filename);
        if path.is_dir() {
            return None;
        }
        let name = path.file_name()?.to_str()?;
        name.rfind('.').map(|idx| name[idx + 1..].to_lowercase())
    }
}
