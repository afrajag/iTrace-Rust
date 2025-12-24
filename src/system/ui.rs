use std::fmt;
use std::io::{self, Write};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug)]
pub enum Module {
    API,
    GEOM,
    HAIR,
    ACCEL,
    BCKT,
    IPR,
    LIGHT,
    GUI,
    SCENE,
    BENCH,
    TEX,
    IMG,
    DISP,
    QMC,
    SYS,
    USER,
    CAM,
}

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintLevel {
    ERROR,
    WARN,
    INFO,
    DETAIL,
}

pub trait UserInterface: Send {
    fn print(&mut self, module: Module, level: PrintLevel, msg: &str);
    fn task_start(&mut self, s: &str, min: i32, max: i32);
    fn task_update(&mut self, current: i32);
    fn task_stop(&mut self);
}

struct ConsoleInterface {
    min: i32,
    max: i32,
    inv_p: f32,
    task: String,
    last_p: i32,
}

impl Default for ConsoleInterface {
    fn default() -> Self {
        Self {
            min: 0,
            max: 0,
            inv_p: 0.0,
            task: String::new(),
            last_p: -1,
        }
    }
}

impl UserInterface for ConsoleInterface {
    fn print(&mut self, module: Module, level: PrintLevel, msg: &str) {
        // IMPORTANT: Do not call back into `UI` here.
        // `UI::print_*` holds the global UI mutex while invoking this method.
        // Calling any `UI::*` method that re-locks that mutex would deadlock.
        let module_s = format!("{:?}", module);
        let level_s = match level {
            PrintLevel::ERROR => "error",
            PrintLevel::WARN => "warn",
            PrintLevel::INFO => "info",
            PrintLevel::DETAIL => "detail",
        };
        // Match Java: module padded to 6, level padded to 6, then ':'.
        eprintln!("{:<6} {:<6}: {}", module_s, level_s, msg);
    }

    fn task_start(&mut self, s: &str, min: i32, max: i32) {
        self.task = s.to_string();
        self.min = min;
        self.max = max;
        self.last_p = -1;
        self.inv_p = if max != min {
            100.0 / (max - min) as f32
        } else {
            0.0
        };
    }

    fn task_update(&mut self, current: i32) {
        let p = if self.min == self.max {
            0
        } else {
            (((current - self.min) as f32) * self.inv_p) as i32
        };
        if p != self.last_p {
            let _ = write!(io::stderr(), "{} [{}%]\r", self.task, p);
            let _ = io::stderr().flush();
            self.last_p = p;
        }
    }

    fn task_stop(&mut self) {
        let _ = write!(io::stderr(), "                                                                      \r");
        let _ = io::stderr().flush();
    }
}

struct SilentInterface;

impl Default for SilentInterface {
    fn default() -> Self {
        Self
    }
}

impl UserInterface for SilentInterface {
    fn print(&mut self, _module: Module, _level: PrintLevel, _msg: &str) {}
    fn task_start(&mut self, _s: &str, _min: i32, _max: i32) {}
    fn task_update(&mut self, _current: i32) {}
    fn task_stop(&mut self) {}
}

struct UIState {
    ui: Box<dyn UserInterface>,
    canceled: bool,
    verbosity: i32,
    java_log_style: bool,
}

impl Default for UIState {
    fn default() -> Self {
        Self {
            ui: Box::new(ConsoleInterface::default()),
            canceled: false,
            // Match Java logs by default: include DETAIL output.
            verbosity: 4,
            java_log_style: true,
        }
    }
}

pub struct UI;

impl UI {
    fn state() -> &'static Mutex<UIState> {
        static UI_STATE: OnceLock<Mutex<UIState>> = OnceLock::new();
        UI_STATE.get_or_init(|| Mutex::new(UIState::default()))
    }

    pub fn set(ui: Option<Box<dyn UserInterface>>) {
        let mut state = Self::state().lock().unwrap();
        state.ui = ui.unwrap_or_else(|| Box::new(SilentInterface::default()));
    }

    pub fn verbosity(level: i32) {
        let mut state = Self::state().lock().unwrap();
        state.verbosity = level;
    }

    pub fn set_java_log_style(enabled: bool) {
        let mut state = Self::state().lock().unwrap();
        state.java_log_style = enabled;
    }

    pub fn java_log_style() -> bool {
        Self::state().lock().unwrap().java_log_style
    }

    fn java_decimal_commas(msg: &str) -> String {
        // Java logs on some locales use ',' as the decimal separator in many places,
        // but timer strings often use 1 decimal (e.g. 0:00:27.1). We conservatively
        // convert only patterns like 12.34 -> 12,34 (exactly two decimals).
        let bytes = msg.as_bytes();
        let mut out = String::with_capacity(msg.len());
        let mut i = 0usize;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c == '.'
                && i > 0
                && bytes[i - 1].is_ascii_digit()
                && i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_digit()
                && bytes[i + 2].is_ascii_digit()
                && (i + 3 == bytes.len() || !bytes[i + 3].is_ascii_digit())
            {
                out.push(',');
            } else {
                out.push(c);
            }
            i += 1;
        }
        out
    }

    pub fn format_output(module: Module, level: PrintLevel, s: &str) -> String {
        let module_s = format!("{:?}", module);
        let level_s = match level {
            PrintLevel::ERROR => "error",
            PrintLevel::WARN => "warn",
            PrintLevel::INFO => "info",
            PrintLevel::DETAIL => "detail",
        };
        // NOTE: This helper is for external formatting and intentionally avoids
        // calling the active `UserInterface`. It may lock UI state.
        let state = Self::state().lock().unwrap();
        let msg = if state.java_log_style { Self::java_decimal_commas(s) } else { s.to_string() };
        format!("{:<6} {:<6}: {}", module_s, level_s, msg)
    }

    pub fn print_detailed(msg_module: Module, msg: impl Into<String>) {
        let msg = msg.into();
        let mut state = Self::state().lock().unwrap();
        if state.verbosity > 3 {
            let msg = if state.java_log_style { Self::java_decimal_commas(&msg) } else { msg };
            state.ui.print(msg_module, PrintLevel::DETAIL, &msg);
        }
    }

    pub fn print_info(msg_module: Module, msg: impl Into<String>) {
        let msg = msg.into();
        let mut state = Self::state().lock().unwrap();
        if state.verbosity > 2 {
            let msg = if state.java_log_style { Self::java_decimal_commas(&msg) } else { msg };
            state.ui.print(msg_module, PrintLevel::INFO, &msg);
        }
    }

    pub fn print_warning(msg_module: Module, msg: impl Into<String>) {
        let msg = msg.into();
        let mut state = Self::state().lock().unwrap();
        if state.verbosity > 1 {
            let msg = if state.java_log_style { Self::java_decimal_commas(&msg) } else { msg };
            state.ui.print(msg_module, PrintLevel::WARN, &msg);
        }
    }

    pub fn print_error(msg_module: Module, msg: impl Into<String>) {
        let msg = msg.into();
        let mut state = Self::state().lock().unwrap();
        if state.verbosity > 0 {
            let msg = if state.java_log_style { Self::java_decimal_commas(&msg) } else { msg };
            state.ui.print(msg_module, PrintLevel::ERROR, &msg);
        }
    }

    pub fn task_start(s: &str, min: i32, max: i32) {
        Self::state().lock().unwrap().ui.task_start(s, min, max);
    }

    pub fn task_update(current: i32) {
        Self::state().lock().unwrap().ui.task_update(current);
    }

    pub fn task_stop() {
        let mut state = Self::state().lock().unwrap();
        state.ui.task_stop();
        state.canceled = false;
    }

    pub fn task_cancel() {
        let mut state = Self::state().lock().unwrap();
        state.canceled = true;
        if state.verbosity > 2 {
            let msg = "Abort requested by the user ...";
            state.ui.print(Module::GUI, PrintLevel::INFO, msg);
        }
    }

    pub fn task_canceled() -> bool {
        let mut state = Self::state().lock().unwrap();
        if state.canceled {
            if state.verbosity > 2 {
                let msg = "Abort request noticed by the current task";
                state.ui.print(Module::GUI, PrintLevel::INFO, msg);
            }
            true
        } else {
            false
        }
    }
}
