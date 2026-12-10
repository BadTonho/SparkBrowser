//! The Discord card of the new tab and of the vertical-tabs sidebar: the current call and the unread
//! counters.
//!
//! Discord offers no interface for this, so Spark asks the page of its Discord panel
//! (`window::web_apps`) by running `discord_page.js` and reading the value it returns. The page gets
//! no bridge to the browser. What comes back is untrusted: it is bounded and checked here. Names,
//! counters, profile pictures (fetched here, only from Discord's picture hosts) and one picture a
//! second of a shared screen being watched are kept in memory, never logged or saved. While the widget
//! is on and its card is on screen, the panel is loaded hidden so it stays connected. A Discord client
//! takes a few hundred megabytes, so the page is closed again when the widget is turned off, and after
//! `UNLOAD_AFTER` without the card on screen. Windows only.
#![cfg_attr(not(windows), allow(dead_code))]
use super::*;
use crate::error_log::{self, Level};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::time::{Duration, Instant};

const SCRIPT: &str = include_str!("discord_page.js");
const MAX_REPLY: usize = 16 * 1024;
const MAX_TEXT: usize = 80;
const MAX_ITEMS: usize = 5;
const MAX_PEOPLE: usize = 8;
const MAX_COUNT: u32 = 9999;
const MAX_ADDRESS: usize = 300;
const MAX_PICTURE: u64 = 96 * 1024;
const MAX_PICTURES: usize = 64;
const MAX_FRAME: usize = 300_000;
const FRAME_PREFIX: &str = "data:image/jpeg;base64,";
const IN_CALL: Duration = Duration::from_secs(2);
const IDLE: Duration = Duration::from_secs(5);
/// An answer that has not arrived by now is not coming (the page is loading or gone).
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);
/// The page is loaded again at most this often, so a page that keeps dying cannot loop.
const RELOAD_EVERY: Duration = Duration::from_secs(60);
/// The first load waits for start-up to finish with the pages the person is looking at.
const START_DELAY: Duration = Duration::from_secs(6);
/// Signed in but without the expected page for this long: Discord probably changed.
const UNREADABLE_AFTER: Duration = Duration::from_secs(60);
/// Without the card on screen this long, the page is closed to give its memory back. Not shorter than
/// `RELOAD_EVERY`, so the page can be loaded again as soon as the card comes back.
const UNLOAD_AFTER: Duration = Duration::from_secs(120);
const EVENT: &str = "discord-widget";

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Unread {
    pub key: String,
    pub name: String,
    pub count: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub name: String,
    pub speaking: bool,
    /// From the page, the address of the picture; in what the interface gets, the picture itself.
    #[serde(default)]
    pub avatar: Option<String>,
}

/// The shared screen being watched.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    pub name: String,
    /// The latest picture of it. Never taken from a reading.
    #[serde(skip_deserializing)]
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub channel: String,
    pub place: String,
    pub muted: Option<bool>,
    pub deafened: Option<bool>,
    pub participants: Vec<Person>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The panel is being loaded or has not answered yet.
    #[default]
    Loading,
    SignedOut,
    Ready,
    /// Signed in, but the page does not look as expected.
    Unreadable,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Card {
    pub status: Status,
    pub mentions: u32,
    pub unread: bool,
    pub items: Vec<Unread>,
    pub call: Option<Call>,
    pub stream: Option<Stream>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Page {
    Loading,
    SignedOut,
    App,
}

/// Which expected parts of the page were found. Only these reach the log.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Probes {
    nav: bool,
    account: bool,
    call: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reading {
    page: Page,
    mentions: u32,
    unread: bool,
    items: Vec<Unread>,
    call: Option<Call>,
    stream: Option<Stream>,
    probes: Probes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    image: Option<String>,
}

#[derive(Default)]
struct Inner {
    card: Card,
    /// Pictures by address; `None` while being fetched, or when fetching failed.
    pictures: HashMap<String, Option<String>>,
    frame: Option<String>,
    frame_asked: Option<Instant>,
    frame_waiting: bool,
    asked: Option<Instant>,
    waiting: bool,
    loaded: Option<Instant>,
    enabled_since: Option<Instant>,
    /// Since when no card shows Discord; `None` while one does.
    off_screen_since: Option<Instant>,
    lost_since: Option<Instant>,
    reported: bool,
    /// What the pages and the sidebar were last told.
    sent: String,
}

#[derive(Default)]
pub struct Service {
    inner: Mutex<Inner>,
}

fn text(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The id of an entry in Discord's server list: the only value from the page that goes back into it.
pub(crate) fn valid_key(key: &str) -> bool {
    key.strip_prefix("guildsnav___").is_some_and(|id| {
        (1..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// The address of a profile picture, only on the hosts Discord serves them from.
fn picture_address(raw: &str) -> Option<String> {
    if raw.len() > MAX_ADDRESS {
        return None;
    }
    let mut url = url::Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let path = url.path();
    let sized = match url.host_str()? {
        "cdn.discordapp.com" | "media.discordapp.net"
            if path.starts_with("/avatars/")
                || path.starts_with("/embed/avatars/")
                || (path.starts_with("/guilds/") && path.contains("/avatars/")) =>
        {
            true
        }
        // The pictures Discord gives people who chose none.
        "discord.com" if path.starts_with("/assets/") && path.ends_with(".png") => false,
        _ => return None,
    };
    url.set_query(sized.then_some("size=64"));
    url.set_fragment(None);
    Some(url.into())
}

/// A picture as a `data:` address, if it really is a small image.
fn picture_data(bytes: &[u8]) -> Option<String> {
    let kind = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, 0xff, ..] => "jpeg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        _ if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" => "webp",
        _ => return None,
    };
    (bytes.len() as u64 <= MAX_PICTURE)
        .then(|| format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

fn fetch_picture(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    let response = super::http::client()
        .ok()?
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .take(MAX_PICTURE + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    picture_data(&bytes)
}

/// The picture of a shared screen, only as the JPEG the page script makes.
fn parse_frame(raw: &str) -> Option<Option<String>> {
    if raw.len() > MAX_FRAME {
        return None;
    }
    let frame: Frame = serde_json::from_str(raw).ok()?;
    Some(frame.image.filter(|image| {
        image.strip_prefix(FRAME_PREFIX).is_some_and(|data| {
            !data.is_empty()
                && data
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        })
    }))
}

/// Checks and bounds what the page answered.
fn parse(raw: &str) -> Option<(Card, Probes, bool)> {
    if raw.len() > MAX_REPLY {
        return None;
    }
    let reading: Reading = serde_json::from_str(raw).ok()?;
    let status = match reading.page {
        Page::Loading => Status::Loading,
        Page::SignedOut => Status::SignedOut,
        Page::App => Status::Ready,
    };
    let items = reading
        .items
        .into_iter()
        .filter(|item| valid_key(&item.key) && item.count > 0)
        .map(|item| Unread {
            name: text(&item.name),
            count: item.count.min(MAX_COUNT),
            key: item.key,
        })
        .filter(|item| !item.name.is_empty())
        .take(MAX_ITEMS)
        .collect();
    let call = reading.call.map(|call| Call {
        channel: text(&call.channel),
        place: text(&call.place),
        muted: call.muted,
        deafened: call.deafened,
        participants: call
            .participants
            .into_iter()
            .map(|person| Person {
                name: text(&person.name),
                speaking: person.speaking,
                avatar: person.avatar.as_deref().and_then(picture_address),
            })
            .filter(|person| !person.name.is_empty())
            .take(MAX_PEOPLE)
            .collect(),
    });
    let stream = reading.stream.map(|stream| Stream {
        name: text(&stream.name),
        image: None,
    });
    let lost = reading.page == Page::App && !reading.probes.nav;
    Some((
        Card {
            status,
            mentions: reading.mentions.min(MAX_COUNT),
            unread: reading.unread,
            items,
            call,
            stream,
        },
        reading.probes,
        lost,
    ))
}

/// The script for one action, or nothing for an action that is not one of the widget's.
fn script(action: &str, key: &str) -> Option<String> {
    let allowed = match action {
        "read" | "frame" | "mute" | "deafen" | "hangup" => key.is_empty(),
        "item" => valid_key(key),
        _ => false,
    };
    let quoted = |value: &str| serde_json::to_string(value).ok();
    allowed
        .then(|| Some(format!("({SCRIPT})({},{})", quoted(action)?, quoted(key)?)))
        .flatten()
}

pub fn supported(app: &AppHandle) -> bool {
    cfg!(windows) && !super::spotify::private(app)
}

/// Where the card is shown: (new tab, sidebar).
fn settings(app: &AppHandle) -> (bool, bool) {
    app.state::<Widgets>()
        .runtime
        .lock()
        .map_or((false, false), |state| {
            (
                state.settings.discord_new_tab,
                state.settings.discord_sidebar,
            )
        })
}

fn enabled(app: &AppHandle) -> bool {
    let (new_tab, sidebar) = settings(app);
    supported(app) && (new_tab || sidebar)
}

/// What the new tab page shows.
pub(super) fn snapshot(app: &AppHandle) -> Option<Card> {
    if !enabled(app) {
        return None;
    }
    let service = app.state::<Widgets>();
    let inner = service.discord.inner.lock().ok()?;
    Some(shown(&inner))
}

/// The card with the pictures in place of their addresses.
fn shown(inner: &Inner) -> Card {
    let mut card = inner.card.clone();
    if let Some(call) = &mut card.call {
        for person in &mut call.participants {
            person.avatar = person
                .avatar
                .take()
                .and_then(|address| inner.pictures.get(&address).cloned().flatten());
        }
    }
    if let Some(stream) = &mut card.stream {
        stream.image.clone_from(&inner.frame);
    }
    card
}

/// The card of the vertical-tabs sidebar: only while its option is on.
pub(crate) fn sidebar_snapshot(app: &AppHandle) -> Option<Card> {
    settings(app).1.then(|| snapshot(app)).flatten()
}

/// Tells the new tab pages and the sidebar when the card changed.
fn publish(app: &AppHandle) {
    let sidebar = sidebar_snapshot(app);
    let signature = serde_json::to_string(&(snapshot(app), sidebar.is_some())).unwrap_or_default();
    {
        let service = app.state::<Widgets>();
        let Ok(mut inner) = service.discord.inner.lock() else {
            return;
        };
        if inner.sent == signature {
            return;
        }
        inner.sent = signature;
    }
    error_log::ignored(crate::security::emit_shell(app, EVENT, sidebar));
    super::broadcast(app);
}

#[cfg(windows)]
fn page(app: &AppHandle) -> Option<tauri::Webview> {
    app.get_webview(crate::commands::web_apps::WebApp::Discord.label())
}

#[cfg(windows)]
fn connect(app: &AppHandle) {
    if let Err(details) =
        crate::window::web_apps::preload(app, crate::commands::web_apps::WebApp::Discord)
    {
        error_log::report(
            Level::Warning,
            "discord-widget",
            "The Discord panel could not be loaded in the background",
            &details,
        );
    }
}

/// Closes the page if only the widget loaded it (one the person opened stays). Waits for the interface
/// thread, so it runs on a blocking thread of its own.
#[cfg(windows)]
fn unload(app: &AppHandle) {
    if !crate::window::web_apps::loaded_in_background(crate::commands::web_apps::WebApp::Discord) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(details) = crate::window::web_apps::unload_background(
            &app,
            crate::commands::web_apps::WebApp::Discord,
        ) {
            error_log::report(
                Level::Warning,
                "discord-widget",
                "The Discord panel loaded for the widget could not be closed",
                &details,
            );
        }
    });
}

/// Asks the page for its state. The answer arrives later, on the interface thread.
#[cfg(windows)]
fn ask(app: &AppHandle, view: &tauri::Webview) {
    let Some(script) = script("read", "") else {
        return;
    };
    let answer = app.clone();
    if let Err(error) = view.eval_with_callback(script, move |raw| {
        crate::isolate::run(|| accept(&answer, &raw));
    }) {
        error_log::ignored::<(), _>(Err(error));
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn accept(app: &AppHandle, raw: &str) {
    let service = app.state::<Widgets>();
    {
        let Ok(mut inner) = service.discord.inner.lock() else {
            return;
        };
        inner.waiting = false;
        let Some((mut card, probes, lost)) = parse(raw) else {
            // A page that is still starting answers with nothing.
            return;
        };
        if lost {
            let since = *inner.lost_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= UNREADABLE_AFTER {
                card.status = Status::Unreadable;
                if !inner.reported {
                    inner.reported = true;
                    error_log::report(
                        Level::Warning,
                        "discord-widget",
                        "The Discord widget could not find the server list in the signed-in page",
                        &format!(
                            "found: server list {}, account panel {}, call panel {}",
                            probes.nav, probes.account, probes.call
                        ),
                    );
                }
            } else {
                card.status = Status::Loading;
            }
        } else {
            inner.lost_since = None;
        }
        if card.stream.is_none() {
            inner.frame = None;
        }
        inner.card = card;
    }
    fetch_pictures(app);
    publish(app);
}

/// Fetches, once each, the pictures of the people in the call.
fn fetch_pictures(app: &AppHandle) {
    let wanted: Vec<String> = {
        let service = app.state::<Widgets>();
        let Ok(mut inner) = service.discord.inner.lock() else {
            return;
        };
        let addresses: Vec<String> = inner
            .card
            .call
            .iter()
            .flat_map(|call| &call.participants)
            .filter_map(|person| person.avatar.clone())
            .collect();
        if inner.pictures.len() + addresses.len() > MAX_PICTURES {
            inner.pictures.clear();
        }
        addresses
            .into_iter()
            .filter(|address| {
                let new = !inner.pictures.contains_key(address);
                if new {
                    inner.pictures.insert(address.clone(), None);
                }
                new
            })
            .collect()
    };
    for address in wanted {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let picture = fetch_picture(&address);
            if let Ok(mut inner) = app.state::<Widgets>().discord.inner.lock() {
                inner.pictures.insert(address, picture);
            }
            publish(&app);
        });
    }
}

/// Asks the page for one picture of the shared screen.
#[cfg(windows)]
fn ask_frame(app: &AppHandle, view: &tauri::Webview) {
    let Some(script) = script("frame", "") else {
        return;
    };
    let answer = app.clone();
    if let Err(error) = view.eval_with_callback(script, move |raw| {
        crate::isolate::run(|| accept_frame(&answer, &raw));
    }) {
        error_log::ignored::<(), _>(Err(error));
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn accept_frame(app: &AppHandle, raw: &str) {
    {
        let service = app.state::<Widgets>();
        let Ok(mut inner) = service.discord.inner.lock() else {
            return;
        };
        inner.frame_waiting = false;
        let Some(frame) = parse_frame(raw) else {
            return;
        };
        // An answer that arrives after the stream ended is dropped.
        inner.frame = frame.filter(|_| inner.card.stream.is_some());
    }
    publish(app);
}

/// One step of the background loop.
// Without the Windows block below, the early return is the last statement.
#[cfg_attr(not(windows), allow(clippy::needless_return))]
fn tick(app: &AppHandle) {
    let on = enabled(app) && !crate::app_lock::is_locked(app);
    let service = app.state::<Widgets>();
    if !on {
        if let Ok(mut inner) = service.discord.inner.lock() {
            inner.enabled_since = None;
            inner.off_screen_since = None;
            inner.card = Card::default();
            inner.pictures.clear();
            inner.frame = None;
        }
        publish(app);
        // Turned off: the page the widget loaded is closed, not kept until the next start.
        #[cfg(windows)]
        if page(app).is_some() {
            unload(app);
        }
        return;
    }
    #[cfg(windows)]
    {
        let view = page(app);
        // Asked before the lock: it waits for the interface thread.
        let (new_tab, sidebar) = settings(app);
        let on_screen = sidebar || (new_tab && super::visible(app));
        // Decide under the lock; call the engine only after it is released.
        let (load, read, frame, close) = {
            let Ok(mut inner) = service.discord.inner.lock() else {
                return;
            };
            let since = *inner.enabled_since.get_or_insert_with(Instant::now);
            let off_screen = if on_screen {
                inner.off_screen_since = None;
                None
            } else {
                Some(*inner.off_screen_since.get_or_insert_with(Instant::now))
            };
            match &view {
                None => {
                    inner.card = Card::default();
                    inner.frame = None;
                    inner.waiting = false;
                    // Loaded only for a card on screen: nobody needs it connected otherwise.
                    let load = on_screen
                        && since.elapsed() >= START_DELAY
                        && inner.loaded.is_none_or(|at| at.elapsed() >= RELOAD_EVERY);
                    if load {
                        inner.loaded = Some(Instant::now());
                    }
                    (load, false, false, false)
                }
                Some(_) if off_screen.is_some_and(|at| at.elapsed() >= UNLOAD_AFTER) => {
                    // Long out of sight: give the memory back. The card starts empty when it comes back.
                    inner.off_screen_since = None;
                    inner.card = Card::default();
                    inner.frame = None;
                    inner.waiting = false;
                    inner.asked = None;
                    (false, false, false, true)
                }
                Some(_) => {
                    let every = if inner.card.call.is_some() {
                        IN_CALL
                    } else {
                        IDLE
                    };
                    let waited = inner.asked.map(|at| at.elapsed());
                    let read = waited.is_none_or(|waited| {
                        waited >= if inner.waiting { ANSWER_TIMEOUT } else { every }
                    });
                    if read {
                        inner.asked = Some(Instant::now());
                        inner.waiting = true;
                    }
                    let frame = on_screen
                        && inner.card.stream.is_some()
                        && (!inner.frame_waiting
                            || inner
                                .frame_asked
                                .is_none_or(|at| at.elapsed() >= ANSWER_TIMEOUT));
                    if frame {
                        inner.frame_asked = Some(Instant::now());
                        inner.frame_waiting = true;
                    }
                    (false, read, frame, false)
                }
            }
        };
        if close {
            unload(app);
            publish(app);
            return;
        }
        if load {
            connect(app);
        }
        if let Some(view) = view {
            if read {
                ask(app, &view);
            }
            if frame {
                ask_frame(app, &view);
            }
        }
        publish(app);
    }
}

pub(super) fn start(app: &AppHandle) {
    if !cfg!(windows) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if !app.state::<crate::shutdown::ShutdownService>().blocked() {
                tick(&app);
            }
        }
    });
}

/// What a click on the card does: `open`, `item` (open one unread entry), `mute`, `deafen` or
/// `hangup`.
pub(crate) fn control(app: &AppHandle, action: &str, key: &str) -> Result<(), String> {
    if !enabled(app) || crate::app_lock::is_locked(app) {
        return Err("cancelled".into());
    }
    #[cfg(windows)]
    {
        if action == "open" || (action == "item" && valid_key(key)) {
            // The interface opens the panel as its toolbar button does, so both stay in step.
            // Panels live in the main window, so only its interface is asked.
            error_log::ignored(crate::security::emit_shell_to(
                app,
                crate::state::tab_model::MAIN_WINDOW_ID,
                "web-app-open-request",
                "discord",
            ));
            crate::launch_action::bring_forward(app, crate::state::tab_model::MAIN_WINDOW_ID);
            if action == "open" {
                return Ok(());
            }
        }
        let script = script(action, key)
            .filter(|_| !matches!(action, "read" | "frame"))
            .ok_or("invalid_action")?;
        let view = page(app).ok_or("discord_not_ready")?;
        view.eval(script).map_err(|error| {
            error_log::report(
                Level::Warning,
                "discord-widget",
                "An action of the Discord widget could not reach the page",
                &error.to_string(),
            );
            "discord_not_ready".to_string()
        })?;
        // The next step of the loop reads the new state.
        if let Ok(mut inner) = app.state::<Widgets>().discord.inner.lock() {
            inner.asked = None;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (action, key);
        Err("invalid_action".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(items: &str, call: &str, page: &str, nav: bool) -> String {
        format!(
            r#"{{"page":"{page}","mentions":3,"unread":true,"items":{items},"call":{call},"stream":null,"probes":{{"nav":{nav},"account":true,"call":false}}}}"#
        )
    }

    #[test]
    fn pictures_only_come_from_discords_picture_hosts() {
        assert_eq!(
            picture_address("https://cdn.discordapp.com/avatars/1/abc.webp?size=4096#x").as_deref(),
            Some("https://cdn.discordapp.com/avatars/1/abc.webp?size=64")
        );
        for good in [
            "https://cdn.discordapp.com/embed/avatars/2.png",
            "https://cdn.discordapp.com/guilds/1/users/2/avatars/a.png",
            "https://discord.com/assets/0123abc.png",
        ] {
            assert!(picture_address(good).is_some(), "{good}");
        }
        for bad in [
            "http://cdn.discordapp.com/avatars/1/a.png",
            "https://cdn.discordapp.com.evil.test/avatars/1/a.png",
            "https://cdn.discordapp.com@evil.test/avatars/1/a.png",
            "https://cdn.discordapp.com:8443/avatars/1/a.png",
            "https://cdn.discordapp.com/attachments/1/2/secret.png",
            "https://cdn.discordapp.com/avatars/../attachments/1/a.png",
            "https://discord.com/api/v9/users/@me",
            "https://127.0.0.1/avatars/a.png",
            "data:image/png;base64,AAAA",
        ] {
            assert!(picture_address(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_small_real_images_are_kept() {
        assert!(picture_data(&[0x89, b'P', b'N', b'G', 1])
            .is_some_and(|data| data.starts_with("data:image/png;base64,")));
        assert!(picture_data(b"RIFF0000WEBPVP8 ").is_some());
        assert!(picture_data(b"<svg onload=alert(1)>").is_none());
        let mut huge = vec![0xff, 0xd8, 0xff];
        huge.resize(MAX_PICTURE as usize + 1, 0);
        assert!(picture_data(&huge).is_none());
    }

    #[test]
    fn a_screen_picture_must_be_a_bounded_jpeg() {
        let good = r#"{"image":"data:image/jpeg;base64,/9j/AA=="}"#;
        assert!(parse_frame(good).unwrap().is_some());
        assert_eq!(parse_frame(r#"{"image":null}"#), Some(None));
        for bad in [
            r#"{"image":"data:image/svg+xml;base64,AAAA"}"#,
            r#"{"image":"https://example.com/a.jpg"}"#,
            r#"{"image":"data:image/jpeg;base64,\"><img>"}"#,
        ] {
            assert_eq!(parse_frame(bad), Some(None), "{bad}");
        }
        assert!(parse_frame(r#"{"image":null,"x":1}"#).is_none());
        let long = format!(r#"{{"image":"{FRAME_PREFIX}{}"}}"#, "A".repeat(MAX_FRAME));
        assert!(parse_frame(&long).is_none());
    }

    #[test]
    fn a_reading_cannot_supply_the_screen_picture() {
        let stream = |body: &str| reply("[]", "null", "app", true).replace("\"stream\":null", body);
        let (card, _, _) = parse(&stream(r#""stream":{"name":"Ana"}"#)).unwrap();
        assert_eq!(card.stream.unwrap().image, None);
        assert!(parse(&stream(r#""stream":{"name":"Ana","image":"x"}"#)).is_none());
    }

    #[test]
    fn a_reading_is_bounded_and_cleaned() {
        let long = "a".repeat(500);
        let items: Vec<String> = (0..9)
            .map(|n| format!(r#"{{"key":"guildsnav___{n}","name":"{long}","count":123456}}"#))
            .collect();
        let people: Vec<String> = (0..20)
            .map(|n| {
                format!(
                    r#"{{"name":"p{n}\u0007","speaking":true,"avatar":"https://evil.test/{n}"}}"#
                )
            })
            .collect();
        let call = format!(
            r#"{{"channel":"Geral","place":"{long}","muted":true,"deafened":null,"participants":[{}]}}"#,
            people.join(",")
        );
        let (card, _, lost) = parse(&reply(
            &format!("[{}]", items.join(",")),
            &call,
            "app",
            true,
        ))
        .unwrap();
        assert!(!lost);
        assert_eq!(card.status, Status::Ready);
        assert_eq!(card.items.len(), MAX_ITEMS);
        assert_eq!(card.items[0].count, MAX_COUNT);
        assert_eq!(card.items[0].name.len(), MAX_TEXT);
        let call = card.call.unwrap();
        assert_eq!(call.participants.len(), MAX_PEOPLE);
        assert_eq!(call.participants[0].name, "p0", "control characters go");
        assert_eq!(call.participants[0].avatar, None, "foreign addresses go");
        assert_eq!(call.place.len(), MAX_TEXT);
    }

    #[test]
    fn anything_unexpected_is_refused() {
        let good = reply("[]", "null", "app", true);
        assert!(parse(&good).is_some());
        for bad in [
            "null".to_string(),
            "{}".to_string(),
            good.replace("\"unread\":true", "\"unread\":true,\"token\":\"x\""),
            good.replace("\"page\":\"app\"", "\"page\":\"other\""),
            good.replace("\"mentions\":3", "\"mentions\":-1"),
            format!("{good}{}", " ".repeat(MAX_REPLY)),
        ] {
            assert!(parse(&bad).is_none(), "{}", &bad[..bad.len().min(80)]);
        }
    }

    #[test]
    fn entries_with_a_key_that_is_not_a_discord_id_are_dropped() {
        let items = r#"[{"key":"guildsnav___home","name":"a","count":1},{"key":"guildsnav___1\"]","name":"b","count":1},{"key":"guildsnav___42","name":"c","count":1},{"key":"guildsnav___43","name":"d","count":0}]"#;
        let (card, _, _) = parse(&reply(items, "null", "app", true)).unwrap();
        assert_eq!(card.items.len(), 1);
        assert_eq!(card.items[0].name, "c");
    }

    #[test]
    fn a_signed_in_page_without_the_server_list_is_noticed() {
        assert!(parse(&reply("[]", "null", "app", false)).unwrap().2);
        let (card, _, lost) = parse(&reply("[]", "null", "signed_out", false)).unwrap();
        assert!(!lost);
        assert_eq!(card.status, Status::SignedOut);
    }

    #[test]
    fn only_the_actions_of_the_widget_become_scripts() {
        for action in ["read", "frame", "mute", "deafen", "hangup"] {
            assert!(script(action, "").is_some());
            assert!(script(action, "guildsnav___1").is_none());
        }
        assert!(script("item", "guildsnav___123456789012345678").is_some());
        for (action, key) in [
            ("item", ""),
            ("item", "guildsnav___1\");alert(1);//"),
            ("item", "channels___1"),
            ("eval", ""),
            ("send", ""),
        ] {
            assert!(script(action, key).is_none(), "{action} {key}");
        }
    }
}
