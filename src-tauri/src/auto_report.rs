//! Automatic error reports, off until the user turns them on. Every notification (`Error` and
//! `Critical`) is posted to the report form from a thread of its own, so the error log never waits
//! for the network. The same error is sent once per version, with a daily cap.
//!
//! Development and native-test builds never reach the real form: they only send to the local
//! address in `SPARK_AUTO_REPORT_URL`, so a test cannot publish a report.
use crate::error_log::{ErrorReport, Level};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        OnceLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

/// The form of `src/lib/services/error-report.js`, at its submission address.
const FORM_URL: &str = "https://docs.google.com/forms/d/e/1FAIpQLSdObtVRgOG6HM3iXVc5Q9uFnTQlOjRU75Gv6JZzND-BpcPptQ/formResponse";
const FORM_REPORT_FIELD: &str = "entry.2005648860";
const OVERRIDE_VARIABLE: &str = "SPARK_AUTO_REPORT_URL";
const NATIVE_TESTS_IDENTIFIER: &str = "org.spark.browser.native-tests";
const LEDGER_NAME: &str = "auto-report.json";
const MAX_PER_DAY: u32 = 10;
const MAX_REMEMBERED: usize = 200;
const MAX_TEXT: usize = 6_000;
const TIMEOUT: Duration = Duration::from_secs(20);

static ENABLED: AtomicBool = AtomicBool::new(false);
static QUEUE: OnceLock<SyncSender<ErrorReport>> = OnceLock::new();

/// Private windows and the profile picker never send reports.
pub fn supported(app: &AppHandle) -> bool {
    app.try_state::<crate::private_session::PrivateRole>()
        .is_none_or(|role| !role.is_private())
        && app
            .try_state::<crate::profile::ProfileRole>()
            .is_none_or(|role| !role.is_picker())
}

/// Starts the sending thread with the saved choice. Call once the database is open.
pub fn start(app: &AppHandle, enabled: bool) {
    if !supported(app) {
        return;
    }
    let development = cfg!(debug_assertions) || app.config().identifier == NATIVE_TESTS_IDENTIFIER;
    let Some(url) = destination(development, std::env::var(OVERRIDE_VARIABLE).ok()) else {
        crate::error_log::report(
            Level::Info,
            "auto-report",
            "Automatic error reports are not sent from development builds",
            "",
        );
        set_enabled(enabled);
        return;
    };
    let data_directory = match app.path().app_data_dir() {
        Ok(directory) => directory,
        Err(error) => {
            crate::error_log::warn(&format!("Automatic error reports cannot start: {error}"));
            return;
        }
    };
    let ledger = crate::error_log::directory(&data_directory).join(LEDGER_NAME);
    let (sender, receiver) = mpsc::sync_channel(16);
    let spawned = std::thread::Builder::new()
        .name("spark-auto-report".into())
        .spawn(move || run(receiver, &url, &ledger));
    match spawned {
        Ok(_) => crate::error_log::ignored(QUEUE.set(sender).map_err(|_| "already started")),
        Err(error) => {
            crate::error_log::warn(&format!("Automatic error reports cannot start: {error}"))
        }
    }
    set_enabled(enabled);
}

/// Applies the choice. Turning it on also sends the errors already shown in this run.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Release);
    if enabled {
        crate::error_log::recent_notified().iter().for_each(submit);
    }
}

/// Queues a notification for sending, when the user asked for it. Never blocks.
pub fn submit(report: &ErrorReport) {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    if let Some(queue) = QUEUE.get() {
        crate::error_log::ignored(queue.try_send(report.clone()));
    }
}

fn destination(development: bool, local: Option<String>) -> Option<String> {
    if !development {
        return Some(FORM_URL.into());
    }
    local.filter(|address| {
        tauri::Url::parse(address)
            .is_ok_and(|url| url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))
    })
}

/// What was already sent, kept between runs so a crash loop cannot flood the form.
#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    day: u64,
    sent_today: u32,
    sent: Vec<String>,
}

impl Ledger {
    fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn allows(&mut self, key: &str, day: u64) -> bool {
        if self.day != day {
            self.day = day;
            self.sent_today = 0;
        }
        self.sent_today < MAX_PER_DAY && !self.sent.iter().any(|sent| sent == key)
    }

    fn record(&mut self, key: String) {
        self.sent_today += 1;
        if self.sent.len() >= MAX_REMEMBERED {
            self.sent.remove(0);
        }
        self.sent.push(key);
    }
}

/// Counters, line numbers and times do not turn one error into many.
fn key_of(report: &ErrorReport) -> String {
    let summary: String = report
        .summary
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    format!("{}:{}:{summary}", report.version, report.kind)
}

/// Nobody reviews an automatic report, so whole addresses and e-mails are removed, on top of the
/// redaction the log already did.
fn scrub(text: &str) -> String {
    let separator = |c: char| c.is_whitespace() || "\"'()<>[]{},;".contains(c);
    text.split_inclusive(separator)
        .map(|piece| {
            let token = piece.trim_end_matches(separator);
            let rest = &piece[token.len()..];
            if let Some(marker) = token.find("://") {
                let start = token[..marker]
                    .rfind(|c: char| !c.is_ascii_alphabetic())
                    .map_or(0, |i| i + 1);
                format!("{}[address]{rest}", &token[..start])
            } else if is_email(token) {
                format!("[email]{rest}")
            } else {
                piece.to_owned()
            }
        })
        .collect()
}

fn is_email(token: &str) -> bool {
    !token.contains(['/', '\\'])
        && token.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty() && domain.trim_end_matches('.').contains('.')
        })
}

/// The first line is the type and summary, as in the manual report: the bot titles and groups by it.
fn message(report: &ErrorReport) -> String {
    let headline = format!("[{}] {}", report.kind, report.summary)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let level = format!("{:?}", report.level).to_lowercase();
    let text = scrub(&format!(
        "{headline}\n\nSpark version: {}\nSystem: {}\nTime (UTC): {}\nLevel: {level}\n\
         Sent: automatically\n\nDetails:\n{}",
        report.version, report.os, report.time, report.details
    ));
    if text.chars().count() <= MAX_TEXT {
        return text;
    }
    let mut cut: String = text.chars().take(MAX_TEXT).collect();
    cut.push_str("\n… (cut; the full text is in spark-errors.log)");
    cut
}

fn send(client: &reqwest::blocking::Client, url: &str, text: &str) -> Result<(), String> {
    let response = client
        .post(url)
        .form(&[(FORM_REPORT_FIELD, text)])
        .send()
        .map_err(|e| e.to_string())?;
    let status = response.status();
    // A form that asks to sign in answers 200 from another page.
    if !status.is_success() || !response.url().path().ends_with("/formResponse") {
        return Err(format!("the form answered {status} and did not accept it"));
    }
    Ok(())
}

fn client() -> Result<reqwest::blocking::Client, String> {
    crate::network::http::blocking_client()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())
}

fn run(receiver: Receiver<ErrorReport>, url: &str, ledger_path: &PathBuf) {
    // `Warning` only: an `Error` here would be reported, and fail, again.
    let failed = |details: String| {
        crate::error_log::report(
            Level::Warning,
            "auto-report",
            "An error report could not be sent",
            &details,
        )
    };
    let client = match client() {
        Ok(client) => client,
        Err(error) => return failed(error),
    };
    for report in receiver {
        // Turned off while this one waited.
        if !ENABLED.load(Ordering::Acquire) {
            continue;
        }
        let day = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86_400);
        let key = key_of(&report);
        let mut ledger = Ledger::load(ledger_path);
        if !ledger.allows(&key, day) {
            continue;
        }
        if let Err(error) = send(&client, url, &message(&report)) {
            failed(error);
            continue;
        }
        ledger.record(key);
        match serde_json::to_vec(&ledger) {
            Ok(bytes) => crate::error_log::ignored(std::fs::write(ledger_path, bytes)),
            Err(error) => failed(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(summary: &str, details: &str) -> ErrorReport {
        ErrorReport {
            id: "error-0".into(),
            level: Level::Critical,
            kind: "panic".into(),
            summary: summary.into(),
            details: details.into(),
            version: "0.2.0",
            os: "windows",
            time: "2026-12-03 10:00:00".into(),
        }
    }

    #[test]
    fn development_builds_only_send_to_a_local_address() {
        assert_eq!(destination(false, None).as_deref(), Some(FORM_URL));
        assert_eq!(destination(true, None), None);
        assert_eq!(destination(true, Some(FORM_URL.into())), None);
        assert_eq!(
            destination(true, Some("http://127.0.0.1:1/formResponse".into())).as_deref(),
            Some("http://127.0.0.1:1/formResponse")
        );
        // A release build ignores the variable.
        assert_eq!(
            destination(false, Some("http://127.0.0.1:1/x".into())).as_deref(),
            Some(FORM_URL)
        );
    }

    #[test]
    fn addresses_and_emails_are_removed() {
        assert_eq!(
            scrub("at f (https://bank.test/…) by a.b@mail.test, load@file:///x/y"),
            "at f ([address]) by [email], load@[address]"
        );
        assert_eq!(
            scrub("node_modules/@tauri-apps/api.js:1"),
            "node_modules/@tauri-apps/api.js:1"
        );
    }

    #[test]
    fn the_first_line_is_the_type_and_summary() {
        let text = message(&report("boom\nsecond line", "at src/lib.rs:1"));
        assert_eq!(text.lines().next(), Some("[panic] boom second line"));
        assert!(text.contains("Level: critical"));
        assert!(text.contains("Sent: automatically"));
        assert!(message(&report("x", &"y".repeat(20_000))).chars().count() < MAX_TEXT + 100);
    }

    #[test]
    fn an_error_is_sent_once_per_version_with_a_daily_cap() {
        assert_eq!(
            key_of(&report("failed at 10", "")),
            key_of(&report("failed at 99", ""))
        );
        let mut ledger = Ledger::default();
        assert!(ledger.allows("a", 1));
        ledger.record("a".into());
        assert!(!ledger.allows("a", 2));
        for n in 0..MAX_PER_DAY {
            assert!(ledger.allows(&n.to_string(), 3));
            ledger.record(n.to_string());
        }
        assert!(!ledger.allows("more", 3));
        assert!(ledger.allows("more", 4));
    }

    /// Posts one clearly marked test report to the real form. Run on purpose only:
    /// `cargo test --lib auto_report -- --ignored`.
    #[test]
    #[ignore = "writes to the real report form"]
    fn the_real_form_accepts_a_report() {
        let text = message(&report(
            "TEST automatic sending, safe to close",
            "Sent once by a developer test.",
        ));
        send(&client().unwrap(), FORM_URL, &text).unwrap();
    }
}
