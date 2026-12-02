use super::*;

pub(super) fn was_rejected(record: &DownloadRecord) -> bool {
    matches!(
        record.task.error.as_deref(),
        Some(security::BLOCKED | security::DISCARDED)
    )
}

pub(super) fn discard_record(record: &mut DownloadRecord, reason: &'static str) {
    record.task.status = "Cancelled".into();
    record.task.error = Some(reason.into());
    record.body_completed = false;
    record.risk.approved_hash = None;
    record.risk.native_kept = false;
    record.risk.publication_authorized = false;
}

pub(super) fn clean_partial(record: &DownloadRecord) {
    if !record.partial().exists() {
        return;
    }
    match files::owned_partial(record) {
        Ok(path) => crate::error_log::ignored(files::remove_partial(&path)),
        Err(error) => crate::error_log::warn(&format!(
            "Downloads: could not clean a rejected partial ({error})"
        )),
    }
}

impl DownloadManager {
    #[cfg(windows)]
    pub fn clean_rejected_download(&self, id: &str) {
        match self.record(id) {
            Ok(record) if was_rejected(&record) => clean_partial(&record),
            Ok(_) => {}
            Err(error) => crate::error_log::ignored(Err::<(), _>(error)),
        }
    }

    pub fn reject_risk(
        &self,
        app: &AppHandle,
        id: &str,
        reason: &'static str,
    ) -> Result<(), String> {
        let record = self.record(id)?;
        self.edit(app, id, true, |record| discard_record(record, reason))?;
        clean_partial(&record);
        crate::error_log::report(
            crate::error_log::Level::Info,
            "downloads",
            "Download rejected by the file-type check",
            reason,
        );
        if reason == security::BLOCKED {
            crate::error_log::ignored(crate::security::emit_shell_for_tab(
                app,
                &record.tab_id,
                "browser-error",
                reason,
            ));
        }
        Ok(())
    }

    pub fn await_confirmation(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let record = self.record(id)?;
        let waiting = self.update_saved(app, id, |task| {
            if task.status != "Cancelled" {
                task.status = security::AWAITING.into();
            }
        })?;
        if waiting.status != security::AWAITING {
            return Ok(());
        }
        crate::error_log::ignored(crate::security::emit_shell_for_tab(
            app,
            &record.tab_id,
            "download-needs-confirmation",
            id,
        ));
        crate::error_log::report(
            crate::error_log::Level::Info,
            "downloads",
            "Download waiting for a file-type decision",
            "AwaitingConfirmation",
        );
        Ok(())
    }

    pub fn publish_verified(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let record = self.record(id)?;
        if record.is_risky() {
            use security::Level;
            match app.state::<security::Policy>().get() {
                Level::Block => return Err(security::BLOCKED.into()),
                Level::Ask if !record.risk.native_kept && record.risk.approved_hash.is_none() => {
                    return Err(security::CONFIRMATION_REQUIRED.into());
                }
                Level::Ask | Level::Allow => {}
            }
        }
        self.edit(app, id, true, |record| {
            record.risk.publication_authorized = true;
            record.risk.approved_hash = None;
            record.task.status = "Finalizing".into();
        })?;
        self.complete(app, id)
    }
}
