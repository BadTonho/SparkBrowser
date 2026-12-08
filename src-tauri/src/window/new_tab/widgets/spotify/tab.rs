//! Reads and controls an open `open.spotify.com` tab inside Spark.
//!
//! Uses the page's authenticated media controller (`controller.js`), so no Spotify
//! Developer account, Client ID, OAuth flow, or Premium subscription is required.
use super::api::{self, Playback};
use crate::state::browser_state::BrowserState;
use serde_json::json;
use tauri::{AppHandle, Manager};

pub(super) struct TabPlayback {
    pub tab_id: String,
    pub playback: Playback,
}

/// Returns whether `raw` is a page on `https://open.spotify.com`.
pub(super) fn is_spotify_url(raw: &str) -> bool {
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str() == Some("open.spotify.com")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

/// Returns the best open Spotify tab (playing > active > most recently active).
pub(super) fn candidate_tab(app: &AppHandle) -> Option<String> {
    app.state::<BrowserState>()
        .snapshot_tabs()
        .into_iter()
        .filter(|t| !t.is_ephemeral && !t.is_hibernated && is_spotify_url(&t.url))
        .max_by_key(|t| (t.activity.playing_media, t.is_active, t.last_active_epoch))
        .map(|t| t.id)
}

/// Queries the active `open.spotify.com` tab for its current playback state.
#[cfg(any(windows, target_os = "linux"))]
pub(super) async fn read(app: &AppHandle, previous: Option<&Playback>) -> Option<TabPlayback> {
    let tab_id = candidate_tab(app)?;
    let (token, contexts) = crate::media::protocol::contexts(app, &tab_id).await.ok()?;
    for context in contexts {
        let value = match crate::media::protocol::evaluate(
            app,
            &tab_id,
            &token,
            &context,
            json!({ "kind": "spotify_state" }),
            false,
        )
        .await
        {
            Ok(v) => v,
            Err(_) => continue,
        };
        if value["ok"].as_bool() != Some(true) {
            continue;
        }
        let title = value["title"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        if title.is_empty() {
            continue;
        }
        let artist = value["artist"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let artwork_url = value["artwork"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let image = if previous.is_some_and(|p| p.title == title && p.artist == artist) {
            previous.and_then(|p| p.image.clone())
        } else if let Some(url) = artwork_url.clone() {
            tauri::async_runtime::spawn_blocking(move || api::artwork(&url))
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        let playback = Playback {
            title,
            artist,
            device: "Spark".into(),
            image,
            playing: value["playing"].as_bool() == Some(true),
            progress: value["progress"].as_u64().unwrap_or(0),
            duration: value["duration"].as_u64().unwrap_or(0),
            can_play: value["can_play"].as_bool() == Some(true),
            can_pause: value["can_pause"].as_bool() == Some(true),
            can_next: value["can_next"].as_bool() == Some(true),
            can_previous: value["can_previous"].as_bool() == Some(true),
        };
        return Some(TabPlayback { tab_id, playback });
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) async fn read(_: &AppHandle, _: Option<&Playback>) -> Option<TabPlayback> {
    None
}

/// Sends a playback control command (`spotify_play`, `spotify_pause`, `spotify_next`, `spotify_previous`)
/// to an open `open.spotify.com` tab.
#[cfg(any(windows, target_os = "linux"))]
pub(super) async fn control(app: &AppHandle, tab_id: &str, operation: &str) -> Result<(), String> {
    let (token, contexts) = crate::media::protocol::contexts(app, tab_id).await?;
    for context in contexts {
        if let Ok(value) = crate::media::protocol::evaluate(
            app,
            tab_id,
            &token,
            &context,
            json!({ "kind": "spotify_control", "operation": operation }),
            true,
        )
        .await
        {
            if value["ok"].as_bool() == Some(true) {
                return Ok(());
            }
        }
    }
    Err("spotify_no_device".into())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) async fn control(_: &AppHandle, _: &str, _: &str) -> Result<(), String> {
    Err("spotify_no_device".into())
}

#[cfg(test)]
mod tests {
    use super::is_spotify_url;

    #[test]
    fn recognizes_only_https_open_spotify_pages() {
        assert!(is_spotify_url("https://open.spotify.com/"));
        assert!(is_spotify_url("https://open.spotify.com/track/123"));
        assert!(!is_spotify_url("http://open.spotify.com/"));
        assert!(!is_spotify_url("https://open.spotify.com.evil.test/"));
        assert!(!is_spotify_url("https://developer.spotify.com/dashboard"));
    }
}
