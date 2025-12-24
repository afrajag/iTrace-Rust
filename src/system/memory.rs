/// Helper to format approximate memory sizes for diagnostic logging.
pub struct Memory;

impl Memory {
    pub fn sizeof_i32_slice(slice: &[i32]) -> String {
        Memory::bytes_to_string(slice.len() * std::mem::size_of::<i32>())
    }

    pub fn sizeof_i32_vec(vec: &Vec<i32>) -> String {
        Memory::bytes_to_string(vec.len() * std::mem::size_of::<i32>())
    }

    pub fn bytes_to_string(bytes: usize) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = KB * 1024.0;
        const GB: f64 = MB * 1024.0;
        let b = bytes as f64;
        if b >= GB {
            format!("{:.2} GB", b / GB)
        } else if b >= MB {
            format!("{:.2} MB", b / MB)
        } else if b >= KB {
            format!("{:.2} KB", b / KB)
        } else {
            format!("{} B", bytes)
        }
    }
}
