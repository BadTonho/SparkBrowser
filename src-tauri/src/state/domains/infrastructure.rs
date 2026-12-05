use crate::sync::Mutex;
use rusqlite::Connection;
use std::sync::atomic::AtomicBool;

/// Domain-owned state. Storage cannot be accessed through BrowserState fields.
pub(crate) struct Infrastructure {
    startup_ready: AtomicBool,
    diagnostics: crate::state::diagnostics::Diagnostics,
    db: Mutex<Option<Connection>>,
    /// Read-only connections to the same database, once it is open.
    read_pool: std::sync::OnceLock<crate::database::read_pool::ReadPool>,
}

impl Infrastructure {
    pub(crate) fn startup_ready(&self) -> &AtomicBool {
        &self.startup_ready
    }
    pub(crate) fn diagnostics(&self) -> &crate::state::diagnostics::Diagnostics {
        &self.diagnostics
    }
    pub(crate) fn db(&self) -> &Mutex<Option<Connection>> {
        &self.db
    }
    pub(crate) fn read_pool(&self) -> Option<&crate::database::read_pool::ReadPool> {
        self.read_pool.get()
    }
    /// Sets the read-only connections up, once the database file is known and migrated.
    pub(crate) fn open_read_pool(&self, path: std::path::PathBuf) {
        if self
            .read_pool
            .set(crate::database::read_pool::ReadPool::new(path))
            .is_err()
        {
            crate::error_log::warn(
                "Infrastructure::open_read_pool: the read-only connections were already set up",
            );
        }
    }
}

impl Default for Infrastructure {
    fn default() -> Self {
        Self {
            startup_ready: AtomicBool::new(false),
            diagnostics: crate::state::diagnostics::Diagnostics::default(),
            db: Mutex::new(None),
            read_pool: std::sync::OnceLock::new(),
        }
    }
}
