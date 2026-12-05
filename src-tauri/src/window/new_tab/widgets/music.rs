//! The new tab's background music when it comes from a page in a tab: opening the page in the
//! background, listing tabs to choose from, and pausing it while no new tab is showing.
use super::*;
use crate::database::new_tab_repo::{Music, MUSIC_LINK_MAX};
use std::time::Duration;

/// Whether a watcher already follows the new tab's visibility.
static WATCHING: AtomicBool = AtomicBool::new(false);

fn music(app: &AppHandle) -> Music {
    crate::error_log::lock(&app.state::<Widgets>().runtime)
        .settings
        .audio_background
        .music
        .clone()
}

pub(super) fn parse_link(raw: &str) -> Result<tauri::Url, String> {
    let url = tauri::Url::parse(raw.trim()).map_err(|_| "invalid_link")?;
    if raw.len() > MUSIC_LINK_MAX || !matches!(url.scheme(), "http" | "https") {
        return Err("invalid_link".into());
    }
    Ok(url)
}

/// Open web pages the user can pick as the music: not the new tab itself nor Spark's own pages.
pub(super) fn tabs(app: &AppHandle) -> serde_json::Value {
    let media = app.state::<crate::media::MediaService>();
    let items: Vec<_> = app
        .state::<BrowserState>()
        .snapshot_tabs()
        .into_iter()
        .filter(|t| !t.is_ephemeral && parse_link(&t.url).is_ok())
        .take(200)
        .map(|t| {
            let audible = media.tab(&t.id).audible;
            serde_json::json!({
                "id": t.id,
                "title": t.title.chars().take(160).collect::<String>(),
                "url": t.url,
                "audible": audible || t.activity.playing_media,
            })
        })
        .collect();
    serde_json::json!({ "music_tabs": items })
}

fn exists(app: &AppHandle, id: &str) -> Option<TabInfoLite> {
    app.state::<BrowserState>()
        .snapshot_tabs()
        .into_iter()
        .find(|t| t.id == id)
        .map(|t| TabInfoLite {
            hibernated: t.is_hibernated,
        })
}
struct TabInfoLite {
    hibernated: bool,
}

/// Wakes a sleeping tab and waits (bounded) for its page.
async fn awake(app: &AppHandle, id: &str) -> Result<(), String> {
    if exists(app, id).ok_or("music_tab_gone")?.hibernated {
        crate::state::session_ops::tabs::wake_tab(app, id).await?;
        super::youtube::wait_for_load(app, id).await;
    }
    Ok(())
}

/// Starts the tab's music, waiting (bounded) for a player to appear on a page still loading.
async fn start(app: &AppHandle, id: &str) -> Result<(), String> {
    awake(app, id).await?;
    let media = app.state::<crate::media::MediaService>();
    let mut last = None;
    for _ in 0..16 {
        if media.tab(id).audible {
            return Ok(());
        }
        match crate::media::playback::set_playing(app, id, true).await {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(e) => last = Some(e),
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let error = last.unwrap_or_else(|| "music_not_playing".into());
    crate::error_log::warn(&format!(
        "Background music (new_tab::widgets::music::start): the page in tab {id} did not start playing: {error}"
    ));
    Err("music_not_playing".into())
}

/// Opens the pasted link in a background tab and starts it.
pub(super) async fn open(
    app: &AppHandle,
    source_tab: &str,
    raw: &str,
) -> Result<serde_json::Value, String> {
    let url = parse_link(raw)?;
    let id = crate::state::session_ops::tabs::open_background_tab(app, source_tab, &url)
        .await
        .inspect_err(|e| {
            crate::error_log::warn(&format!(
                "Background music (new_tab::widgets::music::open): the link could not be opened in a tab: {e}"
            ))
        })?;
    super::youtube::wait_for_load(app, &id).await;
    let started = start(app, &id).await;
    watch(app);
    Ok(serde_json::json!({
        "music_tab": { "id": id, "url": url.as_str() },
        "music_started": started.is_ok(),
    }))
}

/// Plays or pauses the chosen page. A closed tab is opened again from the saved link when playing.
pub(super) async fn control(
    app: &AppHandle,
    source_tab: &str,
    play: bool,
) -> Result<serde_json::Value, String> {
    let music = music(app);
    if music.source != "tab" {
        return Err("cancelled".into());
    }
    let tab = music.tab_id.clone().filter(|id| exists(app, id).is_some());
    let Some(tab) = tab else {
        if !play {
            return Ok(serde_json::json!({}));
        }
        let link = music.link.ok_or("music_tab_gone")?;
        return open(app, source_tab, &link).await;
    };
    if play {
        start(app, &tab).await?;
        watch(app);
    } else {
        crate::media::playback::set_playing(app, &tab, false).await?;
    }
    Ok(serde_json::json!({}))
}

/// A new tab is on screen in a shown, not minimized window.
fn new_tab_showing(app: &AppHandle) -> bool {
    let showing = app
        .state::<BrowserState>()
        .snapshot_tabs()
        .iter()
        .any(|t| t.is_visible && super::super::is_new_tab(&t.url));
    // Window getters wait for the interface thread: no lock is held here.
    showing
        && app.windows().into_iter().any(|(label, w)| {
            crate::state::tab_model::is_window_label(&label)
                && w.is_visible().unwrap_or(false)
                && !w.is_minimized().unwrap_or(true)
        })
}

/// With "Only on the new tab", plays the page while a new tab shows and pauses it otherwise. Ends
/// when the music no longer comes from a tab, plays continuously, or its tab is closed.
pub(super) fn watch(app: &AppHandle) {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last: Option<bool> = None;
        loop {
            tokio::time::sleep(Duration::from_millis(750)).await;
            let music = music(&app);
            if music.playback != "new_tab" {
                break;
            }
            let Some(tab) = music.followed_tab().map(str::to_owned) else {
                break;
            };
            if exists(&app, &tab).is_none() {
                break;
            }
            if app.state::<crate::shutdown::ShutdownService>().blocked() {
                continue;
            }
            let showing = new_tab_showing(&app);
            if last == Some(showing) {
                continue;
            }
            let result = if showing {
                start(&app, &tab).await
            } else {
                crate::media::playback::set_playing(&app, &tab, false)
                    .await
                    .map(drop)
            };
            match result {
                Ok(()) => last = Some(showing),
                // A page still loading has no player yet: try again on the next round.
                Err(e) if e == "media.unavailable" || e == "media.stale" => {}
                // `start` already logged why.
                Err(e) if e == "music_not_playing" => last = Some(showing),
                Err(e) => {
                    crate::error_log::warn(&format!(
                        "Background music (new_tab::widgets::music::watch): could not {} tab {tab}: {e}",
                        if showing { "play" } else { "pause" }
                    ));
                    last = Some(showing);
                }
            }
        }
        WATCHING.store(false, Ordering::SeqCst);
    });
}
