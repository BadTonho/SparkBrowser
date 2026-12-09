use super::{
    model::*,
    validation::{page_url, tab_url},
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct MergePlan {
    pub data: BackupData,
    pub added: BTreeMap<String, usize>,
    /// Local rows deleted by replace mode, per kind (empty when merging).
    pub removed: BTreeMap<String, usize>,
    /// Groups whose local rows are wiped before the merged rows are written.
    pub replaced: Vec<RestoreGroup>,
    pub skipped: Vec<BackupConflict>,
    pub next_tab_counter: u64,
}
/// Keeps only the data groups the user picked; preference groups live outside `BackupData`.
pub fn select(data: &BackupData, options: &RestoreOptions) -> BackupData {
    let mut selected = data.clone();
    if !options.has(RestoreGroup::Workspaces) {
        selected.workspaces.clear();
        selected.tabs.clear();
        selected.split_layouts.clear();
    }
    clear(
        &mut selected,
        &RestoreGroup::DATA
            .into_iter()
            .filter(|group| !options.has(*group))
            .collect::<Vec<_>>(),
    );
    selected
}
fn clear(data: &mut BackupData, groups: &[RestoreGroup]) {
    for group in groups {
        match group {
            RestoreGroup::Bookmarks => {
                data.bookmarks.folders.clear();
                data.bookmarks.bookmarks.clear();
            }
            RestoreGroup::Sessions => data.sessions.clear(),
            RestoreGroup::Notes => data.notes.clear(),
            RestoreGroup::SiteSearch => data.site_search.clear(),
            RestoreGroup::Privacy => data.site_protections.clear(),
            RestoreGroup::History => data.history.clear(),
            RestoreGroup::Extensions => data.extensions.clear(),
            RestoreGroup::Vault => data.vault = None,
            _ => {}
        }
    }
}
pub fn counts(d: &BackupData) -> BTreeMap<String, usize> {
    [
        ("workspaces", d.workspaces.len()),
        ("folders", d.bookmarks.folders.len()),
        ("bookmarks", d.bookmarks.bookmarks.len()),
        ("sessions", d.sessions.len()),
        ("notes", d.notes.len()),
        ("site_search", d.site_search.len()),
        ("tabs", d.tabs.len()),
        ("split_layouts", d.split_layouts.len()),
        ("site_protections", d.site_protections.len()),
        ("history", d.history.len()),
        ("extensions", d.extensions.len()),
        (
            "vault_entries",
            d.vault.as_ref().map_or(0, |v| v.entries.len()),
        ),
        (
            "vault_records",
            d.vault.as_ref().map_or(0, |v| v.records.len()),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}
/// How an incoming copy of the vault relates to the one here.
#[derive(Debug, PartialEq, Eq)]
enum VaultRelation {
    /// The same vault with the same key: entries merge one by one.
    Same,
    /// The same vault with a newer key (it was rotated elsewhere), endorsed by the key here: the
    /// incoming copy replaces this one.
    Newer,
    /// Claims a newer key of this vault, but the key here never endorsed it (forged, or this copy was
    /// not opened since endorsements exist): this one is kept.
    Unverified,
    /// The same vault with an older key: never taken back, so a rotated key cannot be undone by a
    /// computer or a file that still has the old one.
    Older,
    /// Another vault, or two keys of one vault rotated apart: this one is kept.
    Different,
}

fn vault_relation(current: &str, incoming: &str) -> VaultRelation {
    use crate::vault::crypto::{identity, Header};
    if current == incoming {
        return VaultRelation::Same;
    }
    let (Ok(here), Ok(there)) = (
        serde_json::from_str::<Header>(current),
        serde_json::from_str::<Header>(incoming),
    ) else {
        return VaultRelation::Different;
    };
    if identity(&here) != identity(&there) {
        return VaultRelation::Different;
    }
    match there.generation.cmp(&here.generation) {
        std::cmp::Ordering::Greater if crate::vault::crypto::endorses(&here, &there) => {
            VaultRelation::Newer
        }
        std::cmp::Ordering::Greater => VaultRelation::Unverified,
        std::cmp::Ordering::Less => VaultRelation::Older,
        std::cmp::Ordering::Equal if here.recovery == there.recovery => VaultRelation::Same,
        std::cmp::Ordering::Equal => VaultRelation::Different,
    }
}

fn skip(rows: &mut Vec<BackupConflict>, kind: &str, key: &str, reason: &str) {
    rows.push(BackupConflict {
        kind: kind.into(),
        key: key.into(),
        reason: reason.into(),
    });
}
fn page_key(
    session: &crate::database::saved_sessions_repo::SavedSession,
) -> Vec<(String, String, bool, bool)> {
    session
        .pages
        .iter()
        .map(|page| {
            (
                page.title.clone(),
                page.url.clone(),
                page.is_pinned,
                page.is_selected,
            )
        })
        .collect()
}
pub fn plan(
    current: &BackupData,
    incoming: &BackupData,
    token: &str,
    counter: u64,
) -> Result<MergePlan, String> {
    plan_with(
        current,
        incoming,
        token,
        counter,
        &RestoreOptions::default(),
    )
}
pub fn plan_with(
    current: &BackupData,
    incoming: &BackupData,
    token: &str,
    counter: u64,
    options: &RestoreOptions,
) -> Result<MergePlan, String> {
    options.validate()?;
    let incoming = select(incoming, options);
    let replaced: Vec<_> = if options.mode == RestoreMode::Replace {
        RestoreGroup::REPLACEABLE
            .into_iter()
            .filter(|group| options.has(*group))
            .collect()
    } else {
        Vec::new()
    };
    // Replacing merges the incoming rows into an emptied group, so nothing local survives or collides.
    let mut base = current.clone();
    clear(&mut base, &replaced);
    let mut plan = merge_into(&base, &incoming, token, counter)?;
    let before = counts(current);
    let mut cleared = counts(&base);
    for (kind, total) in &mut cleared {
        *total = before[kind] - *total;
    }
    plan.removed = cleared.into_iter().filter(|(_, n)| *n > 0).collect();
    plan.replaced = replaced;
    Ok(plan)
}
fn merge_into(
    current: &BackupData,
    incoming: &BackupData,
    token: &str,
    mut counter: u64,
) -> Result<MergePlan, String> {
    let mut merged = current.clone();
    let before = counts(current);
    let mut skipped = Vec::new();
    let mut workspace_names: HashMap<_, _> = current
        .workspaces
        .iter()
        .map(|v| (v.name.trim().to_lowercase(), v.id.clone()))
        .collect();
    let mut workspace_ids: HashSet<_> = current.workspaces.iter().map(|v| v.id.clone()).collect();
    let mut workspace_map = HashMap::new();
    let mut new_workspaces = HashSet::new();
    for (index, ws) in incoming.workspaces.iter().enumerate() {
        let name = ws.name.trim().to_lowercase();
        let id = if let Some(existing) = workspace_names.get(&name) {
            skip(&mut skipped, "workspaces", &ws.name, "existing");
            existing.clone()
        } else {
            let mut item = ws.clone();
            item.id = format!("import-{token}-{index}");
            while workspace_ids.contains(&item.id) {
                item.id.push('x');
            }
            let id = item.id.clone();
            new_workspaces.insert(id.clone());
            workspace_ids.insert(id.clone());
            workspace_names.insert(name, id.clone());
            merged.workspaces.push(item);
            id
        };
        workspace_map.insert(ws.id.clone(), id);
    }
    let mut folder_names: HashMap<_, _> = current
        .bookmarks
        .folders
        .iter()
        .map(|v| (v.name.trim().to_lowercase(), v.id))
        .collect();
    let mut folder_map = HashMap::new();
    let mut folder_id = merged
        .bookmarks
        .folders
        .iter()
        .map(|v| v.id)
        .max()
        .unwrap_or(0)
        + 1;
    for folder in &incoming.bookmarks.folders {
        let name = folder.name.trim().to_lowercase();
        let id = if let Some(existing) = folder_names.get(&name) {
            skip(&mut skipped, "folders", &folder.name, "existing");
            *existing
        } else {
            let mut item = folder.clone();
            item.id = folder_id;
            folder_names.insert(name, folder_id);
            folder_id += 1;
            merged.bookmarks.folders.push(item);
            folder_id - 1
        };
        folder_map.insert(folder.id, id);
    }
    let mut bookmark_urls: HashSet<_> = merged
        .bookmarks
        .bookmarks
        .iter()
        .map(|v| page_url(&v.url).unwrap_or_else(|_| v.url.clone()))
        .collect();
    let mut bookmark_id = merged
        .bookmarks
        .bookmarks
        .iter()
        .map(|v| v.id)
        .max()
        .unwrap_or(0)
        + 1;
    for item in &incoming.bookmarks.bookmarks {
        let url = page_url(&item.url)?;
        if !bookmark_urls.insert(url.clone()) {
            skip(&mut skipped, "bookmarks", &url, "existing");
            continue;
        }
        let mut item = item.clone();
        item.id = bookmark_id;
        bookmark_id += 1;
        item.url = url;
        item.folder_id = item.folder_id.and_then(|id| folder_map.get(&id).copied());
        merged.bookmarks.bookmarks.push(item);
    }
    let mut note_urls: HashSet<_> = merged.notes.iter().map(|n| n.url.clone()).collect();
    for note in &incoming.notes {
        let url = crate::database::notes_repo::normalize(&note.url)?;
        if !note_urls.insert(url.clone()) {
            skip(&mut skipped, "notes", &url, "existing");
            continue;
        }
        let mut note = note.clone();
        note.url = url;
        merged.notes.push(note);
    }
    let mut keywords: HashSet<_> = merged
        .site_search
        .iter()
        .map(|n| n.keyword.to_lowercase())
        .collect();
    for search in &incoming.site_search {
        if !keywords.insert(search.keyword.to_lowercase()) {
            skip(&mut skipped, "site_search", &search.keyword, "existing");
            continue;
        }
        merged.site_search.push(search.clone());
    }
    let mut session_id = merged.sessions.iter().map(|v| v.id).max().unwrap_or(0) + 1;
    let mut page_sets: HashSet<_> = current.sessions.iter().map(page_key).collect();
    let mut session_names: HashSet<_> = current
        .sessions
        .iter()
        .map(|s| s.name.to_lowercase())
        .collect();
    let mut suffixes: HashMap<String, usize> = HashMap::new();
    for session in &incoming.sessions {
        if !page_sets.insert(page_key(session)) {
            skip(&mut skipped, "sessions", &session.name, "identical");
            continue;
        }
        let mut item = session.clone();
        item.id = session_id;
        session_id += 1;
        let base = item.name.trim().to_string();
        let mut suffix = *suffixes.get(&base.to_lowercase()).unwrap_or(&2);
        while session_names.contains(&item.name.to_lowercase()) {
            let tail = format!(" ({suffix})");
            item.name = base
                .chars()
                .take(100 - tail.chars().count())
                .collect::<String>()
                + &tail;
            suffix += 1;
        }
        suffixes.insert(base.to_lowercase(), suffix);
        session_names.insert(item.name.to_lowercase());
        merged.sessions.push(item);
    }
    // Map occurrences, not a URL set: deliberate duplicate tabs remain duplicates.
    let mut occurrences: HashMap<(String, String), Vec<String>> = HashMap::new();
    for tab in &current.tabs {
        occurrences
            .entry((
                tab.workspace_id.clone(),
                tab_url(&tab.url).unwrap_or_else(|_| tab.url.clone()),
            ))
            .or_default()
            .push(tab.id.clone());
    }
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    let mut tab_map = HashMap::new();
    let mut ids: HashSet<_> = current
        .tabs
        .iter()
        .chain(&incoming.tabs)
        .map(|t| t.id.clone())
        .collect();
    for tab in &incoming.tabs {
        let workspace = workspace_map
            .get(&tab.workspace_id)
            .ok_or("backup.invalid_workspace")?
            .clone();
        let url = tab_url(&tab.url)?;
        let key = (workspace.clone(), url.clone());
        let occurrence = seen.entry(key.clone()).or_default();
        if let Some(id) = occurrences.get(&key).and_then(|v| v.get(*occurrence)) {
            tab_map.insert(tab.id.clone(), id.clone());
            skip(&mut skipped, "tabs", &url, "existing");
        } else {
            let id = loop {
                let id = format!("tab-{counter}");
                counter = counter.checked_add(1).ok_or("backup.id_limit")?;
                if ids.insert(id.clone()) {
                    break id;
                }
            };
            let mut item = tab.clone();
            item.id = id.clone();
            item.workspace_id = workspace;
            item.url = url;
            item.is_active = false;
            tab_map.insert(tab.id.clone(), id);
            merged.tabs.push(item);
        }
        *occurrence += 1;
    }
    for layout in &incoming.split_layouts {
        let workspace = workspace_map
            .get(&layout.workspace_id)
            .ok_or("backup.invalid_workspace")?;
        if !new_workspaces.contains(workspace)
            || merged
                .split_layouts
                .iter()
                .any(|l| &l.workspace_id == workspace)
        {
            skip(&mut skipped, "split_layouts", workspace, "existing");
            continue;
        }
        let mut item = layout.clone();
        item.normalize(
            &incoming
                .tabs
                .iter()
                .map(super::model::BackupTab::tab)
                .collect::<Vec<_>>(),
        );
        for id in item.left_tab_ids.iter_mut().chain(&mut item.right_tab_ids) {
            *id = tab_map.get(id).ok_or("backup.invalid_split")?.clone();
        }
        item.workspace_id = workspace.clone();
        item.left_tab_id = tab_map
            .get(&layout.left_tab_id)
            .ok_or("backup.invalid_split")?
            .clone();
        item.right_tab_id = tab_map
            .get(&layout.right_tab_id)
            .ok_or("backup.invalid_split")?
            .clone();
        item.focused_tab_id = tab_map
            .get(&layout.focused_tab_id)
            .ok_or("backup.invalid_split")?
            .clone();
        merged.split_layouts.push(item);
    }
    for (host, protection) in &incoming.site_protections {
        if merged.site_protections.contains_key(host) {
            skip(&mut skipped, "site_protections", host, "existing");
        } else {
            merged
                .site_protections
                .insert(host.clone(), protection.clone());
        }
    }
    let mut history_keys: HashSet<(String, i64)> = merged
        .history
        .iter()
        .map(|entry| (entry.url.clone(), entry.visited_at))
        .collect();
    for entry in &incoming.history {
        let Ok(url) = page_url(&entry.url) else {
            continue;
        };
        if !history_keys.insert((url.clone(), entry.visited_at)) {
            skip(&mut skipped, "history", &url, "existing");
            continue;
        }
        merged.history.push(BackupHistoryEntry {
            title: entry.title.clone(),
            url,
            visited_at: entry.visited_at,
        });
    }
    merged.history.sort_by(|a, b| {
        b.visited_at
            .cmp(&a.visited_at)
            .then_with(|| a.url.cmp(&b.url))
    });
    let mut ext_ids: HashSet<String> = merged.extensions.iter().map(|e| e.id.clone()).collect();
    for ext in &incoming.extensions {
        if !ext_ids.insert(ext.id.clone()) {
            skip(&mut skipped, "extensions", &ext.name, "existing");
            continue;
        }
        merged.extensions.push(ext.clone());
    }
    if let Some(inc_vault) = &incoming.vault {
        let relation = merged
            .vault
            .as_ref()
            .map(|cur_vault| vault_relation(&cur_vault.header, &inc_vault.header));
        match &mut merged.vault {
            None => merged.vault = Some(inc_vault.clone()),
            Some(cur_vault) if relation == Some(VaultRelation::Newer) => {
                // Rotated elsewhere: what is here is encrypted with the old key and cannot join the new
                // one. Items only this copy has are lost, and listed as such in the review.
                let kept: HashSet<&str> = inc_vault
                    .entries
                    .iter()
                    .map(|entry| entry.id.as_str())
                    .chain(inc_vault.records.iter().map(|rec| rec.id.as_str()))
                    .collect();
                for entry in &cur_vault.entries {
                    if !kept.contains(entry.id.as_str()) {
                        skip(
                            &mut skipped,
                            "vault_entries",
                            &entry.id,
                            "older_key_replaced",
                        );
                    }
                }
                for rec in &cur_vault.records {
                    if !kept.contains(rec.id.as_str()) {
                        skip(&mut skipped, "vault_records", &rec.id, "older_key_replaced");
                    }
                }
                *cur_vault = inc_vault.clone();
            }
            Some(_) if relation == Some(VaultRelation::Older) => {
                skip(&mut skipped, "vault_entries", "vault", "older_key");
            }
            Some(_) if relation == Some(VaultRelation::Unverified) => {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "backup",
                    "a copy of the vault with a newer key was not taken: the key on this computer did not endorse it",
                    "",
                );
                skip(&mut skipped, "vault_entries", "vault", "unverified_key");
            }
            Some(cur_vault) if relation == Some(VaultRelation::Same) => {
                let mut entry_pos: HashMap<String, usize> = cur_vault
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| (e.id.clone(), i))
                    .collect();
                for entry in &inc_vault.entries {
                    if let Some(&idx) = entry_pos.get(&entry.id) {
                        if entry.updated_at > cur_vault.entries[idx].updated_at {
                            cur_vault.entries[idx] = entry.clone();
                        } else {
                            skip(&mut skipped, "vault_entries", &entry.id, "existing");
                        }
                    } else {
                        entry_pos.insert(entry.id.clone(), cur_vault.entries.len());
                        cur_vault.entries.push(entry.clone());
                    }
                }
                let mut record_pos: HashMap<String, usize> = cur_vault
                    .records
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (r.id.clone(), i))
                    .collect();
                for rec in &inc_vault.records {
                    if let Some(&idx) = record_pos.get(&rec.id) {
                        if rec.updated_at > cur_vault.records[idx].updated_at {
                            cur_vault.records[idx] = rec.clone();
                        } else {
                            skip(&mut skipped, "vault_records", &rec.id, "existing");
                        }
                    } else {
                        record_pos.insert(rec.id.clone(), cur_vault.records.len());
                        cur_vault.records.push(rec.clone());
                    }
                }
            }
            Some(_) => {
                skip(&mut skipped, "vault_entries", "vault", "different_vault");
            }
        }
    }
    let added = counts(&merged)
        .into_iter()
        .map(|(k, v)| {
            // A vault replaced by a newer key may hold fewer items: those are listed as skipped.
            let delta = v.saturating_sub(before[&k]);
            (k, delta)
        })
        .collect();
    Ok(MergePlan {
        data: merged,
        added,
        removed: BTreeMap::new(),
        replaced: Vec::new(),
        skipped,
        next_tab_counter: counter,
    })
}

#[cfg(test)]
mod vault_rotation_tests {
    use super::*;
    use crate::vault::crypto;

    fn data(vault: Option<BackupVault>) -> BackupData {
        let mut data: BackupData = serde_json::from_value(serde_json::json!({
            "bookmarks": { "bookmarks": [], "folders": [] }, "workspaces": [], "sessions": [],
            "notes": [], "site_search": [], "tabs": [], "split_layouts": []
        }))
        .unwrap();
        data.vault = vault;
        data
    }

    fn vault(header: &crypto::Header, ids: &[&str]) -> BackupVault {
        BackupVault {
            header: serde_json::to_string(header).unwrap(),
            auto_lock_minutes: 5,
            require_hello: false,
            entries: ids
                .iter()
                .map(|id| BackupVaultEntry {
                    id: id.to_string(),
                    blob: "AAAA".into(),
                    updated_at: 1,
                })
                .collect(),
            records: Vec::new(),
        }
    }

    fn merged(here: &BackupVault, there: &BackupVault) -> (BackupVault, Vec<BackupConflict>) {
        let plan = plan(
            &data(Some(here.clone())),
            &data(Some(there.clone())),
            "t",
            0,
        )
        .unwrap();
        (plan.data.vault.unwrap(), plan.skipped)
    }

    fn ids(vault: &BackupVault) -> Vec<&str> {
        vault
            .entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect()
    }

    #[test]
    fn a_rotated_key_wins_and_an_old_key_never_comes_back() {
        let (old, old_key, _) = crypto::create(Some("correct horse battery"), None).unwrap();
        let (new, _, _) =
            crypto::rotate(&old, &old_key, Some("a brand new password"), None).unwrap();
        assert_eq!(crypto::identity(&new), crypto::identity(&old));
        // A computer with the old key takes the rotated vault; what only it had is listed as lost.
        let (result, skipped) =
            merged(&vault(&old, &["a", "only-here"]), &vault(&new, &["a", "b"]));
        assert_eq!(result.header, serde_json::to_string(&new).unwrap());
        assert_eq!(ids(&result), ["a", "b"]);
        assert!(skipped
            .iter()
            .any(|row| row.key == "only-here" && row.reason == "older_key_replaced"));
        // The rotated computer never takes the old key back, from a file or another computer.
        let (result, skipped) = merged(&vault(&new, &["a"]), &vault(&old, &["a", "x"]));
        assert_eq!(result.header, serde_json::to_string(&new).unwrap());
        assert_eq!(ids(&result), ["a"]);
        assert!(skipped.iter().any(|row| row.reason == "older_key"));
        // Two rotations made apart from the same key are kept apart, and so is another vault.
        let (apart, _, _) =
            crypto::rotate(&old, &old_key, Some("another long password"), None).unwrap();
        let (unrelated, _, _) = crypto::create(Some("correct horse battery"), None).unwrap();
        for there in [apart, unrelated] {
            let (result, skipped) = merged(&vault(&new, &["a"]), &vault(&there, &["z"]));
            assert_eq!(result.header, serde_json::to_string(&new).unwrap());
            assert!(skipped.iter().any(|row| row.reason == "different_vault"));
        }
        // The same key still merges item by item.
        let (result, _) = merged(&vault(&new, &["a"]), &vault(&new, &["a", "c"]));
        assert_eq!(ids(&result), ["a", "c"]);
    }

    #[test]
    fn a_newer_key_the_key_here_never_endorsed_is_refused() {
        let (old, old_key, _) = crypto::create(Some("correct horse battery"), None).unwrap();
        // Someone with the backup password but not the vault key makes a "newer" copy of this vault.
        let (mut forged, _, _) = crypto::create(Some("attacker password!"), None).unwrap();
        forged.lineage = Some(crypto::identity(&old));
        forged.generation = 1;
        let (result, skipped) = merged(&vault(&old, &["a"]), &vault(&forged, &["x"]));
        assert_eq!(result.header, serde_json::to_string(&old).unwrap());
        assert_eq!(ids(&result), ["a"], "nothing here is lost");
        assert!(skipped.iter().any(|row| row.reason == "unverified_key"));
        // A copy here written before headers were signed takes a real rotation only once it is.
        let mut legacy = old.clone();
        legacy.signing_key = None;
        legacy.signature = None;
        let (new, _, _) =
            crypto::rotate(&old, &old_key, Some("a brand new password"), None).unwrap();
        let (result, _) = merged(&vault(&legacy, &["a"]), &vault(&new, &["b"]));
        assert_eq!(ids(&result), ["a"]);
        let signed = crypto::ensure_signed(&legacy, &old_key).unwrap().unwrap();
        let (result, _) = merged(&vault(&signed, &["a"]), &vault(&new, &["b"]));
        assert_eq!(ids(&result), ["b"]);
    }
}
