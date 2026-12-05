//! Every HTTP client of Spark starts here.
//!
//! reqwest is built with rustls and no cryptography provider of its own, as in the updater plugin,
//! so the two share one TLS stack. rustls then needs a provider installed in the process before a
//! client is built, or building it panics. Start-up installs it first thing, and these builders
//! install it too, so a client never depends on the order of start-up (nor do tests).

/// A builder for an asynchronous client.
pub fn client() -> reqwest::ClientBuilder {
    install_crypto();
    reqwest::Client::builder()
}

/// A builder for a blocking client, for work that already runs on a thread of its own.
pub fn blocking_client() -> reqwest::blocking::ClientBuilder {
    install_crypto();
    reqwest::blocking::Client::builder()
}

/// Installs `ring` as the process's cryptography provider, once.
pub fn install_crypto() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // Fails only if another thread installed a provider in between.
            crate::error_log::ignored(rustls::crypto::ring::default_provider().install_default());
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn clients_build_with_the_provider_installed() {
        assert!(super::client().build().is_ok());
        assert!(super::blocking_client().build().is_ok());
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }
}
