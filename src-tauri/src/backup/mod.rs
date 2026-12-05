mod credentials;
pub use credentials::migrate_legacy_secrets;
pub mod bookmark_export;
pub mod crypto;
pub mod device;
pub mod encryption;
pub mod extensions_restore;
pub mod files;
pub mod gdrive_webview;
pub mod github;
pub mod github_backup;
pub mod local;
pub mod merge;
pub mod migrate;
pub mod model;
pub mod nextcloud;
pub mod service;
pub mod sync;
pub mod sync_filter;
pub mod sync_options;
pub mod sync_versions;
pub mod validation;
pub mod vault_policy;

#[cfg(test)]
mod integrity_tests;
#[cfg(test)]
mod legacy_tests;
#[cfg(test)]
mod regression_tests;
#[cfg(test)]
mod selective_tests;
#[cfg(test)]
mod tests;
