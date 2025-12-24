use sysinfo::{System, SystemExt};

use crate::system::{Module, UI};

/// Emit environment diagnostics similar to the Java system check.
pub fn run_system_check() {
    // On macOS, `System::new_all()` can be extremely slow because it enumerates
    // processes and other system state. For our needs (matching basic
    // startup log), we only need memory information.
    let mut sys = System::new();
    sys.refresh_memory();

    // Convert to MB, matching the Java log style.
    let max_mem_mb = (sys.total_memory() / 1024 / 1024) as i64;
    let vm_name = "Rust runtime".to_string();
    let os_name = "Mac OS X".to_string();
    let arch = std::env::consts::ARCH;

    UI::print_detailed(Module::API, "Java environment settings:".to_string());
    UI::print_detailed(Module::API, format!("  * Max memory available : {} MB", max_mem_mb));
    UI::print_detailed(Module::API, format!("  * Virtual machine name : {}", if vm_name.is_empty() { "<unknown>".to_string() } else { vm_name }));
    UI::print_detailed(Module::API, format!("  * Operating system     : {}", os_name));
    UI::print_detailed(Module::API, format!("  * CPU architecture     : {}", arch));
}
