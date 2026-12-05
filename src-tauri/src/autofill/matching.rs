//! Which saved logins belong to which page.
use tauri::Url;

fn parse_saved(raw: &str) -> Option<Url> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let parsed = if text.contains("://") {
        let url = Url::parse(text).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        url
    } else {
        Url::parse(&format!("https://{text}")).ok()?
    };
    parsed.host_str()?;
    Some(parsed)
}

fn host_of(raw: &str) -> Option<String> {
    let parsed = parse_saved(raw)?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

/// The scheme, host and effective port of a page, to notice that the person moved to another site.
pub fn origin(raw: &str) -> Option<(String, String, Option<u16>)> {
    let url = Url::parse(raw).ok()?;
    Some((
        url.scheme().to_string(),
        url.host_str()?.to_ascii_lowercase(),
        url.port_or_known_default(),
    ))
}

/// The host of an address without `www.`, for showing ("example.com").
pub fn display_host(raw: &str) -> String {
    host_of(raw).unwrap_or_else(|| raw.to_string())
}

/// Whether the saved URL has the exact same host (or `www.` alias of exact apex) as `page`.
pub fn exact_host(saved_url: &str, page: &Url) -> bool {
    let (Some(saved), Some(page_host)) = (parse_saved(saved_url), page.host_str()) else {
        return false;
    };
    let Some(saved_host) = saved.host_str() else {
        return false;
    };
    let a = saved_host.to_ascii_lowercase();
    let b = page_host.to_ascii_lowercase();
    a == b
        || a.strip_prefix("www.") == Some(b.as_str())
        || b.strip_prefix("www.") == Some(a.as_str())
}

/// A page is of the same site as an address (or a subdomain of it, or the other way round).
pub fn same_family(site_url: &str, page: &Url) -> bool {
    let (Some(saved), Some(host)) = (parse_saved(site_url), page.host_str()) else {
        return false;
    };
    let Some(site) = saved.host_str() else {
        return false;
    };
    same_site(&site.to_ascii_lowercase(), &host.to_ascii_lowercase())
}

/// Same host, `www.` alias of the apex, or one is a subdomain of the other (`login.example.com` and
/// `example.com`) inside one registrable domain. `www.example.com` matches `example.com` directly,
/// but never acts as a wildcard for sibling subdomains like `attacker.example.com`.
fn same_site(a: &str, b: &str) -> bool {
    if a == b || a.strip_prefix("www.") == Some(b) || b.strip_prefix("www.") == Some(a) {
        return true;
    }
    let nested = a.ends_with(&format!(".{b}")) || b.ends_with(&format!(".{a}"));
    nested
        && matches!(
            (psl::domain_str(a), psl::domain_str(b)),
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(y)
        )
}

/// How a saved login relates to a page it applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginMatch {
    /// Saved for this very host (or its `www.` alias): offered first, and the only one a changed
    /// password may update.
    Exact,
    /// Saved for another host of the same site (`example.com` on `login.example.com`). Offered only in
    /// a separate group marked with the host it was saved for, so filling it is a conscious choice: a
    /// subdomain taken over by someone else must not receive the site's passwords unnoticed.
    OtherHost,
}

/// Whether a login applies to a page, and whether it was saved for this exact host.
pub fn login_match(saved_url: &str, page: &Url) -> Option<LoginMatch> {
    if !login_applies(saved_url, page) {
        return None;
    }
    Some(if exact_host(saved_url, page) {
        LoginMatch::Exact
    } else {
        LoginMatch::OtherHost
    })
}

/// A login is offered on a page of its own site. A login saved for an HTTPS site is never offered on
/// the HTTP version of it, where anyone on the network could read what gets filled in. Explicit
/// ports must also match so `localhost:3000` is never confused with `localhost:8080`.
pub fn login_applies(saved_url: &str, page: &Url) -> bool {
    let Some(saved) = parse_saved(saved_url) else {
        return false;
    };
    let Some(saved_host) = saved.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    let Some(page_host) = page.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    if !same_site(&saved_host, &page_host) {
        return false;
    }
    if (saved.port().is_some() || page.port().is_some())
        && saved.port_or_known_default() != page.port_or_known_default()
    {
        return false;
    }
    let saved_https = saved.scheme() == "https";
    page.scheme() == "https" || !saved_https || page_host == "localhost"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(url: &str) -> Url {
        Url::parse(url).unwrap()
    }

    #[test]
    fn a_login_belongs_to_its_site_and_its_subdomains() {
        assert!(login_applies(
            "https://example.com",
            &page("https://example.com/login")
        ));
        assert!(login_applies(
            "example.com",
            &page("https://www.example.com/")
        ));
        assert!(login_applies(
            "https://example.com",
            &page("https://accounts.example.com/")
        ));
        assert!(login_applies(
            "https://accounts.example.com",
            &page("https://example.com/")
        ));
    }

    #[test]
    fn only_the_exact_host_and_its_www_alias_count_as_the_same_host() {
        let exact = Some(LoginMatch::Exact);
        let other = Some(LoginMatch::OtherHost);
        for (saved, visited, expected) in [
            ("https://example.com", "https://example.com/login", exact),
            ("example.com", "https://www.example.com/", exact),
            ("https://www.example.com", "https://example.com/", exact),
            (
                "https://login.example.com",
                "https://login.example.com/",
                exact,
            ),
            ("https://example.com", "https://login.example.com/", other),
            ("https://login.example.com", "https://example.com/", other),
            ("https://a.example.com", "https://b.a.example.com/", other),
            (
                "https://www.example.com",
                "https://login.example.com/",
                None,
            ),
            ("https://example.com", "https://example.org/", None),
        ] {
            assert_eq!(
                login_match(saved, &page(visited)),
                expected,
                "{saved} on {visited}"
            );
        }
    }

    #[test]
    fn look_alike_and_other_sites_are_refused() {
        assert!(!login_applies(
            "https://example.com",
            &page("https://example.com.evil.test/")
        ));
        assert!(!login_applies(
            "https://example.com",
            &page("https://badexample.com/")
        ));
        assert!(!login_applies(
            "https://example.com",
            &page("https://other.org/")
        ));
        assert!(!login_applies("", &page("https://example.com/")));
    }

    #[test]
    fn hosts_that_only_share_a_public_suffix_never_match() {
        for (saved, visited) in [
            ("https://github.io", "https://attacker.github.io/"),
            ("https://alice.github.io", "https://github.io/"),
            ("https://alice.github.io", "https://bob.github.io/"),
            ("https://myshop.blogspot.com", "https://blogspot.com/"),
            ("https://co.uk", "https://bank.co.uk/"),
            ("https://bank.co.uk", "https://co.uk/"),
        ] {
            assert!(
                !login_applies(saved, &page(visited)),
                "{saved} on {visited}"
            );
        }
        // Inside one registrable domain, subdomains still match both ways.
        assert!(login_applies(
            "https://bank.co.uk",
            &page("https://login.bank.co.uk/")
        ));
        assert!(login_applies(
            "https://alice.github.io",
            &page("https://docs.alice.github.io/")
        ));
        assert!(login_applies(
            "http://localhost:8080",
            &page("http://localhost:8080/")
        ));
        assert!(login_applies(
            "http://192.168.0.10",
            &page("http://192.168.0.10/")
        ));
    }

    #[test]
    fn an_https_login_is_not_offered_over_plain_http() {
        assert!(!login_applies(
            "https://example.com",
            &page("http://example.com/")
        ));
        assert!(!login_applies("example.com", &page("http://example.com/")));
        assert!(login_applies(
            "http://example.com",
            &page("http://example.com/")
        ));
        assert!(login_applies(
            "https://localhost:3000",
            &page("http://localhost:3000/")
        ));
    }

    #[test]
    fn the_origin_changes_with_the_host_or_the_scheme() {
        assert_eq!(origin("https://a.test/x"), origin("https://a.test/y"));
        assert_ne!(origin("https://a.test/"), origin("https://b.test/"));
        assert_ne!(origin("https://a.test/"), origin("http://a.test/"));
        assert_ne!(
            origin("http://localhost:3000/"),
            origin("http://localhost:8080/")
        );
    }

    #[test]
    fn ports_www_siblings_and_non_http_schemes_are_isolated() {
        assert!(!login_applies(
            "http://localhost:3000",
            &page("http://localhost:8080/")
        ));
        assert!(!login_applies(
            "https://example.com:8443",
            &page("https://example.com/")
        ));
        assert!(login_applies(
            "https://www.example.com",
            &page("https://example.com/")
        ));
        assert!(!login_applies(
            "https://www.example.com",
            &page("https://attacker.example.com/")
        ));
        assert!(!login_applies(
            "ftp://example.com",
            &page("https://example.com/")
        ));
    }
}
