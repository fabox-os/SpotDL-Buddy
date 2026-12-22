//! Console logger that also keeps recent lines for the GUI.
use std::collections::VecDeque;
use std::sync::Mutex;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static LOGGER: Logger = Logger;

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("spotdl") && m.level() <= log::max_level()
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = format!("{:<5} {}", r.level(), r.args());
        eprintln!("{line}");
        let mut lines = LINES.lock().unwrap();
        lines.push_back(line);
        if lines.len() > 500 {
            lines.pop_front();
        }
    }

    fn flush(&self) {}
}

pub fn init(level: &str) {
    let _ = log::set_logger(&LOGGER);
    set_level(level);
}

pub fn set_level(level: &str) {
    log::set_max_level(match level.to_uppercase().as_str() {
        "CRITICAL" | "FATAL" | "ERROR" => log::LevelFilter::Error,
        "WARNING" => log::LevelFilter::Warn,
        "DEBUG" | "MATCH" => log::LevelFilter::Debug,
        _ => log::LevelFilter::Info,
    });
}

pub fn lines() -> Vec<String> {
    LINES.lock().unwrap().iter().cloned().collect()
}
