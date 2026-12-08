//! Looks for newer shield rules a while after start-up and then every few hours.
use std::{io::Read, time::Duration};

const FIRST_CHECK: Duration = Duration::from_secs(2 * 60);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(30 * 60);

/// Starts the background checks, once per run.
pub fn start_updates() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let started = std::thread::Builder::new()
            .name("spark-shield-rules".into())
            .spawn(|| {
                std::thread::sleep(FIRST_CHECK);
                loop {
                    let wait = match refresh() {
                        Ok(()) => CHECK_EVERY,
                        Err(error) => {
                            super::warn("Shield rules: newer rules could not be checked", &error);
                            RETRY_AFTER
                        }
                    };
                    std::thread::sleep(wait);
                }
            });
        if let Err(error) = started {
            super::warn(
                "Shield rules: the update thread could not start",
                &error.to_string(),
            );
        }
    });
}

fn refresh() -> Result<(), String> {
    let text = download()?;
    let published = super::verify(&text).map_err(|e| format!("refused: {e}"))?;
    let serial = published.serial;
    if super::adopt(published, Some(&text)) {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "shield-rules",
            "Newer shield rules are in use",
            &serial.to_string(),
        );
    }
    Ok(())
}

/// The published rules, as text, refused past `MAX_BYTES`.
fn download() -> Result<String, String> {
    let client = crate::network::http::blocking_client()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(super::RULES_URL)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    response
        .take(super::MAX_BYTES as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() > super::MAX_BYTES {
        return Err("the rules are too large".into());
    }
    String::from_utf8(body).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    /// The rules published by spark-filters, end to end. Run with
    /// `cargo test --lib published_rules -- --ignored`.
    #[test]
    #[ignore = "downloads the rules from GitHub"]
    fn downloads_and_verifies_the_published_rules() {
        let published = super::super::verify(&super::download().unwrap()).unwrap();
        let bundled = super::super::verify(super::super::BUNDLED).unwrap();
        assert!(published.serial >= bundled.serial);
        assert!(super::super::understood(&published.rules));
    }
}
