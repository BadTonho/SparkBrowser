//! One bounded renderer sample shared by all windows. No session lock crosses a UI call.
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::get_process_working_set_bytes;
#[cfg(windows)]
use windows::measure;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::measure;

pub type Readings = HashMap<String, u64>;
#[derive(Default)]
pub struct Sampler(crate::sync::Mutex<Option<Sample>>);
struct Sample {
    ids: Vec<String>,
    started: Instant,
    reading: Arc<tokio::sync::OnceCell<Result<Readings, String>>>,
}
impl Sampler {
    pub async fn read(&self, app: &tauri::AppHandle, ids: Vec<String>) -> Result<Readings, String> {
        if ids.is_empty() {
            return Ok(Readings::new());
        }
        let cell = {
            let mut last = self.0.guard();
            if last
                .as_ref()
                .is_none_or(|v| v.ids != ids || v.started.elapsed() >= Duration::from_secs(1))
            {
                *last = Some(Sample {
                    ids: ids.clone(),
                    started: Instant::now(),
                    reading: Arc::default(),
                });
            }
            last.as_ref()
                .ok_or("Tab memory: sample missing")?
                .reading
                .clone()
        };
        cell.get_or_init(|| async {
            tokio::time::timeout(Duration::from_millis(750), measure(app, &ids))
                .await
                .map_err(|_| "Tab memory: global measurement timeout".to_owned())?
        })
        .await
        .clone()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
async fn measure(_: &tauri::AppHandle, _: &[String]) -> Result<Readings, String> {
    Ok(Readings::new())
}

#[cfg(any(target_os = "linux", test))]
fn distribute(ids: &[String], total: u64) -> Readings {
    let count = ids.len().max(1) as u64;
    ids.iter()
        .enumerate()
        .map(|(i, id)| {
            (
                id.clone(),
                total / count + u64::from((i as u64) < total % count),
            )
        })
        .collect()
}
#[cfg(test)]
#[test]
fn linux_shares_the_total_once_across_all_workspaces() {
    let ids = ["a".into(), "b".into(), "c".into()];
    let sample = distribute(&ids, 1000);
    assert_eq!(sample.values().sum::<u64>(), 1000);
    assert_eq!(sample["c"], 333);
}
#[cfg(any(windows, test))]
fn associated_resident_tab_count(
    target: &str,
    resident_sources: &[String],
    main_frame_sources: &[String],
) -> Option<usize> {
    if !main_frame_sources.iter().any(|source| source == target) {
        return None;
    }
    Some(
        resident_sources
            .iter()
            .filter(|source| main_frame_sources.iter().any(|frame| frame == *source))
            .count()
            .max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::associated_resident_tab_count;

    #[test]
    fn memory_lookup_only_matches_frames_for_the_requested_tab() {
        let resident = vec![
            "https://video.example/watch".into(),
            "spark://newtab".into(),
        ];
        let video_frames = vec!["https://video.example/watch".into()];
        assert_eq!(
            associated_resident_tab_count("https://video.example/watch", &resident, &video_frames),
            Some(1)
        );
        assert_eq!(
            associated_resident_tab_count("spark://newtab", &resident, &video_frames),
            None
        );
    }

    #[test]
    fn shared_renderer_memory_is_split_between_its_resident_tabs() {
        let same_site_tabs = vec![
            "https://video.example/watch/one".into(),
            "https://video.example/watch/two".into(),
            "https://other.example/".into(),
        ];
        let shared_renderer_frames = vec![
            "https://video.example/watch/one".into(),
            "https://video.example/watch/two".into(),
        ];
        assert_eq!(
            associated_resident_tab_count(
                "https://video.example/watch/one",
                &same_site_tabs,
                &shared_renderer_frames,
            ),
            Some(2)
        );
    }
}
