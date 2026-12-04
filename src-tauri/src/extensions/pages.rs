//! Which `chrome-extension://` pages tabs, links and the address bar may open: those of installed
//! extensions that are turned on, as in Chrome. The set lives in memory so the navigation guards,
//! which run on the interface thread, never wait for the database.
use crate::sync::Mutex;
use std::collections::HashSet;
use tauri::Url;

static OPEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Replaces the set of extensions whose pages may open.
pub fn remember(enabled: impl IntoIterator<Item = String>) {
    match OPEN.lock() {
        Ok(mut open) => *open = Some(enabled.into_iter().collect()),
        Err(error) => crate::error_log::report(
            crate::error_log::Level::Error,
            "extensions",
            "The list of extension pages that may open could not be updated",
            &error.to_string(),
        ),
    }
}

/// Loads the set from the database when the browser starts.
pub fn load(conn: &rusqlite::Connection) -> Result<(), String> {
    remember(
        crate::database::extensions_repo::get_all(conn)?
            .into_iter()
            .filter(|record| record.enabled)
            .map(|record| record.id),
    );
    Ok(())
}

/// Whether `url` is a page of an installed extension that is turned on.
pub fn is_extension_page(url: &Url) -> bool {
    url.scheme() == "chrome-extension"
        && url.host_str().is_some_and(|id| {
            OPEN.lock()
                .ok()
                .and_then(|open| open.as_ref().map(|open| open.contains(id)))
                .unwrap_or(false)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_enabled_extensions_open() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        let page = Url::parse(&format!("chrome-extension://{id}/options.html")).unwrap();
        remember([id.to_string()]);
        assert!(is_extension_page(&page));
        assert!(!is_extension_page(
            &Url::parse("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/options.html")
                .unwrap()
        ));
        assert!(!is_extension_page(
            &Url::parse(&format!("https://{id}/options.html")).unwrap()
        ));
        remember([]);
        assert!(!is_extension_page(&page));
    }
}
