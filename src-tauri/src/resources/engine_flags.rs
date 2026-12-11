//! Engine startup flags for lower baseline memory usage (Windows WebView2).
//!
//! WebView2 reads `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` once when the browser process starts,
//! before any webview is created. This module:
//! - Always disables unused Edge/WebView2 subsystems (`msWebOOUI`, `msPdfOOUI`, `Translate`,
//!   `OptimizationHints`, `MediaRouter`) to reduce baseline browser/GPU process RAM.
//! - When Ultra Performance is saved in `engine-memory.json`, also caps Chromium's renderer
//!   process count (`--renderer-process-limit=4`) and V8 old-space heap
//!   (`--js-flags=--max-old-space-size=512`) on next start, without overriding flags the user set.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const FILE: &str = "engine-memory.json";
/// Marker env var recording which flags Spark added so restarted children can strip/replace them.
#[cfg(windows)]
const MARKER: &str = "SPARK_ENGINE_FLAGS";
#[cfg(windows)]
const ARGUMENTS_VARIABLE: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";

#[cfg(any(windows, test))]
const DISABLED_FEATURES: [&str; 5] = [
    "msWebOOUI",
    "msPdfOOUI",
    "Translate",
    "OptimizationHints",
    "MediaRouter",
];
#[cfg(any(windows, test))]
const ULTRA_RENDERER_LIMIT_FLAG: &str = "--renderer-process-limit=4";
#[cfg(any(windows, test))]
const ULTRA_JS_HEAP_FLAG: &str = "--js-flags=--max-old-space-size=512";

#[derive(Serialize, Deserialize)]
struct Stored {
    ultra_performance: bool,
}

/// Loads whether Ultra Performance startup flags should be applied. Defaults to `false`.
pub fn load(directory: &Path) -> bool {
    fs::read_to_string(directory.join(FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<Stored>(raw.trim_start_matches('\u{feff}')).ok())
        .is_some_and(|stored| stored.ultra_performance)
}

/// Persists whether Ultra Performance startup flags should be applied on next launch.
pub fn save(directory: &Path, ultra: bool) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|_| "engine_flags.write_failed")?;
    let raw = serde_json::to_vec_pretty(&Stored {
        ultra_performance: ultra,
    })
    .map_err(|e| e.to_string())?;
    crate::backup::files::write_bytes(&directory.join(FILE), &raw)
        .map_err(|_| "engine_flags.write_failed".into())
}

/// Merges Spark's WebView2 memory flags into `existing`, removing previously inherited Spark flags
/// while preserving any user-supplied flags.
#[cfg(any(windows, test))]
fn merge_arguments(
    existing: &str,
    inherited_marker: Option<&str>,
    ultra: bool,
) -> (String, String) {
    let inherited: Vec<&str> = inherited_marker
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut disable_features_index: Option<usize> = None;

    for token in existing.split_whitespace() {
        if inherited.contains(&token) {
            continue;
        }
        if let Some(rest) = token.strip_prefix("--disable-features=") {
            let mut features: Vec<&str> = rest.split(',').filter(|f| !f.is_empty()).collect();
            for feat in DISABLED_FEATURES {
                if !features.contains(&feat) {
                    features.push(feat);
                }
            }
            disable_features_index = Some(tokens.len());
            tokens.push(format!("--disable-features={}", features.join(",")));
        } else {
            tokens.push(token.to_string());
        }
    }

    let mut added_tokens: Vec<&str> = Vec::new();
    if disable_features_index.is_none() {
        tokens.push(format!(
            "--disable-features={}",
            DISABLED_FEATURES.join(",")
        ));
    }

    if ultra {
        let has_renderer_limit = tokens
            .iter()
            .any(|t| t.starts_with("--renderer-process-limit="));
        if !has_renderer_limit {
            tokens.push(ULTRA_RENDERER_LIMIT_FLAG.to_string());
            added_tokens.push(ULTRA_RENDERER_LIMIT_FLAG);
        }
        let has_js_flags = tokens.iter().any(|t| t.starts_with("--js-flags="));
        if !has_js_flags {
            tokens.push(ULTRA_JS_HEAP_FLAG.to_string());
            added_tokens.push(ULTRA_JS_HEAP_FLAG);
        }
    }

    (tokens.join(" "), added_tokens.join(" "))
}

/// Applies engine memory flags into the process environment before the first WebView starts.
pub fn apply_environment(ultra: bool) {
    #[cfg(windows)]
    {
        let inherited = std::env::var(MARKER).ok();
        let current = std::env::var(ARGUMENTS_VARIABLE).unwrap_or_default();
        let (next, marker) = merge_arguments(&current, inherited.as_deref(), ultra);
        if next.is_empty() {
            std::env::remove_var(ARGUMENTS_VARIABLE);
        } else {
            std::env::set_var(ARGUMENTS_VARIABLE, next);
        }
        if marker.is_empty() {
            std::env::remove_var(MARKER);
        } else {
            std::env::set_var(MARKER, marker);
        }
    }
    #[cfg(not(windows))]
    let _ = ultra;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_flags_merge_cleanly_with_existing_disable_features_and_user_overrides() {
        let (args, marker) = merge_arguments("", None, false);
        assert!(args.contains(
            "--disable-features=msWebOOUI,msPdfOOUI,Translate,OptimizationHints,MediaRouter"
        ));
        assert!(!args.contains("--renderer-process-limit="));
        assert!(marker.is_empty());

        let (merged, _) = merge_arguments("--disable-features=CustomFeat,Translate", None, false);
        assert_eq!(
            merged,
            "--disable-features=CustomFeat,Translate,msWebOOUI,msPdfOOUI,OptimizationHints,MediaRouter"
        );
    }

    #[test]
    fn ultra_flags_are_added_unless_user_set_them_and_stripped_when_turned_off() {
        let (ultra_args, marker) = merge_arguments("--remote-debugging-port=9222", None, true);
        assert!(ultra_args.contains("--remote-debugging-port=9222"));
        assert!(ultra_args.contains(ULTRA_RENDERER_LIMIT_FLAG));
        assert!(ultra_args.contains(ULTRA_JS_HEAP_FLAG));
        assert_eq!(
            marker,
            format!("{ULTRA_RENDERER_LIMIT_FLAG} {ULTRA_JS_HEAP_FLAG}")
        );

        // User-defined flags are never overwritten.
        let (user_args, user_marker) = merge_arguments(
            "--renderer-process-limit=8 --js-flags=--max-old-space-size=2048",
            None,
            true,
        );
        assert!(user_args.contains("--renderer-process-limit=8"));
        assert!(!user_args.contains(ULTRA_RENDERER_LIMIT_FLAG));
        assert!(user_args.contains("--js-flags=--max-old-space-size=2048"));
        assert!(user_marker.is_empty());

        // Turning Ultra off removes only Spark's inherited Ultra flags.
        let (off_args, off_marker) = merge_arguments(&ultra_args, Some(&marker), false);
        assert!(off_args.contains("--remote-debugging-port=9222"));
        assert!(!off_args.contains(ULTRA_RENDERER_LIMIT_FLAG));
        assert!(!off_args.contains(ULTRA_JS_HEAP_FLAG));
        assert!(off_marker.is_empty());
    }

    #[test]
    fn ultra_preference_roundtrips_and_defaults_to_false() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!load(dir.path()));
        save(dir.path(), true).unwrap();
        assert!(load(dir.path()));
        save(dir.path(), false).unwrap();
        assert!(!load(dir.path()));
    }
}
