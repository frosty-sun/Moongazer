// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! What "Send device statistics and error reports" in the settings turns on and off: the
//! device ID on requests to the app's own server, and a summary of the app's errors, sent
//! there once an hour.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::public_data;
use crate::snapshots::{SnapshotError, Storage};
use crate::user_agent::version;

mod collect;
mod scrub;

#[cfg(windows)]
pub use collect::panic_told;
use collect::{command_told, ui_told};
pub use collect::{layer, panicked};

/// On until the player turns it off.
const SETTING: &str = "report.enabled";
/// After a start with no crash to report, for what goes wrong while the app starts.
const FIRST_REPORT: Duration = Duration::from_secs(10);
const HOUR: Duration = Duration::from_secs(3600);
/// The most errors the server takes in one report, and the highest count of one.
const MAX_SENT: usize = 20;
const MAX_COUNT: u64 = 1_000_000;
/// The different errors kept: a PC that never reaches the server keeps them all.
const MAX_KEPT: usize = 100;
/// In characters; the server takes 100 and 2000.
const MAX_SOURCE: usize = 100;
const MAX_MESSAGE: usize = 500;
/// The `capture` of an [`Environment`] while auto sync reads nothing.
pub const NOT_CAPTURING: &str = "none";

/// Most severe first, which is the order a report lists them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Panic,
    Error,
    Warn,
}

/// What an error happened in, the last time it did. The server knows none of these names: one
/// more here needs nothing there (at most 8, with values of 1 to 64 characters).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Environment {
    /// How auto sync captured (see `way_name` in capture/service.rs).
    capture: Cow<'static, str>,
    /// "yes" or "no": the app runs as administrator.
    elevated: Cow<'static, str>,
    /// "installed" or "portable".
    install: Cow<'static, str>,
}

impl Environment {
    fn new(elevated: bool, portable: bool) -> Self {
        Self {
            capture: NOT_CAPTURING.into(),
            elevated: if elevated { "yes" } else { "no" }.into(),
            install: if portable { "portable" } else { "installed" }.into(),
        }
    }
}

/// One error as a report lists it, which is also how the file keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    level: Level,
    source: String,
    message: String,
    environment: Environment,
    /// Times since a report last held it.
    count: u64,
    /// RFC 3339, in UTC.
    last_at: String,
}

impl Seen {
    fn same(&self, level: Level, source: &str, message: &str) -> bool {
        self.level == level && self.source == source && self.message == message
    }
}

/// The file between runs. Counts of another version are not this version's to report.
#[derive(Serialize, Deserialize)]
struct Kept<T> {
    version: String,
    errors: T,
}

#[derive(Serialize)]
struct Report<'a> {
    app_version: &'a str,
    os_build: &'a str,
    errors: &'a [Seen],
}

pub struct Reporter {
    on: AtomicBool,
    file: PathBuf,
    /// As it is now.
    environment: Mutex<Environment>,
    seen: Mutex<Vec<Seen>>,
}

impl Reporter {
    fn new(file: PathBuf, on: bool, environment: Environment) -> Self {
        let kept =
            public_data::read_json::<Kept<Vec<Seen>>>(&file, 1 << 20).unwrap_or_else(|err| {
                tracing::info!(error = %format!("{err:#}"), "kept error counts unreadable");
                None
            });
        let seen = kept
            .filter(|kept| on && kept.version == version())
            .map_or_else(Vec::new, |kept| kept.errors);
        Self {
            on: AtomicBool::new(on),
            file,
            environment: Mutex::new(environment),
            seen: Mutex::new(seen),
        }
    }

    fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    fn environment(&self) -> MutexGuard<'_, Environment> {
        self.environment.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn seen(&self) -> MutexGuard<'_, Vec<Seen>> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Turning it off forgets what was counted, on disk too.
    fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        if !on {
            self.seen().clear();
            self.write(&[]);
        }
    }

    /// Counts one more of an error. `source` and `message` tell it from other errors.
    fn record(&self, level: Level, source: &str, message: &str, at: SystemTime) {
        let environment = self.environment().clone();
        let mut seen = self.seen();
        // With the lock held: turning it off clears the counts after this one, not before.
        if self.on() {
            count(&mut seen, level, source, message, environment, at);
        }
    }

    /// Counts a panic and keeps the counts at once: the app ends from the panic hook.
    fn record_panic(&self, source: &str, message: &str, at: SystemTime) {
        if !self.on() {
            return;
        }
        // Nothing can panic while it holds this one.
        let environment = self.environment().clone();
        let seen = {
            // Not waiting for the lock: the thread that panicked may be the one holding it.
            let mut seen = match self.seen.try_lock() {
                Ok(seen) => seen,
                Err(TryLockError::Poisoned(err)) => err.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            count(&mut seen, Level::Panic, source, message, environment, at);
            seen.clone()
        };
        self.write(&seen);
    }

    /// The next report's body and the errors it lists; `None` with none to report.
    fn report(&self, os_build: &str) -> Option<(Vec<u8>, Vec<Seen>)> {
        let mut sent = self.seen().clone();
        // The timestamps all have one form, so they sort as text.
        sent.sort_by(|a, b| (a.level, Reverse(&a.last_at)).cmp(&(b.level, Reverse(&b.last_at))));
        sent.truncate(MAX_SENT);
        for one in &mut sent {
            one.count = one.count.min(MAX_COUNT);
        }
        let report = Report {
            app_version: version(),
            os_build,
            errors: &sent,
        };
        let body = serde_json::to_vec(&report).ok()?;
        (!sent.is_empty()).then_some((body, sent))
    }

    /// What the server's answer to a report makes of the errors it listed.
    fn answered(&self, status: Option<u16>, sent: &[Seen]) {
        // Taken, or refused in a way that sending it again would not change: either way
        // these counts are done with. Anything else (too many reports this hour, the server
        // or the network down, a server that takes no reports yet) leaves them for the next
        // hour's report.
        if matches!(status, Some(200 | 400 | 413 | 422)) {
            let mut seen = self.seen();
            for done in sent {
                let same = |one: &&mut Seen| one.same(done.level, &done.source, &done.message);
                if let Some(one) = seen.iter_mut().find(same) {
                    // More of it may have come while the report was on its way.
                    one.count = one.count.saturating_sub(done.count);
                }
            }
            seen.retain(|one| one.count > 0);
        }
        // Not a warning: this module's own warnings would be counted and reported too.
        tracing::info!(status, errors = sent.len(), "error report sent");
        self.save();
    }

    /// None with a crash kept from the run before: this one may end as soon.
    fn first_wait(&self) -> Duration {
        if self.seen().iter().any(|one| one.level == Level::Panic) {
            Duration::ZERO
        } else {
            FIRST_REPORT
        }
    }

    async fn send(&self, app: &AppHandle) {
        if !self.on() {
            return;
        }
        let Some((body, sent)) = self.report(os_build()) else {
            return;
        };
        let status = public_data::post_errors(app, body).await;
        self.answered(status, &sent);
    }

    fn save(&self) {
        // While off there is nothing to keep, and a run whose database would not open leaves
        // the file for the next one.
        if !self.on() {
            return;
        }
        let seen = self.seen().clone();
        self.write(&seen);
        // Turned off meanwhile, it may have removed the file before this wrote it.
        if !self.on() {
            self.write(&[]);
        }
    }

    /// Never with the lock held: a warning logged from here would wait for it forever.
    fn write(&self, seen: &[Seen]) {
        let done = if seen.is_empty() {
            match fs::remove_file(&self.file) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err.into()),
                _ => Ok(()),
            }
        } else {
            let kept = Kept {
                version: version().to_owned(),
                errors: seen,
            };
            public_data::store(&self.file, &kept)
        };
        if let Err(err) = done {
            tracing::info!(error = %format!("{err:#}"), "error counts not kept");
        }
    }
}

fn count(
    seen: &mut Vec<Seen>,
    level: Level,
    source: &str,
    message: &str,
    environment: Environment,
    at: SystemTime,
) {
    let source = clip(source, MAX_SOURCE);
    let message = clip(message, MAX_MESSAGE);
    // The server refuses a whole report for one empty text.
    if source.is_empty() || message.is_empty() {
        return;
    }
    let last_at = DateTime::<Utc>::from(at).to_rfc3339_opts(SecondsFormat::Secs, true);
    if let Some(one) = seen.iter_mut().find(|one| one.same(level, source, message)) {
        one.count = one.count.saturating_add(1);
        one.environment = environment;
        one.last_at = last_at;
        return;
    }
    if seen.len() >= MAX_KEPT {
        // The oldest of the least severe makes room, unless all are more severe than this one.
        let least = (0..seen.len()).max_by_key(|&n| (seen[n].level, Reverse(&seen[n].last_at)));
        match least {
            Some(n) if seen[n].level >= level => seen.swap_remove(n),
            _ => return,
        };
    }
    seen.push(Seen {
        level,
        source: source.to_owned(),
        message: message.to_owned(),
        environment,
        count: 1,
        last_at,
    });
}

fn clip(text: &str, chars: usize) -> &str {
    text.char_indices()
        .nth(chars)
        .map_or(text, |(end, _)| &text[..end])
}

/// "10.0.26100": the version Windows reports of itself.
#[cfg(windows)]
fn os_build() -> &'static str {
    static BUILD: OnceLock<String> = OnceLock::new();
    BUILD.get_or_init(|| {
        let read = || {
            let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
                .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
                .ok()?;
            let major: u32 = key.get_value("CurrentMajorVersionNumber").ok()?;
            let minor: u32 = key.get_value("CurrentMinorVersionNumber").ok()?;
            let build: String = key.get_value("CurrentBuildNumber").ok()?;
            let build: u32 = build.parse().ok()?;
            Some(format!("{major}.{minor}.{build}"))
        };
        read().unwrap_or_else(|| "Windows".to_owned())
    })
}

#[cfg(target_os = "linux")]
fn os_build() -> &'static str {
    static BUILD: OnceLock<String> = OnceLock::new();
    BUILD.get_or_init(|| {
        kernel(&fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default())
    })
}

/// "Linux 6.8.0" of the kernel release "6.8.0-45-generic": what follows the numbers is the
/// distribution's or the builder's own text.
#[cfg(any(target_os = "linux", test))]
fn kernel(release: &str) -> String {
    let numbers = release
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .take(32);
    format!("Linux {}", numbers.collect::<String>())
        .trim_end()
        .to_owned()
}

/// Set once by [`start`], on a PC with a device ID.
static REPORTER: OnceLock<Reporter> = OnceLock::new();

/// Whether requests to the app's own server carry the device ID now.
pub fn on() -> bool {
    REPORTER.get().is_some_and(Reporter::on)
}

/// How auto sync captures from now on, for the errors that happen meanwhile.
pub fn set_capture(way: &'static str) {
    if let Some(reporter) = REPORTER.get() {
        reporter.environment().capture = way.into();
    }
}

/// Keeps the counts for the next run's first report.
pub fn save() {
    if let Some(reporter) = REPORTER.get() {
        reporter.save();
    }
}

/// The player's choice; off while the database cannot tell it.
fn chosen(storage: &Storage) -> Result<bool, SnapshotError> {
    let value = storage.read_setting(SETTING)?;
    Ok(value.as_deref() != Some("false"))
}

/// Before the first request to the app's own server, which already follows the choice.
pub fn start(storage: &Storage, file: PathBuf, portable: bool) {
    #[cfg(windows)]
    let elevated = crate::win::grant::elevated();
    // There only the capture mode is started as root.
    #[cfg(target_os = "linux")]
    let elevated = false;
    if crate::device::id().is_some() {
        REPORTER.get_or_init(|| {
            let on = chosen(storage).unwrap_or(false);
            Reporter::new(file, on, Environment::new(elevated, portable))
        });
    }
}

/// After `public_data::start`, whose client sends the reports.
pub fn send_hourly(app: &AppHandle) {
    let Some(reporter) = REPORTER.get() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(reporter.first_wait()).await;
        loop {
            reporter.send(&app).await;
            tokio::time::sleep(HOUR).await;
        }
    });
}

/// Logs and counts an error of the page. One that repeats, a timer's say, is logged once a run
/// and only counted from then on.
fn ui_error(reporter: Option<&Reporter>, level: Level, (source, message): (String, String)) {
    /// As many as a report's list keeps, or a text that changes every time would fill the log.
    static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let line = format!("{message} ({source})");
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if logged.len() < MAX_KEPT && !logged.contains(&line) {
        // Not under the app's own target, or the layer would count it as this line's error.
        if level == Level::Warn {
            tracing::warn!(target: "ui", "{line}");
        } else {
            tracing::error!(target: "ui", "{line}");
        }
        logged.push(line);
    }
    if let Some(reporter) = reporter {
        reporter.record(level, &source, &message, SystemTime::now());
    }
}

/// An error the page did not handle.
#[tauri::command]
pub fn report_ui_error(message: &str, stack: &str) {
    ui_error(REPORTER.get(), Level::Error, ui_told(message, stack));
}

/// A command that failed, which the page shows the player.
#[tauri::command]
pub fn report_failed_command(command: &str, message: &str) {
    ui_error(REPORTER.get(), Level::Warn, command_told(command, message));
}

#[tauri::command]
pub fn report_enabled(storage: State<'_, Storage>) -> Result<bool, SnapshotError> {
    chosen(&storage)
}

#[tauri::command]
pub fn set_report_enabled(storage: State<'_, Storage>, on: bool) -> Result<(), SnapshotError> {
    storage.set_setting(SETTING, &on.to_string())?;
    if let Some(reporter) = REPORTER.get() {
        reporter.set_on(on);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
