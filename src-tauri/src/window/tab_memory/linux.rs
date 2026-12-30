/// The resident memory of this process's `WebKitWebProcess` children, read from /proc.
fn web_process_resident_bytes() -> Option<u64> {
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size <= 0 {
        return None;
    }
    let own = std::process::id().to_string();
    let mut total = 0u64;
    let mut found = false;
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        // "pid (comm) state ppid ..." - the name may contain spaces and parentheses.
        let Some((head, rest)) = stat.rsplit_once(") ") else {
            continue;
        };
        let parent = rest.split_whitespace().nth(1);
        if parent != Some(own.as_str()) || !head.contains("WebKitWebProces") {
            continue;
        }
        let Ok(statm) = std::fs::read_to_string(format!("/proc/{pid}/statm")) else {
            continue;
        };
        let resident: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        total += resident * page_size as u64;
        found = true;
    }
    found.then_some(total)
}

pub(super) async fn measure(
    _: &tauri::AppHandle,
    ids: &[String],
) -> Result<super::Readings, String> {
    let total = tokio::task::spawn_blocking(web_process_resident_bytes)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Tab memory: WebKit process readings unavailable")?;
    Ok(super::distribute(ids, total))
}
