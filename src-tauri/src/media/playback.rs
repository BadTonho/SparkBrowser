//! Pausing and resuming the media of one tab: the new tab's background music when it comes from a page.
//!
//! The page's media controller (`controller.js`) remembers what it paused, so resuming only starts
//! again what Spark stopped; with nothing remembered it starts the page's first player.
use serde_json::json;
use tauri::AppHandle;

/// Plays (`true`) or pauses the tab's media in every frame. Returns whether any frame changed.
#[cfg(any(windows, target_os = "linux"))]
pub async fn set_playing(app: &AppHandle, id: &str, play: bool) -> Result<bool, String> {
    let (token, contexts) = super::protocol::contexts(app, id).await?;
    let mut changed = false;
    let mut answered = false;
    let mut first_failure: Option<String> = None;
    for context in contexts {
        // Starting a player needs a user gesture under autoplay rules: the user asked for this music.
        match super::protocol::evaluate(
            app,
            id,
            &token,
            &context,
            json!({"kind":"playback","play":play}),
            true,
        )
        .await
        {
            Ok(value) => {
                answered = true;
                changed |= value["changed"].as_bool() == Some(true);
            }
            Err(e) if e == "media.unavailable" || e == "media.stale" => {}
            Err(e) => {
                crate::error_log::warn(&format!(
                    "Background music (media::playback::set_playing): frame {context} of tab {id} did not {}: {e}",
                    if play { "play" } else { "pause" }
                ));
                first_failure.get_or_insert(e);
            }
        }
    }
    if !answered {
        return Err(first_failure.unwrap_or_else(|| "media.unavailable".into()));
    }
    Ok(changed)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn set_playing(_: &AppHandle, _: &str, _: bool) -> Result<bool, String> {
    Err("media.unavailable".into())
}
