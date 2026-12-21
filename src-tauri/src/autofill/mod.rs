//! Autofill in web pages: suggestions and filling for logins, cards and contact details kept in the
//! vault. The page script (`autofill.js`) finds the fields and asks for suggestions when one is
//! focused. Here the browser decides what to offer and shows it in its own surface over the page
//! (`popup`), asks for confirmation when the vault is set to (Windows Hello each time) and fills the
//! fields after the person picks an item there.
//!
//! Rules this module keeps:
//! - the page never holds saved data beforehand, not even the titles of the items to pick from;
//! - a pick, an unlock or a save only comes from a click in the browser's surface, never from the page;
//! - an id sent by a page is checked again here (same document, same site, right kind);
//! - a login is only offered on a page of the site it was saved for, and never over plain HTTP for a
//!   site saved with HTTPS;
//! - secrets are never written to the error log.
mod matching;
mod payload;
pub mod popup;
mod save;

use crate::database::{executor, preferences_repo};
use crate::error_log::{self, Level};
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use crate::vault::{
    hello, ops,
    records::{self, Record},
    service::VaultService,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use tauri::{AppHandle, Manager, Url};

pub const ENABLED_KEY: &str = "autofill_enabled";
pub const PRIVATE_KEY: &str = "autofill_in_private";
const MAX_SUGGESTIONS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Login,
    Card,
    Contact,
}

impl Kind {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "login" => Some(Self::Login),
            "card" => Some(Self::Card),
            "contact" => Some(Self::Contact),
            _ => None,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::Card => "card",
            Self::Contact => "contact",
        }
    }
}

/// The two switches in Settings → Autofill & passwords.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Settings {
    /// Offer to fill in pages at all.
    pub enabled: bool,
    /// Also offer it in private windows (they then get a read-only copy of the vault).
    pub in_private: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            in_private: false,
        }
    }
}

/// What a page asked about, so the next step can be checked against it.
#[derive(Clone)]
struct Pending {
    document: String,
    page: String,
    kind: Kind,
    /// Where the focused field is, so the list can be shown under it again after an unlock.
    field: Option<popup::placement::Field>,
    /// The ids of the items last shown for this request. Only these can be picked: a page that forges
    /// a pick (or shows its own list) cannot reach any other saved item.
    offered: Vec<String>,
}

#[derive(Default)]
pub struct AutofillService {
    disabled: AtomicBool,
    in_private: AtomicBool,
    pending: Mutex<HashMap<String, Pending>>,
    saves: Mutex<HashMap<String, save::PendingSave>>,
    declined: Mutex<std::collections::HashSet<String>>,
}

impl AutofillService {
    pub fn settings(&self) -> Settings {
        Settings {
            enabled: !self.disabled.load(Ordering::Relaxed),
            in_private: self.in_private.load(Ordering::Relaxed),
        }
    }
    pub fn apply(&self, settings: Settings) {
        self.disabled.store(!settings.enabled, Ordering::Relaxed);
        self.in_private
            .store(settings.in_private, Ordering::Relaxed);
    }
    fn remember(&self, label: &str, pending: Pending) {
        if let Ok(mut map) = self.pending.lock() {
            map.insert(label.to_string(), pending);
        }
    }
    fn keep_save(&self, label: &str, pending: save::PendingSave) {
        if let Ok(mut map) = self.saves.lock() {
            map.insert(label.to_string(), pending);
        }
    }
    fn peek_save(&self, label: &str) -> Option<save::PendingSave> {
        self.saves.lock().ok()?.get(label).cloned()
    }
    fn take_save(&self, label: &str) -> Option<save::PendingSave> {
        self.saves.lock().ok()?.remove(label)
    }
    fn is_declined(&self, key: &str) -> bool {
        self.declined.lock().is_ok_and(|set| set.contains(key))
    }
    fn decline(&self, key: String) {
        if let Ok(mut set) = self.declined.lock() {
            set.insert(key);
        }
    }
    /// Records what was shown for the request of a page, if that request is still the current one.
    fn offer(&self, label: &str, page: &str, kind: Kind, ids: Vec<String>) {
        if let Ok(mut map) = self.pending.lock() {
            if let Some(pending) = map
                .get_mut(label)
                .filter(|pending| pending.page == page && pending.kind == kind)
            {
                pending.offered = ids;
            }
        }
    }
    /// Whether an item was in the list last shown to the page.
    fn was_offered(&self, label: &str, id: &str) -> bool {
        self.recall(label)
            .is_some_and(|pending| pending.offered.iter().any(|offered| offered == id))
    }
    fn recall(&self, label: &str) -> Option<Pending> {
        self.pending.lock().ok()?.get(label).cloned()
    }
    fn clear_offered(&self, label: &str) {
        if let Ok(mut map) = self.pending.lock() {
            if let Some(pending) = map.get_mut(label) {
                pending.offered.clear();
            }
        }
    }
    /// Removes pending autofill offers and unsaved form secrets for a closed or rebuilt WebView.
    /// The surfaces over the page are closed by `popup::forget_view`.
    pub fn clear_view(&self, label: &str) {
        if let Ok(mut map) = self.pending.lock() {
            map.remove(label);
        }
        if let Ok(mut map) = self.saves.lock() {
            map.remove(label);
        }
    }
    /// Clears all pending offers and unsaved form secrets (called when the vault locks).
    pub fn clear_all(&self) {
        if let Ok(mut map) = self.pending.lock() {
            map.clear();
        }
        if let Ok(mut map) = self.saves.lock() {
            map.clear();
        }
    }
}

pub fn load_settings(conn: &rusqlite::Connection) -> Result<Settings, String> {
    Ok(Settings {
        enabled: preferences_repo::load(conn, ENABLED_KEY)?.as_deref() != Some("false"),
        in_private: preferences_repo::load_bool(conn, PRIVATE_KEY)?,
    })
}

pub fn save_settings(conn: &rusqlite::Connection, settings: Settings) -> Result<(), String> {
    preferences_repo::store(conn, ENABLED_KEY, &settings.enabled.to_string())?;
    preferences_repo::store(conn, PRIVATE_KEY, &settings.in_private.to_string())
}

/// Whether autofill may run in this process (a private window needs the second switch).
fn active(app: &AppHandle) -> bool {
    let settings = app.state::<AutofillService>().settings();
    let private = app
        .try_state::<crate::private_session::PrivateRole>()
        .is_some_and(|role| role.is_private());
    settings.enabled && (!private || settings.in_private)
}

/// The name of the page script's entry point. A page can list the names on `window`, so this one is a
/// hash of the channel token: it reveals nothing of the token itself.
fn function_name(autofill_token: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("spark-autofill-entry:{autofill_token}").as_bytes());
    let short: String = digest[..12].iter().map(|b| format!("{b:02x}")).collect();
    format!("__sparkAF{short}")
}

/// The token of the autofill page script, derived from the tab's bridge token.
fn channel(token: &str) -> String {
    crate::security::bridge::channel_token(token, crate::security::bridge::AUTOFILL_CHANNEL)
}

/// The page script of one web view, bound to the autofill token of its bridge.
pub fn initializer(token: &str) -> String {
    include_str!("autofill.js")
        .replace(
            "__AUTOFILL_TOKEN__",
            &serde_json::to_string(token).expect("token serializable"),
        )
        .replace(
            "__AUTOFILL_FN__",
            &serde_json::to_string(&function_name(token)).expect("name serializable"),
        )
        .replace("__AUTOFILL_ROLES__", include_str!("roles.js"))
}

pub(crate) fn send(app: &AppHandle, label: &str, token: &str, message: &serde_json::Value) {
    let Some(view) = app.get_webview(label) else {
        return;
    };
    let ch = channel(token);
    let name = serde_json::to_string(&function_name(&ch)).unwrap_or_default();
    let secret = serde_json::to_string(&ch).unwrap_or_default();
    let body = message.to_string();
    error_log::ignored(view.eval(format!("window[{name}]&&window[{name}]({secret},{body});")));
}

fn page_of(app: &AppHandle, label: &str) -> Option<Url> {
    let url = app.get_webview(label)?.url().ok()?;
    let text = url.as_str();
    let web = matches!(url.scheme(), "http" | "https");
    (web && !crate::window::new_tab::is_new_tab(text)
        && !crate::window::settings_tab::is_settings_url(text)
        && !crate::window::wallpaper_tab::is_wallpaper_url(text)
        && !crate::window::history_overlay::tab::is_history_url(text))
    .then_some(url)
}

/// A message from the page script (`spark-internal://autofill/...`). The caller has already checked
/// the token and the document generation; this checks the sequence and the fields.
pub(crate) fn handle(app: &AppHandle, label: &str, token: &str, url: &Url) {
    let Some(mut values) = crate::security::bridge::query(
        url,
        &[
            "token", "document", "sequence", "kind", "role", "x", "y", "w", "h", "ratio", "key",
            "data",
        ],
    ) else {
        return;
    };
    let (Some(document), Some(sequence), Some(kind)) = (
        values.get("document"),
        values.get("sequence").and_then(|v| v.parse::<u64>().ok()),
        values.get("kind").and_then(|v| Kind::parse(v)),
    ) else {
        return;
    };
    if values.get("token").map(String::as_str) != Some(channel(token).as_str())
        || !crate::window::navigation_state::is_current_generation(app, label, token)
    {
        return;
    }
    let admitted = app
        .state::<BrowserState>()
        .security()
        .keyboard_bridge_sequences()
        .lock()
        .is_ok_and(|mut states| states.admit(&format!("{label}:autofill"), document, sequence));
    if !admitted || !active(app) {
        return;
    }
    let Some(page) = page_of(app, label) else {
        return;
    };
    let (app, label, token, document) = (
        app.clone(),
        label.to_string(),
        token.to_string(),
        document.clone(),
    );
    match url.path() {
        "/capture" => {
            let data = values
                .get("data")
                .and_then(|text| serde_json::from_str::<HashMap<String, String>>(text).ok());
            // The submitted form may hold a password: the raw text is not kept.
            if let Some(raw) = values.get_mut("data") {
                zeroize::Zeroize::zeroize(raw);
            }
            let Some(data) = data else {
                return;
            };
            tauri::async_runtime::spawn(async move {
                if let Err(error) = save::capture(&app, &label, &token, &document, kind, data).await
                {
                    report("could not look at a submitted form", &error);
                }
            });
        }
        "/ready" => {
            tauri::async_runtime::spawn(async move {
                save::ready(&app, &label, &token, &document);
            });
        }
        "/request" => {
            let number = |name: &str| values.get(name).and_then(|v| v.parse::<f64>().ok());
            let field = match (
                number("x"),
                number("y"),
                number("w"),
                number("h"),
                number("ratio"),
            ) {
                (Some(x), Some(y), Some(w), Some(h), Some(ratio)) => {
                    popup::placement::Field::new(x, y, w, h, ratio)
                }
                _ => None,
            };
            app.state::<AutofillService>().remember(
                &label,
                Pending {
                    document: document.clone(),
                    page: page.to_string(),
                    kind,
                    field,
                    offered: Vec::new(),
                },
            );
            tauri::async_runtime::spawn(async move {
                if let Err(error) = suggest(&app, &label, &token, &document, kind, &page).await {
                    report("could not prepare autofill suggestions", &error);
                }
            });
        }
        "/key" => {
            if let Some(key) = values.get("key").and_then(|v| popup::Key::parse(v)) {
                tauri::async_runtime::spawn(async move {
                    popup::key(&app, &label, &document, key);
                });
            }
        }
        "/hide" => popup::dismiss(&app, popup::Surface::List, Some(&label)),
        "/blur" => popup::blurred(&app, &label, &document),
        _ => {}
    }
}

/// Codes like `vault.hello_cancelled` are expected outcomes, not failures worth an error.
pub(crate) fn report(what: &str, code: &str) {
    let level = if code.starts_with("vault.hello_cancelled") || code == "vault.locked" {
        Level::Info
    } else {
        Level::Warning
    };
    error_log::report(level, "autofill", &format!("Autofill {what}"), code);
}

async fn suggest(
    app: &AppHandle,
    label: &str,
    token: &str,
    document: &str,
    kind: Kind,
    page: &Url,
) -> Result<(), String> {
    // A page can focus a field by itself, as often as it likes: preparing suggestions reads the vault
    // without counting as activity, or a page could keep the vault from locking.
    let service = app.state::<VaultService>().inner().passive();
    let status = {
        let service = service.clone();
        executor::run(app.clone(), move |conn| {
            ops::status(conn, &service, Instant::now())
        })
        .await?
    };
    let field = app
        .state::<AutofillService>()
        .recall(label)
        .filter(|pending| pending.document == document)
        .and_then(|pending| pending.field);
    if !status.initialized {
        return Ok(());
    }
    if !status.unlocked {
        let hello = status.has_hello && hello::is_available();
        return show_list(
            app,
            label,
            token,
            document,
            kind,
            field,
            popup::Content::Locked { hello },
            payload::locked(hello),
        );
    }
    let shown = page.to_string();
    let page = page.clone();
    let items = executor::run(app.clone(), move |conn| {
        items_for(conn, &service, kind, &page)
    })
    .await?;
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    app.state::<AutofillService>()
        .offer(label, &shown, kind, ids.clone());
    if ids.is_empty() {
        popup::dismiss(app, popup::Surface::List, Some(label));
        return Ok(());
    }
    show_list(
        app,
        label,
        token,
        document,
        kind,
        field,
        popup::Content::Items(ids),
        payload::items(kind.as_str(), items),
    )
}

/// Shows the list over the page and tells the page script it is open (so arrow keys go to it).
#[allow(clippy::too_many_arguments)]
fn show_list(
    app: &AppHandle,
    label: &str,
    token: &str,
    document: &str,
    kind: Kind,
    field: Option<popup::placement::Field>,
    content: popup::Content,
    message: serde_json::Value,
) -> Result<(), String> {
    if field.is_none() {
        return Ok(());
    }
    popup::show(
        app,
        popup::Surface::List,
        label,
        token,
        document,
        kind,
        field,
        content,
        message,
    )?;
    send(
        app,
        label,
        token,
        &serde_json::json!({ "op": "list", "open": true, "active": false }),
    );
    Ok(())
}

pub(super) fn is_secure_context(page: &Url) -> bool {
    page.scheme() == "https"
        || matches!(
            page.host_str(),
            Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
        )
}

fn items_for(
    conn: &rusqlite::Connection,
    service: &VaultService,
    kind: Kind,
    page: &Url,
) -> Result<Vec<payload::Item>, String> {
    let now = Instant::now();
    let mut items = Vec::new();
    match kind {
        Kind::Login => items = login_items(ops::list(conn, service, now)?.entries, page),
        Kind::Card | Kind::Contact => {
            if kind == Kind::Card && !is_secure_context(page) {
                return Ok(items);
            }
            let wanted = if kind == Kind::Card {
                records::KIND_CARD
            } else {
                records::KIND_CONTACT
            };
            for record in records::list(conn, service, wanted, now)?.records {
                items.push(payload::Item {
                    id: record.id,
                    title: record.title,
                    subtitle: record.subtitle,
                    saved_for: None,
                });
            }
        }
    }
    items.truncate(MAX_SUGGESTIONS);
    Ok(items)
}

/// The logins offered on a page: those saved for its exact host first, then, apart and marked with
/// their host, those saved for another host of the same site.
fn login_items(entries: Vec<crate::vault::model::Summary>, page: &Url) -> Vec<payload::Item> {
    let mut exact = Vec::new();
    let mut other = Vec::new();
    for entry in entries {
        let Some(found) = matching::login_match(&entry.url, page) else {
            continue;
        };
        let item = payload::Item {
            title: if entry.username.is_empty() {
                entry.title.clone()
            } else {
                entry.username.clone()
            },
            saved_for: (found == matching::LoginMatch::OtherHost)
                .then(|| matching::display_host(&entry.url)),
            id: entry.id,
            subtitle: entry.title,
        };
        match found {
            matching::LoginMatch::Exact => exact.push(item),
            matching::LoginMatch::OtherHost => other.push(item),
        }
    }
    exact.append(&mut other);
    exact
}

/// The page and document of the last request must still be the ones showing, or nothing is filled.
fn still_current(app: &AppHandle, label: &str, document: &str, kind: Kind) -> Result<Url, String> {
    let pending = app
        .state::<AutofillService>()
        .recall(label)
        .ok_or("autofill.no_request")?;
    let page = page_of(app, label).ok_or("autofill.page_changed")?;
    if pending.document != document
        || pending.kind != kind
        || matching::origin(&pending.page) != matching::origin(page.as_str())
    {
        return Err("autofill.page_changed".into());
    }
    Ok(page)
}

pub(crate) async fn choose(
    app: &AppHandle,
    label: &str,
    token: &str,
    document: &str,
    kind: Kind,
    id: &str,
) -> Result<(), String> {
    let page = still_current(app, label, document, kind)?;
    if !app.state::<AutofillService>().was_offered(label, id) {
        return Err("autofill.not_offered".into());
    }
    let service = app.state::<VaultService>().inner().clone();
    service.key(Instant::now())?;
    // Logins and cards ask Windows Hello each time when the vault is set to; contact details do not.
    let needs_hello =
        kind != Kind::Contact && executor::run(app.clone(), ops::requires_hello).await?;
    let secret = if needs_hello {
        Some(
            crate::commands::vault::hello_step("filling a page from the vault", hello::secret)
                .await?,
        )
    } else {
        None
    };
    let id = id.to_string();
    let values = executor::run(app.clone(), move |conn| {
        if let Some(secret) = &secret {
            ops::confirm_hello(conn, secret)?;
        }
        values_for(conn, &service, kind, &id, &page)
    })
    .await?;
    // Re-verify the WebView generation, page origin, document and offered state after async awaits
    // (especially Windows Hello) so a navigation during the prompt never receives the previous site's secret.
    if !crate::window::navigation_state::is_current_generation(app, label, token) {
        return Err("autofill.page_changed".into());
    }
    still_current(app, label, document, kind)?;
    app.state::<AutofillService>().clear_offered(label);
    send(app, label, token, &payload::fill(kind.as_str(), values));
    Ok(())
}

fn values_for(
    conn: &rusqlite::Connection,
    service: &VaultService,
    kind: Kind,
    id: &str,
    page: &Url,
) -> Result<HashMap<&'static str, String>, String> {
    let now = Instant::now();
    match kind {
        Kind::Login => {
            let entry = ops::reveal(conn, service, id, now)?;
            if !matching::login_applies(&entry.data.url, page) {
                return Err("autofill.wrong_site".into());
            }
            Ok(payload::login_values(&entry.data))
        }
        Kind::Card => {
            if !is_secure_context(page) {
                return Err("autofill.insecure_context".into());
            }
            match records::reveal(conn, service, id, now)?.record {
                Record::Card(card) => Ok(payload::card_values(&card)),
                Record::Contact(_) => Err("autofill.wrong_kind".into()),
            }
        }
        Kind::Contact => match records::reveal(conn, service, id, now)?.record {
            Record::Contact(contact) => Ok(payload::contact_values(&contact)),
            Record::Card(_) => Err("autofill.wrong_kind".into()),
        },
    }
}

pub(crate) async fn unlock(
    app: &AppHandle,
    label: &str,
    token: &str,
    document: &str,
    kind: Kind,
) -> Result<(), String> {
    still_current(app, label, document, kind)?;
    if !hello::is_available() {
        return Err("vault.hello_unavailable".into());
    }
    let service = app.state::<VaultService>().inner().clone();
    let secret =
        crate::commands::vault::hello_step("unlocking the vault from a page", hello::secret)
            .await?;
    {
        let service = service.clone();
        executor::run(app.clone(), move |conn| {
            ops::unlock_with_hello(conn, &service, &secret, Instant::now())
        })
        .await?;
    }
    if !crate::window::navigation_state::is_current_generation(app, label, token) {
        return Err("autofill.page_changed".into());
    }
    let page = still_current(app, label, document, kind)?;
    suggest(app, label, token, document, kind, &page).await
}

#[cfg(test)]
mod login_items_tests {
    use super::*;
    use crate::vault::model::Summary;

    fn entry(id: &str, url: &str) -> Summary {
        Summary {
            id: id.into(),
            title: id.into(),
            url: url.into(),
            username: format!("{id}-user"),
            has_totp: false,
            updated_at: 0,
        }
    }

    #[test]
    fn logins_of_the_exact_host_come_first_and_the_others_are_marked_with_their_host() {
        let page = Url::parse("https://login.example.com/").unwrap();
        let items = login_items(
            vec![
                entry("apex", "https://example.com"),
                entry("here", "https://login.example.com"),
                entry("elsewhere", "https://other.test"),
                entry("sibling", "https://www.example.com"),
            ],
            &page,
        );
        let ids: Vec<_> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(
            ids,
            ["here", "apex"],
            "other sites and www siblings are never offered"
        );
        assert_eq!(items[0].saved_for, None);
        assert_eq!(items[1].saved_for.as_deref(), Some("example.com"));
        let message = payload::items("login", items).to_string();
        assert!(message.contains(r#""savedFor":"example.com""#));
    }
}

#[cfg(test)]
mod offered_tests {
    use super::*;

    fn pending(page: &str, kind: Kind) -> Pending {
        Pending {
            document: "doc".into(),
            page: page.into(),
            kind,
            field: None,
            offered: Vec::new(),
        }
    }

    #[test]
    fn only_items_shown_for_the_current_request_can_be_picked() {
        let service = AutofillService::default();
        assert!(!service.was_offered("tab", "card-1"), "nothing asked yet");
        service.remember("tab", pending("https://shop.test/", Kind::Card));
        assert!(
            !service.was_offered("tab", "card-1"),
            "asked, nothing shown"
        );
        service.offer(
            "tab",
            "https://shop.test/",
            Kind::Card,
            vec!["card-1".into()],
        );
        assert!(service.was_offered("tab", "card-1"));
        assert!(!service.was_offered("tab", "card-2"), "never shown");
        assert!(!service.was_offered("other-tab", "card-1"), "another tab");
        // A list prepared for an older request (another page or kind) is not recorded.
        service.remember("tab", pending("https://shop.test/", Kind::Contact));
        service.offer(
            "tab",
            "https://shop.test/",
            Kind::Card,
            vec!["card-1".into()],
        );
        assert!(!service.was_offered("tab", "card-1"));
        service.offer(
            "tab",
            "https://other.test/",
            Kind::Contact,
            vec!["c-1".into()],
        );
        assert!(!service.was_offered("tab", "c-1"));
    }
}
