//! What the taskbar menu shows. Only data: nothing here talks to the operating system.
use crate::database::{
    app_lock_repo, closed_tabs_repo,
    history_repo::{self, HistoryRetention},
    preferences_repo, site_icons_repo,
};
use crate::launch_action::{self, OPEN_URL_FLAG};
use crate::state::browser_state::BrowserState;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use tauri::{AppHandle, Manager};

pub const MAX_VISITED: usize = 5;
pub const MAX_CLOSED: usize = 3;
/// More than is shown, so entries the person removed from the menu leave others in their place.
const POOL: usize = 20;
const VISITED_DAYS: u32 = 90;
/// Windows cuts longer shortcut arguments.
const MAX_ARGUMENTS: usize = 1000;
const MAX_TITLE: usize = 100;
const MAX_REMOVED: usize = 100;
/// Taskbar shortcuts name the profile, so they never stop at the profile picker.
const PROFILE_ARGUMENTS: &str = "--profile default";

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub title: String,
    pub url: String,
    /// The cached site icon, as PNG.
    pub icon: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub portuguese: bool,
    pub visited: Vec<Site>,
    pub closed: Vec<Site>,
}

#[derive(Debug, PartialEq)]
pub struct Labels {
    pub visited: &'static str,
    pub closed: &'static str,
    pub new_window: &'static str,
    pub new_private_window: &'static str,
}

pub fn labels(portuguese: bool) -> Labels {
    if portuguese {
        Labels {
            visited: "Mais visitados",
            closed: "Fechadas recentemente",
            new_window: "Nova janela",
            new_private_window: "Nova janela privada",
        }
    } else {
        Labels {
            visited: "Most visited",
            closed: "Recently closed",
            new_window: "New window",
            new_private_window: "New private window",
        }
    }
}

pub fn task_arguments(flag: &str) -> String {
    format!("{PROFILE_ARGUMENTS} {flag}")
}

/// The address has no spaces or quotes once normalized, so it needs no escaping; one that somehow
/// does is left out by `sites`.
pub fn site_arguments(url: &str) -> String {
    format!("{PROFILE_ARGUMENTS} {OPEN_URL_FLAG} {url}")
}

/// Web pages only, one entry per address, in the order given.
pub fn sites(rows: impl IntoIterator<Item = (String, String)>) -> Vec<Site> {
    let mut seen = HashSet::new();
    rows.into_iter()
        .filter_map(|(title, raw)| {
            let url = launch_action::web_url(&raw)?;
            let usable = !url.contains(['"', ' ']) && site_arguments(&url).len() <= MAX_ARGUMENTS;
            (usable && seen.insert(url.clone())).then(|| Site {
                title: display_title(&title, &url),
                url,
                icon: None,
            })
        })
        .take(POOL)
        .collect()
}

fn display_title(title: &str, url: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        url.chars().take(MAX_TITLE).collect()
    } else {
        clean.chars().take(MAX_TITLE).collect()
    }
}

/// How an entry the person removed is remembered: by a digest, so no address is kept for it.
pub fn removal_key(arguments: &str) -> String {
    Sha256::digest(arguments.as_bytes())
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Which entries fit in the `slots` Windows offers, leaving out the removed ones. The few recently
/// closed pages go first; most visited sites take the rest.
pub fn choose<'a>(
    content: &'a Content,
    slots: usize,
    removed: &[String],
) -> (Vec<&'a Site>, Vec<&'a Site>) {
    let kept = |site: &&Site| !removed.contains(&removal_key(&site_arguments(&site.url)));
    let closed: Vec<&Site> = content
        .closed
        .iter()
        .filter(kept)
        .take(MAX_CLOSED.min(slots))
        .collect();
    let visited = content
        .visited
        .iter()
        .filter(kept)
        .take(MAX_VISITED.min(slots - closed.len()))
        .collect();
    (visited, closed)
}

/// Adds newly removed entries to the remembered ones, keeping the latest.
pub fn remember_removed(known: &[String], new: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all = known.to_vec();
    for key in new {
        if !all.contains(&key) {
            all.push(key);
        }
    }
    let excess = all.len().saturating_sub(MAX_REMOVED);
    all.split_off(excess)
}

/// Whether sites may be shown at all.
fn sites_allowed(conn: &Connection, enabled: bool) -> Result<bool, String> {
    let retention = HistoryRetention::from_preference(preferences_repo::load(
        conn,
        preferences_repo::HISTORY_RETENTION_KEY,
    )?);
    Ok(enabled && retention != HistoryRetention::Never && app_lock_repo::load(conn)?.is_none())
}

pub fn read(conn: &Connection, enabled: bool, portuguese: bool) -> Result<Content, String> {
    let mut content = Content {
        portuguese,
        visited: Vec::new(),
        closed: Vec::new(),
    };
    if !sites_allowed(conn, enabled)? {
        return Ok(content);
    }
    content.closed = sites(
        closed_tabs_repo::list(conn, history_repo::current_unix_timestamp())?
            .into_iter()
            .map(|tab| (tab.title, tab.url)),
    );
    content.visited = sites(history_repo::most_visited(
        conn,
        history_repo::days_ago(VISITED_DAYS),
        POOL,
    )?);
    for site in content.closed.iter_mut().chain(content.visited.iter_mut()) {
        site.icon =
            site_icons_repo::site_key(&site.url).and_then(|key| site_icons_repo::png(conn, &key));
    }
    Ok(content)
}

/// Runs `work` on the database. The lock is released on return, before Windows is called.
fn with_database<T>(
    app: &AppHandle,
    work: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    work(db.as_ref().ok_or("taskbar.database_unavailable")?)
}

/// Copies what the menu shows out of the profile.
pub fn collect(app: &AppHandle) -> Result<Content, String> {
    let service = app.state::<super::TaskbarService>();
    let enabled = service.sites_enabled();
    let language = service.language.lock().map_err(|e| e.to_string())?.clone();
    with_database(app, |conn| {
        let stored = preferences_repo::load(conn, preferences_repo::TASKBAR_LANGUAGE_KEY)?;
        // Remembered so the next start has the right texts before the interface is up.
        if let Some(language) = &language {
            if stored.as_ref() != Some(language) {
                preferences_repo::store(conn, preferences_repo::TASKBAR_LANGUAGE_KEY, language)?;
            }
        }
        let portuguese = language.or(stored).as_deref() == Some("pt-BR");
        read(conn, enabled, portuguese)
    })
}

pub fn load_removed(app: &AppHandle) -> Result<Vec<String>, String> {
    with_database(app, |conn| {
        Ok(
            preferences_repo::load(conn, preferences_repo::TASKBAR_REMOVED_KEY)?
                .map(|value| value.split(',').map(str::to_string).collect())
                .unwrap_or_default(),
        )
    })
}

pub fn store_removed(app: &AppHandle, removed: &[String]) -> Result<(), String> {
    with_database(app, |conn| {
        preferences_repo::store(
            conn,
            preferences_repo::TASKBAR_REMOVED_KEY,
            &removed.join(","),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(urls: &[&str]) -> Vec<(String, String)> {
        urls.iter()
            .map(|url| (String::new(), url.to_string()))
            .collect()
    }

    fn content(visited: usize, closed: usize) -> Content {
        let list = |prefix: &str, count: usize| {
            sites((0..count).map(|n| {
                (
                    format!("{prefix} {n}"),
                    format!("https://{prefix}.example/{n}"),
                )
            }))
        };
        Content {
            portuguese: false,
            visited: list("visited", visited),
            closed: list("closed", closed),
        }
    }

    #[test]
    fn only_unique_web_pages_that_fit_in_a_shortcut_are_listed() {
        let long = format!("https://example.com/{}", "a".repeat(MAX_ARGUMENTS));
        let found = sites(rows(&[
            "spark://newtab",
            "file:///c:/x",
            "https://example.com",
            "https://example.com/",
            &long,
        ]));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].url, "https://example.com/");
        assert_eq!(
            found[0].title, "https://example.com/",
            "the address stands in for a title"
        );
        assert_eq!(
            site_arguments(&found[0].url),
            "--profile default --open-url https://example.com/"
        );
    }

    #[test]
    fn the_slots_windows_offers_are_respected() {
        let content = content(10, 10);
        let (visited, closed) = choose(&content, 12, &[]);
        assert_eq!((visited.len(), closed.len()), (MAX_VISITED, MAX_CLOSED));
        let (visited, closed) = choose(&content, 4, &[]);
        assert_eq!((visited.len(), closed.len()), (1, 3));
        let (visited, closed) = choose(&content, 0, &[]);
        assert!(visited.is_empty() && closed.is_empty());
    }

    #[test]
    fn removed_entries_stay_out_and_others_take_their_place() {
        let content = content(7, 1);
        let removed = vec![removal_key(&site_arguments(&content.visited[0].url))];
        let (visited, _) = choose(&content, 20, &removed);
        assert_eq!(visited.len(), MAX_VISITED);
        assert!(visited.iter().all(|site| site.title != "visited 0"));
        let many = remember_removed(&removed, (0..MAX_REMOVED).map(|n| n.to_string()));
        assert_eq!(many.len(), MAX_REMOVED);
        assert!(!many.contains(&removed[0]), "the oldest is forgotten first");
    }

    #[test]
    fn sites_are_left_out_when_off_or_when_history_is_never_kept() {
        let conn = Connection::open_in_memory().unwrap();
        crate::database::connection::initialize_schema(&conn).unwrap();
        preferences_repo::initialize_preferences_table(&conn).unwrap();
        history_repo::record_visit(
            &conn,
            "Docs",
            "https://example.com/",
            HistoryRetention::Always,
        )
        .unwrap();
        assert_eq!(read(&conn, true, false).unwrap().visited.len(), 1);
        assert!(read(&conn, false, false).unwrap().visited.is_empty());
        preferences_repo::store(&conn, preferences_repo::HISTORY_RETENTION_KEY, "never").unwrap();
        assert!(read(&conn, true, false).unwrap().visited.is_empty());
    }

    #[test]
    fn sites_are_left_out_when_the_profile_has_an_app_lock() {
        let conn = Connection::open_in_memory().unwrap();
        crate::database::connection::initialize_schema(&conn).unwrap();
        preferences_repo::initialize_preferences_table(&conn).unwrap();
        history_repo::record_visit(
            &conn,
            "Docs",
            "https://example.com/",
            HistoryRetention::Always,
        )
        .unwrap();
        crate::app_lock::ops::enable(
            &conn,
            crate::app_lock::ops::First::Password("correct horse battery"),
        )
        .unwrap();
        assert!(read(&conn, true, false).unwrap().visited.is_empty());
    }

    #[test]
    fn the_texts_follow_the_interface_language() {
        assert_eq!(labels(true).new_private_window, "Nova janela privada");
        assert_eq!(labels(false).visited, "Most visited");
    }
}
