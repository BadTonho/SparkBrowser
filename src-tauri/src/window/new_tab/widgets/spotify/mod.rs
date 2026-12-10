//! Automatic Spotify widget per normal profile: reads an open `open.spotify.com` tab
//! inside Spark or the Spotify desktop app via OS media controls (SMTC / MPRIS).
mod api;
mod platform;
mod system;
mod tab;
#[cfg(test)]
mod tests;
use super::{broadcast, now, oauth, BrowserState, Settings, Widgets};
use crate::database::new_tab_repo;
use crate::sync::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{AppHandle, Manager};

const SCOPE: &str = "user-read-playback-state user-modify-playback-state";
#[derive(Clone, Serialize, Deserialize)]
struct Credential {
    client_id: String,
    refresh: String,
}
#[derive(Clone, Default, Serialize)]
pub struct View {
    connected: bool,
    connecting: bool,
    busy: bool,
    error: Option<String>,
    data: Option<api::Playback>,
}
#[derive(Clone, PartialEq, Eq)]
enum ActiveSource {
    Tab(String),
    Desktop,
    Api,
}
#[derive(Default)]
struct Runtime {
    settings: Settings,
    view: View,
    active_source: Option<ActiveSource>,
    credential: Option<Credential>,
    access: Option<oauth::Access>,
    connection: Option<(String, Arc<AtomicBool>)>,
    epoch: u64,
    due: u64,
    retry_until: u64,
    fixture: Option<String>,
    isolated: bool,
}
#[derive(Default)]
pub struct Service {
    runtime: Mutex<Runtime>,
}
pub(super) fn private(app: &AppHandle) -> bool {
    app.try_state::<crate::private_session::PrivateRole>()
        .is_some_and(|r| r.is_private())
}
fn blocked(app: &AppHandle, value: Option<bool>) -> Result<bool, String> {
    let browser = app.state::<BrowserState>();
    let db = browser
        .infrastructure()
        .db()
        .lock()
        .map_err(|_| "settings_unavailable")?;
    let db = db.as_ref().ok_or("settings_unavailable")?;
    if let Some(value) = value {
        new_tab_repo::set_spotify_disconnected(db, value)?;
    }
    new_tab_repo::spotify_disconnected(db)
}
fn endpoints(fixture: &Option<String>) -> super::Endpoints {
    let mut e = super::Endpoints {
        authorize: "https://accounts.spotify.com/authorize".into(),
        token: "https://accounts.spotify.com/api/token".into(),
        ..Default::default()
    };
    if let Some(base) = fixture {
        e.authorize = format!("{base}/spotify/oauth");
        e.token = format!("{base}/spotify/token");
        e.fixture = Some(format!("{base}/spotify"));
    }
    e
}
fn api_endpoint(fixture: &Option<String>) -> String {
    fixture
        .as_ref()
        .map(|b| format!("{b}/spotify/v1"))
        .unwrap_or_else(|| "https://api.spotify.com/v1".into())
}
pub fn initialize(app: &AppHandle, settings: &Settings, fixture: Option<String>) {
    if private(app) {
        return;
    }
    let service = app.state::<Widgets>();
    let isolated = app.config().identifier == "org.spark.browser.native-tests";
    let restore = !isolated
        && !blocked(app, None).unwrap_or_else(|e| {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "new-tab",
                "Spotify widget could not read whether the account was disconnected; it stays signed out",
                &e,
            );
            true
        });
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    s.settings = settings.clone();
    s.fixture = fixture;
    s.isolated = isolated;
    let epoch = s.epoch;
    drop(s);
    if restore {
        let app = app.clone();
        std::thread::spawn(move || {
            let result = platform::read(&app);
            let service = app.state::<Widgets>();
            let mut s = crate::error_log::lock(&service.spotify.runtime);
            if s.epoch != epoch {
                return;
            }
            match result {
                Ok(Some(raw)) => {
                    if let Ok(c) = serde_json::from_str::<Credential>(&raw) {
                        if c.client_id == s.settings.spotify_client_id && !c.refresh.is_empty() {
                            s.credential = Some(c);
                            s.view.connected = true;
                        }
                    }
                }
                Err(e) => s.view.error = Some(e),
                _ => {}
            }
            drop(s);
            broadcast(&app);
        });
    }
}
pub fn snapshot(app: &AppHandle) -> View {
    if private(app) {
        return View::default();
    }
    let service = app.state::<Widgets>();
    let s = crate::error_log::lock(&service.spotify.runtime);
    if s.settings.spotify_enabled {
        s.view.clone()
    } else {
        View {
            connected: s.view.connected,
            ..Default::default()
        }
    }
}
fn cancel(s: &mut Runtime) {
    s.epoch += 1;
    if let Some((_, flag)) = s.connection.take() {
        flag.store(true, Ordering::SeqCst);
    }
    s.view.connecting = false;
    s.view.busy = false;
}
pub fn revoke(app: &AppHandle, owner: &str) {
    let service = app.state::<Widgets>();
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    if s.connection
        .as_ref()
        .is_some_and(|(label, _)| label == owner)
    {
        cancel(&mut s);
    }
}
pub fn configure(app: &AppHandle, settings: &Settings) {
    let service = app.state::<Widgets>();
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    if s.settings.spotify_client_id != settings.spotify_client_id {
        cancel(&mut s);
        s.credential = None;
        s.access = None;
        s.view = View::default();
        // Written under this lock, like `connect` and `disconnect`, so a connection finishing at the
        // same time cannot overwrite the tombstone. Lock order is always Spotify, then database.
        if let Err(e) = blocked(app, Some(true)) {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "new-tab",
                "Spotify widget could not save that the account was disconnected",
                &e,
            );
            s.view.error = Some(e);
        }
    } else if s.settings.spotify_enabled != settings.spotify_enabled
        || s.settings.spotify_sidebar != settings.spotify_sidebar
    {
        cancel(&mut s);
        if !settings.spotify_enabled && !settings.spotify_sidebar {
            s.view.data = None;
            s.active_source = None;
        }
        s.view.error = None;
    }
    s.settings = settings.clone();
    s.due = 0;
    drop(s);
    super::emit_now_playing(app);
}
fn save(app: &AppHandle, s: &Runtime, c: &Credential) -> Result<(), String> {
    if s.isolated {
        return Ok(());
    }
    platform::write(
        app,
        &serde_json::to_string(c).map_err(|_| "secure_storage")?,
    )
}
pub async fn connect(app: &AppHandle, owner: String) -> Result<(), String> {
    if private(app) {
        return Err("cancelled".into());
    }
    let service = app.state::<Widgets>();
    let (epoch, client_id, fixture, flag) = {
        let mut s = crate::error_log::lock(&service.spotify.runtime);
        if !s.settings.spotify_enabled
            || s.view.busy
            || s.view.connecting
            || (s.isolated && s.fixture.is_none())
        {
            return Err("cancelled".into());
        }
        if s.settings.spotify_client_id.is_empty() {
            return Err("spotify_configure".into());
        }
        if now() < s.retry_until {
            return Err("rate_limited".into());
        }
        cancel(&mut s);
        s.view.connecting = true;
        s.view.error = None;
        let flag = Arc::new(AtomicBool::new(false));
        s.connection = Some((owner, flag.clone()));
        (
            s.epoch,
            s.settings.spotify_client_id.clone(),
            s.fixture.clone(),
            flag,
        )
    };
    broadcast(app);
    let worker_id = client_id.clone();
    let worker_flag = flag.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        oauth::connect_scoped(
            &oauth::Config {
                client_id: worker_id,
                client_secret: String::new(),
            },
            &endpoints(&fixture),
            worker_flag,
            SCOPE,
            platform::open,
        )
    })
    .await
    .map_err(|_| "oauth_error".to_owned())
    .and_then(|r| r);
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    if s.epoch != epoch || flag.load(Ordering::SeqCst) {
        return Err("cancelled".into());
    }
    s.view.connecting = false;
    s.connection = None;
    let result = result.and_then(|grant| {
        let c = Credential {
            client_id,
            refresh: grant.refresh.ok_or("reconnect")?,
        };
        save(app, &s, &c)?;
        blocked(app, Some(false))?;
        s.credential = Some(c);
        s.access = Some(grant.access);
        s.view.connected = true;
        s.due = 0;
        Ok(())
    });
    let result = result.map_err(api::Failure::from);
    if let Err(e) = &result {
        s.view.error = Some(e.code.clone());
        if e.code == "rate_limited" {
            s.retry_until = now().saturating_add(e.retry);
        }
    }
    drop(s);
    broadcast(app);
    schedule(app, None);
    result.map_err(|e| e.code)
}
pub fn disconnect(app: &AppHandle) -> Result<(), String> {
    if private(app) {
        return Err("cancelled".into());
    }
    let service = app.state::<Widgets>();
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    cancel(&mut s);
    s.credential = None;
    s.access = None;
    s.view = View::default();
    // Persist the tombstone first: a failed deletion must never restore the account.
    let blocked = blocked(app, Some(true));
    let deleted = if s.isolated {
        Ok(())
    } else {
        platform::delete(app)
    };
    let result = blocked.and(deleted);
    if let Err(e) = &result {
        s.view.error = Some(e.clone());
    }
    drop(s);
    broadcast(app);
    result.map(|_| ())
}
pub(super) fn sidebar_snapshot(app: &AppHandle) -> Option<super::NowPlaying> {
    if private(app) {
        return None;
    }
    let service = app.state::<Widgets>();
    let s = crate::error_log::lock(&service.spotify.runtime);
    if !s.settings.spotify_sidebar {
        return None;
    }
    let p = s.view.data.as_ref()?;
    let tab_id = match s.active_source.as_ref() {
        Some(ActiveSource::Tab(id)) => id.clone(),
        _ => String::new(),
    };
    Some(super::NowPlaying {
        tab_id,
        source: "spotify",
        video_id: String::new(),
        title: p.title.clone(),
        artist: (!p.artist.is_empty()).then(|| p.artist.clone()),
        playing: p.playing,
        position: if p.duration > 0 {
            Some((p.progress / 1000) as f64)
        } else {
            None
        },
        duration: if p.duration > 0 {
            Some((p.duration / 1000) as f64)
        } else {
            None
        },
        image: p.image.clone(),
    })
}

pub(super) async fn sidebar_control(app: &AppHandle, operation: &str) -> Result<(), String> {
    if private(app) {
        return Err("cancelled".into());
    }
    if operation == "open" {
        if let Some(tab_id) = open_tab_id(app) {
            let state = app.state::<BrowserState>();
            crate::state::session_ops::tabs::switch_tab(app.clone(), state, tab_id)
                .await
                .map(|_| ())?;
            return Ok(());
        }
        crate::state::session_ops::tabs::open_tab_in_active_window(
            app,
            "https://open.spotify.com/".into(),
        )
        .await?;
        return Ok(());
    }
    let playing = sidebar_snapshot(app).ok_or("spotify_no_device")?.playing;
    let op = match operation {
        "toggle" => {
            if playing {
                "spotify_pause"
            } else {
                "spotify_play"
            }
        }
        "next" => "spotify_next",
        "previous" => "spotify_previous",
        _ => return Err("invalid_action".into()),
    };
    schedule(app, Some(op));
    Ok(())
}

pub(super) fn tick(app: &AppHandle) {
    if private(app) {
        return;
    }
    let sidebar = crate::error_log::lock(&app.state::<Widgets>().spotify.runtime)
        .settings
        .spotify_sidebar;
    if sidebar {
        schedule(app, None);
    }
}

pub(super) fn open_tab_id(app: &AppHandle) -> Option<String> {
    if private(app) {
        return None;
    }
    tab::candidate_tab(app)
}

pub fn schedule(app: &AppHandle, action: Option<&str>) {
    if private(app) {
        return;
    }
    let service = app.state::<Widgets>();
    // `visible` waits for the interface thread, which may itself be waiting for this lock (a reply to
    // the new tab page reads the Spotify state): ask it with the lock released.
    let (enabled, sidebar) = {
        let s = crate::error_log::lock(&service.spotify.runtime);
        (s.settings.spotify_enabled, s.settings.spotify_sidebar)
    };
    let active_anywhere = sidebar || (enabled && super::visible(app));
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    if !active_anywhere
        || s.view.busy
        || s.view.connecting
        || now() < s.retry_until
        || (action.is_none() && now() < s.due)
    {
        return;
    }
    if let Some(action) = action {
        let allowed = s.view.data.as_ref().is_some_and(|p| match action {
            "spotify_play" => p.can_play,
            "spotify_pause" => p.can_pause,
            "spotify_next" => p.can_next,
            "spotify_previous" => p.can_previous,
            _ => false,
        });
        if !allowed {
            return;
        }
    }
    let use_api_only = s.isolated && s.fixture.is_some();
    if use_api_only && (s.credential.is_none() || s.view.error.as_deref() == Some("reconnect")) {
        return;
    }
    s.view.busy = true;
    let (epoch, credential, access, fixture, previous, active_source) = (
        s.epoch,
        s.credential.clone(),
        s.access.clone(),
        s.fixture.clone(),
        s.view.data.clone(),
        s.active_source.clone(),
    );
    let action_owned = action.map(str::to_owned);
    let app = app.clone();
    drop(s);
    if action_owned.is_some() {
        broadcast(&app);
    }
    tauri::async_runtime::spawn(async move {
        let mut updated_access = access.clone();
        let mut updated_credential = credential.clone();
        let mut next_source: Option<ActiveSource> = None;

        let result: Result<Option<api::Playback>, api::Failure> = async {
            if let Some(op) = action_owned.as_deref() {
                match active_source.as_ref() {
                    Some(ActiveSource::Tab(tab_id)) => {
                        tab::control(&app, tab_id, op).await?;
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    }
                    Some(ActiveSource::Desktop) => {
                        let op_owned = op.to_owned();
                        tauri::async_runtime::spawn_blocking(move || system::control(&op_owned))
                            .await
                            .map_err(|_| api::Failure::from("spotify_no_device".to_owned()))??;
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    }
                    Some(ActiveSource::Api) | None => {
                        if let Some(mut cred) = updated_credential.clone() {
                            let app_for_api = app.clone();
                            let op_owned = op.to_owned();
                            let fixture_owned = fixture.clone();
                            let prev_owned = previous.clone();
                            let acc_in = updated_access.clone();
                            let (acc, data) = tauri::async_runtime::spawn_blocking(move || {
                                let acc = ensure_api_access(
                                    &app_for_api,
                                    epoch,
                                    &mut cred,
                                    acc_in,
                                    &fixture_owned,
                                )?;
                                let endpoint = api_endpoint(&fixture_owned);
                                api::control(&endpoint, &acc.token, &op_owned)?;
                                let data =
                                    api::playback(&endpoint, &acc.token, prev_owned.as_ref())?;
                                Ok::<_, api::Failure>((acc, (cred, data)))
                            })
                            .await
                            .map_err(|_| api::Failure::from("network_error".to_owned()))??;
                            updated_access = Some(acc);
                            updated_credential = Some(data.0);
                            next_source = Some(ActiveSource::Api);
                            return Ok(data.1);
                        }
                        return Err(api::Failure::from("spotify_no_device".to_owned()));
                    }
                }
            }

            // Automatic detection: browser tab (open.spotify.com) + desktop app (SMTC / MPRIS).
            if !use_api_only {
                let tab_hit = tab::read(&app, previous.as_ref()).await;
                let prev_for_sys = previous.clone();
                let desktop_hit = tauri::async_runtime::spawn_blocking(move || {
                    system::read(prev_for_sys.as_ref())
                })
                .await
                .ok()
                .flatten();
                let chosen = match (tab_hit, desktop_hit) {
                    (Some(t), Some(d)) => {
                        if t.playback.playing || !d.playing {
                            Some((ActiveSource::Tab(t.tab_id), t.playback))
                        } else {
                            Some((ActiveSource::Desktop, d))
                        }
                    }
                    (Some(t), None) => Some((ActiveSource::Tab(t.tab_id), t.playback)),
                    (None, Some(d)) => Some((ActiveSource::Desktop, d)),
                    (None, None) => None,
                };
                if let Some((source, playback)) = chosen {
                    next_source = Some(source);
                    return Ok(Some(playback));
                }
            }

            // Optional fallback: legacy OAuth credential or isolated API test fixture.
            if let Some(mut cred) = updated_credential.clone() {
                let app_for_api = app.clone();
                let fixture_owned = fixture.clone();
                let prev_owned = previous.clone();
                let acc_in = updated_access.clone();
                let (acc, (cred_out, data)) = tauri::async_runtime::spawn_blocking(move || {
                    let acc =
                        ensure_api_access(&app_for_api, epoch, &mut cred, acc_in, &fixture_owned)?;
                    let endpoint = api_endpoint(&fixture_owned);
                    let data = api::playback(&endpoint, &acc.token, prev_owned.as_ref())?;
                    Ok::<_, api::Failure>((acc, (cred, data)))
                })
                .await
                .map_err(|_| api::Failure::from("network_error".to_owned()))??;
                updated_access = Some(acc);
                updated_credential = Some(cred_out);
                next_source = data.as_ref().map(|_| ActiveSource::Api);
                return Ok(data);
            }

            Ok(None)
        }
        .await;

        let service = app.state::<Widgets>();
        let mut s = crate::error_log::lock(&service.spotify.runtime);
        if s.epoch != epoch {
            return;
        }
        s.view.busy = false;
        let prev_json = serde_json::to_string(&s.view).unwrap_or_default();
        match result {
            Ok(data) => {
                if let Some(acc) = updated_access {
                    s.access = Some(acc);
                }
                if let Some(cred) = updated_credential {
                    s.credential = Some(cred);
                }
                s.active_source = next_source;
                s.view.data = data;
                s.view.error = None;
                s.due = now().saturating_add(3);
                s.retry_until = 0;
            }
            Err(e) => {
                if e.code == "reconnect" {
                    s.access = None;
                    s.view.data = None;
                }
                s.view.error = Some(e.code);
                s.retry_until = now().saturating_add(e.retry);
                s.due = s.retry_until;
            }
        }
        let changed = action_owned.is_some()
            || serde_json::to_string(&s.view).unwrap_or_default() != prev_json;
        drop(s);
        if changed {
            super::emit_now_playing(&app);
            broadcast(&app);
        }
    });
}

fn ensure_api_access(
    app: &AppHandle,
    epoch: u64,
    credential: &mut Credential,
    access: Option<oauth::Access>,
    fixture: &Option<String>,
) -> Result<oauth::Access, api::Failure> {
    let access = match access.filter(|a| a.expires > now()) {
        Some(a) => a,
        None => {
            let grant = oauth::grant(
                &endpoints(fixture).token,
                SCOPE,
                &[
                    ("client_id", &credential.client_id),
                    ("refresh_token", &credential.refresh),
                    ("grant_type", "refresh_token"),
                ],
            )?;
            if let Some(refresh) = grant.refresh {
                credential.refresh = refresh;
            }
            grant.access
        }
    };
    let service = app.state::<Widgets>();
    let mut s = crate::error_log::lock(&service.spotify.runtime);
    if s.epoch != epoch {
        return Err("cancelled".to_owned().into());
    }
    if s.credential
        .as_ref()
        .is_none_or(|old| old.refresh != credential.refresh)
    {
        save(app, &s, credential)?;
    }
    s.credential = Some(credential.clone());
    s.access = Some(access.clone());
    Ok(access)
}
