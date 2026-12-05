//! The password vault locks itself once it has been idle for the time chosen in Settings, and when
//! the computer's session is locked (looked at only while the vault is open).
use crate::{autofill, error_log, security, vault};
use tauri::{AppHandle, Manager};

pub fn watch(vault_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(vault::system_lock::CHECK_EVERY).await;
            let service = vault_handle.state::<vault::service::VaultService>();
            let now = std::time::Instant::now();
            let locked = if service.lock_if_idle(now) {
                true
            } else if service.is_unlocked(now)
                && vault::system_lock::session_is_locked().await
                && service.lock()
            {
                error_log::report(
                    error_log::Level::Info,
                    "vault",
                    "the vault was locked because the computer was locked",
                    "",
                );
                true
            } else {
                false
            };
            if locked {
                if let Some(autofill) = vault_handle.try_state::<autofill::AutofillService>() {
                    autofill.clear_all();
                }
                error_log::ignored(security::emit_shell(&vault_handle, "vault-locked", ()));
            }
        }
    });
}
