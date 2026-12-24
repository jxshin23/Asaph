//! A small log file users can send when something goes wrong.
//! It never holds sign-in tokens, and web addresses are cut before their query,
//! where SoundCloud puts its signatures.
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Past this size the file becomes `asaph.old.log` and a fresh one starts.
const LIMIT: u64 = 1024 * 1024;
static LOCK: Mutex<()> = Mutex::new(());
static ENABLED: AtomicBool = AtomicBool::new(false);

macro_rules! log {
    ($($arg:tt)*) => {
        $crate::logger::write(format_args!($($arg)*))
    };
}

pub fn path() -> Option<PathBuf> {
    Some(crate::storage::path("logs").ok()?.join("asaph.log"))
}

/// Records crashes and picks up the saved on/off choice. Call once at startup.
pub fn init() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(format_args!("CRASH: {info}"));
        hook(info);
    }));
    set_enabled(crate::settings::load().general.problem_log);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Follows the switch in Settings. Turning it on notes the version and system.
pub fn set_enabled(on: bool) {
    if !ENABLED.swap(on, Ordering::Relaxed) && on {
        write(format_args!(
            "--- log on: Asaph {} on {} {} ---",
            crate::update::current(),
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    }
}

/// Does nothing while the log is switched off.
pub fn write(message: std::fmt::Arguments) {
    if cfg!(test) || !enabled() {
        return;
    }
    let Some(path) = path() else {
        return;
    };
    let thread = std::thread::current();
    let line = format!(
        "{} [{}] {}",
        timestamp(),
        thread.name().unwrap_or("-"),
        redact(&message.to_string())
    );
    let Ok(_guard) = LOCK.lock() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).is_ok_and(|file| file.len() > LIMIT) {
        let _ = std::fs::rename(&path, path.with_file_name("asaph.old.log"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{line}");
    }
}

fn redact(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            if word.contains("://") {
                word.split(['?', '#']).next().unwrap_or_default()
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// UTC, so logs from different users can be compared.
fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = date(secs / 86_400);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}:{:02}Z",
        secs / 3600 % 24,
        secs / 60 % 60,
        secs % 60
    )
}

/// Days since 1970-01-01 as a calendar date.
fn date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + u64::from(month <= 2), month, day)
}
