use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

/// Each attempt owns its deadline. A delayed UI callback from an expired attempt cannot stop downloads.
#[derive(Clone)]
pub(crate) struct Deadline {
    end: Instant,
    cancelled: Arc<AtomicBool>,
}
impl Deadline {
    pub fn new(duration: Duration) -> Self {
        Self {
            end: Instant::now() + duration,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
    pub fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) || Instant::now() >= self.end {
            return Err("shutdown.persist_timeout".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_reaches_queued_callbacks_but_not_the_next_attempt() {
        let deadline = Deadline::new(Duration::from_secs(60));
        let queued = deadline.clone();
        deadline.cancel();
        assert!(queued.check().is_err());
        assert!(Deadline::new(Duration::ZERO).check().is_err());
        assert!(Deadline::new(Duration::from_secs(60)).check().is_ok());
    }
}
