//! An interface can stop answering while its processes stay alive (a script that never ends, for
//! instance): nothing reports that, and the thread watched by `error_log` keeps running. So each
//! interface is asked a question every few seconds. It is the native side that asks, because the
//! engine slows down the timers of a hidden or minimized interface.
use super::process_failure::{self, Failure};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Time is counted in rounds, so a computer that slept does not look like a frozen interface.
const ROUND: Duration = Duration::from_secs(5);
const WARN_AFTER: u32 = 3;
const RECOVER_AFTER: u32 = 9;
const RESTART_AFTER: u32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Warn,
    /// Stop whatever the interface is running and load it again.
    Recover,
    /// Loading it again did not help.
    Restart,
    /// It answered again after a silence long enough to have been reported.
    Answered(u32),
}

/// The silence of one interface.
#[derive(Debug, Default)]
pub struct Silence {
    rounds: u32,
}

impl Silence {
    /// One round went by; `answered` says whether the last question got its answer.
    pub fn round(&mut self, answered: bool) -> Step {
        if answered {
            let rounds = std::mem::take(&mut self.rounds);
            return if rounds >= WARN_AFTER {
                Step::Answered(rounds)
            } else {
                Step::Nothing
            };
        }
        self.rounds += 1;
        match self.rounds {
            WARN_AFTER => Step::Warn,
            RECOVER_AFTER => Step::Recover,
            RESTART_AFTER => Step::Restart,
            _ => Step::Nothing,
        }
    }
}

struct Watched {
    answer: Arc<AtomicBool>,
    silence: Silence,
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("interface-watch".into())
        .spawn(move || {
            let mut watched: HashMap<String, Watched> = HashMap::new();
            loop {
                std::thread::sleep(ROUND);
                // A stuck interface thread cannot carry questions; `error_log` reports that one.
                if !crate::error_log::main_thread_answering() {
                    continue;
                }
                round(&app, &mut watched);
            }
        });
    if let Err(error) = spawned {
        crate::error_log::warn(&format!("Could not watch the interface: {error}"));
    }
}

fn round(app: &AppHandle, watched: &mut HashMap<String, Watched>) {
    let interfaces: Vec<_> = app
        .webviews()
        .into_iter()
        .filter(|(label, _)| crate::state::tab_model::is_window_label(label))
        .collect();
    watched.retain(|label, _| interfaces.iter().any(|(known, _)| known == label));
    for (label, view) in interfaces {
        let Some(entry) = watched.get_mut(&label) else {
            let first = Watched {
                answer: ask(&view),
                silence: Silence::default(),
            };
            watched.insert(label, first);
            continue;
        };
        let answered = entry.answer.load(Ordering::Acquire);
        let step = entry.silence.round(answered);
        // While a question waits, no other is queued behind it. After a recovery the reloaded
        // interface never answers the old one, so it is asked again every round.
        if answered || entry.silence.rounds > RECOVER_AFTER {
            entry.answer = ask(&view);
        }
        act(app, &label, step);
    }
}

fn ask(view: &tauri::Webview) -> Arc<AtomicBool> {
    let answer = Arc::new(AtomicBool::new(false));
    let received = answer.clone();
    if let Err(error) = view.eval_with_callback("1", move |_| {
        crate::isolate::run(|| received.store(true, Ordering::Release));
    }) {
        crate::error_log::warn(&format!(
            "Could not ask {} whether it answers: {error}",
            view.label()
        ));
    }
    answer
}

fn act(app: &AppHandle, label: &str, step: Step) {
    use crate::error_log::{report, Level};
    let seconds = |rounds: u32| u64::from(rounds) * ROUND.as_secs();
    match step {
        Step::Nothing => {}
        Step::Warn => report(
            Level::Warning,
            "hang",
            &format!(
                "The interface of {label} has not answered for {} s",
                seconds(WARN_AFTER)
            ),
            &format!(
                "What the app was doing, oldest first:\n{}",
                crate::error_log::context()
            ),
        ),
        Step::Answered(rounds) => report(
            Level::Info,
            "hang",
            &format!(
                "The interface of {label} answered again after about {} s",
                seconds(rounds)
            ),
            "",
        ),
        // A debugger pausing the interface looks exactly like a freeze, so development only reports.
        Step::Recover | Step::Restart if tauri::is_dev() => report(
            Level::Warning,
            "hang",
            &format!("The interface of {label} is still silent; development builds leave it alone"),
            "",
        ),
        Step::Recover => process_failure::handle(
            app,
            label,
            Failure::Hung,
            format!("no answer for {} s", seconds(RECOVER_AFTER)),
        ),
        Step::Restart => process_failure::handle(
            app,
            label,
            Failure::StillHung,
            format!("no answer for {} s", seconds(RESTART_AFTER)),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silent(silence: &mut Silence, rounds: u32) -> Vec<(u32, Step)> {
        (1..=rounds)
            .map(|round| (round, silence.round(false)))
            .filter(|(_, step)| *step != Step::Nothing)
            .collect()
    }

    #[test]
    fn silence_is_reported_then_recovered_then_restarted_once_each() {
        assert_eq!(
            silent(&mut Silence::default(), RESTART_AFTER + 20),
            [
                (WARN_AFTER, Step::Warn),
                (RECOVER_AFTER, Step::Recover),
                (RESTART_AFTER, Step::Restart),
            ]
        );
    }

    #[test]
    fn an_answer_starts_the_count_again() {
        let mut silence = Silence::default();
        silent(&mut silence, WARN_AFTER - 1);
        assert_eq!(silence.round(true), Step::Nothing);
        assert_eq!(silent(&mut silence, WARN_AFTER), [(WARN_AFTER, Step::Warn)]);
        assert_eq!(silence.round(true), Step::Answered(WARN_AFTER));
    }
}
