//! The unlocked state of the vault: the data key (memory only), the idle timer and the brake on
//! wrong guesses. The key is never written anywhere; closing the browser locks the vault.
use super::crypto::Key;
use super::model::DEFAULT_AUTO_LOCK_MINUTES;
use crate::sync::{Mutex, MutexGuard};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

struct Inner {
    key: Option<Key>,
    last_activity: Instant,
    last_wall_activity: SystemTime,
    auto_lock: Duration,
    failures: u32,
    blocked_until: Option<Instant>,
    /// The master password last typed to create, open or change the vault was weak (see `strength`).
    /// Only known once it was typed in this session; a vault opened with Windows Hello says nothing.
    weak_password: bool,
    /// The entry the person last proved who they are for (to see it), and when. Copying its password
    /// by id is allowed for [`REVEAL_GRANT`] after that, and for no other entry.
    revealed: Option<(String, Instant)>,
}

/// How long copying the password of an entry just shown is allowed without a new proof. The same as
/// the time the interface keeps an entry open while the person is away.
pub const REVEAL_GRANT: Duration = Duration::from_secs(5 * 60);

/// The vault in memory. A clone shares the same state; [`VaultService::passive`] gives one whose use
/// does not count as activity of the person.
#[derive(Clone)]
pub struct VaultService {
    inner: Arc<Mutex<Inner>>,
    /// Whether taking the key postpones the idle lock. Off for work a web page can start by itself
    /// (autofill suggestions, looking at a submitted form), so no page keeps the vault open.
    renews: bool,
}

impl Default for VaultService {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                key: None,
                last_activity: Instant::now(),
                last_wall_activity: SystemTime::now(),
                auto_lock: minutes(DEFAULT_AUTO_LOCK_MINUTES),
                failures: 0,
                blocked_until: None,
                weak_password: false,
                revealed: None,
            })),
            renews: true,
        }
    }
}

fn minutes(value: u32) -> Duration {
    Duration::from_secs(u64::from(value) * 60)
}

impl VaultService {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        // A panic elsewhere must not leave the vault stuck open or unusable.
        self.inner.guard()
    }

    /// The same vault, but taking the key through it never postpones the idle lock.
    pub fn passive(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            renews: false,
        }
    }

    /// Locks the vault if it has been idle for longer than the configured time.
    /// Checks both monotonic `Instant` and wall-clock `SystemTime` so OS sleep/suspend counts on Linux.
    fn expire(inner: &mut Inner, now: Instant) -> bool {
        let idle_monotonic = now.saturating_duration_since(inner.last_activity);
        let idle_wall = SystemTime::now()
            .duration_since(inner.last_wall_activity)
            .unwrap_or_default();
        if inner.key.is_some()
            && (idle_monotonic >= inner.auto_lock || idle_wall >= inner.auto_lock)
        {
            inner.key = None;
            inner.revealed = None;
            return true;
        }
        false
    }

    pub fn unlock(&self, key: Key, now: Instant) {
        let mut inner = self.inner();
        inner.key = Some(key);
        inner.last_activity = now;
        inner.last_wall_activity = SystemTime::now();
        inner.failures = 0;
        inner.blocked_until = None;
        inner.revealed = None;
    }

    /// Remembers whether the master password just typed is weak; `None` when the vault has none.
    pub fn note_password(&self, password: Option<&str>) {
        self.inner().weak_password = password.is_some_and(super::strength::is_weak);
    }

    pub fn weak_password(&self) -> bool {
        self.inner().weak_password
    }

    /// Returns true when the vault was open.
    pub fn lock(&self) -> bool {
        let mut inner = self.inner();
        inner.revealed = None;
        inner.key.take().is_some()
    }

    /// The key for an operation, which also counts as activity (unless this is a [`passive`] handle).
    /// Err when locked (or just timed out).
    ///
    /// [`passive`]: VaultService::passive
    pub fn key(&self, now: Instant) -> Result<Key, String> {
        let mut inner = self.inner();
        Self::expire(&mut inner, now);
        match &inner.key {
            Some(key) => {
                let key = key.clone();
                if self.renews {
                    inner.last_activity = now;
                    inner.last_wall_activity = SystemTime::now();
                }
                Ok(key)
            }
            None => Err("vault.locked".into()),
        }
    }

    /// Records that the person just proved who they are to see the entry `id`.
    pub fn grant_reveal(&self, id: &str, now: Instant) {
        self.inner().revealed = Some((id.to_string(), now));
    }

    /// Whether the entry `id` was shown after a proof less than [`REVEAL_GRANT`] ago, in this unlock.
    pub fn reveal_granted(&self, id: &str, now: Instant) -> bool {
        let mut inner = self.inner();
        Self::expire(&mut inner, now);
        inner.key.is_some()
            && inner.revealed.as_ref().is_some_and(|(granted, at)| {
                granted == id && now.saturating_duration_since(*at) < REVEAL_GRANT
            })
    }

    pub fn is_unlocked(&self, now: Instant) -> bool {
        let mut inner = self.inner();
        Self::expire(&mut inner, now);
        inner.key.is_some()
    }

    /// Called by the background timer. Returns true when this call locked the vault.
    pub fn lock_if_idle(&self, now: Instant) -> bool {
        Self::expire(&mut self.inner(), now)
    }

    pub fn set_auto_lock_minutes(&self, value: u32) {
        self.inner().auto_lock = minutes(value);
    }

    /// Err(seconds to wait) while the brake on wrong guesses is on.
    pub fn check_attempt(&self, now: Instant) -> Result<(), u64> {
        match self.inner().blocked_until {
            Some(until) if until > now => Err((until - now).as_secs() + 1),
            _ => Ok(()),
        }
    }

    pub fn retry_after_seconds(&self, now: Instant) -> u64 {
        self.check_attempt(now).err().unwrap_or(0)
    }

    pub fn failure(&self, now: Instant) {
        let mut inner = self.inner();
        inner.failures = inner.failures.saturating_add(1);
        if let Some(delay) = crate::brake::delay_after(inner.failures) {
            inner.blocked_until = Some(now + Duration::from_secs(delay));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::crypto;

    fn key() -> Key {
        crypto::create(Some("correct horse battery"), None)
            .unwrap()
            .1
    }

    #[test]
    fn it_starts_locked_and_locks_on_request() {
        let service = VaultService::default();
        let now = Instant::now();
        assert!(!service.is_unlocked(now));
        assert_eq!(service.key(now).err().as_deref(), Some("vault.locked"));
        service.unlock(key(), now);
        assert!(service.is_unlocked(now));
        assert!(service.key(now).is_ok());
        assert!(service.lock());
        assert!(!service.lock(), "already locked");
        assert!(service.key(now).is_err());
    }

    #[test]
    fn the_vault_locks_itself_after_the_idle_time_and_activity_postpones_it() {
        let service = VaultService::default();
        let start = Instant::now();
        service.set_auto_lock_minutes(1);
        service.unlock(key(), start);
        // Using the vault resets the clock.
        assert!(service.key(start + Duration::from_secs(50)).is_ok());
        assert!(!service.lock_if_idle(start + Duration::from_secs(100)));
        assert!(service.is_unlocked(start + Duration::from_secs(100)));
        // 60 seconds without use locks it, both when asked and by the timer.
        assert!(service.key(start + Duration::from_secs(120)).is_err());
        assert!(!service.is_unlocked(start + Duration::from_secs(120)));
        service.unlock(key(), start);
        assert!(service.lock_if_idle(start + Duration::from_secs(61)));
        assert!(
            !service.lock_if_idle(start + Duration::from_secs(62)),
            "only reports the change once"
        );
    }

    #[test]
    fn wrong_guesses_slow_down_and_a_success_clears_the_brake() {
        let service = VaultService::default();
        let now = Instant::now();
        service.failure(now);
        service.failure(now);
        assert!(
            service.check_attempt(now).is_ok(),
            "a few honest mistakes cost nothing"
        );
        service.failure(now);
        assert!(service.check_attempt(now).is_err());
        assert!(service.check_attempt(now + Duration::from_secs(2)).is_ok());
        for _ in 0..30 {
            service.failure(now);
        }
        let wait = service.check_attempt(now).unwrap_err();
        assert!(
            wait <= crate::brake::MAX_DELAY_SECONDS + 1,
            "the delay is capped"
        );
        service.unlock(key(), now);
        assert!(service.check_attempt(now).is_ok());
        assert_eq!(service.retry_after_seconds(now), 0);
    }

    #[test]
    fn work_a_page_starts_never_keeps_the_vault_open() {
        let service = VaultService::default();
        let start = Instant::now();
        service.set_auto_lock_minutes(1);
        service.unlock(key(), start);
        let page = service.passive();
        // Suggestions asked every few seconds still see the open vault, but do not postpone the lock.
        for seconds in [10, 30, 50] {
            assert!(page.key(start + Duration::from_secs(seconds)).is_ok());
        }
        assert!(page.key(start + Duration::from_secs(61)).is_err());
        assert!(!service.is_unlocked(start + Duration::from_secs(61)));
    }

    #[test]
    fn copying_without_a_new_proof_is_allowed_only_for_the_entry_just_shown() {
        let service = VaultService::default();
        let now = Instant::now();
        service.set_auto_lock_minutes(60);
        service.unlock(key(), now);
        assert!(!service.reveal_granted("a", now), "nothing shown yet");
        service.grant_reveal("a", now);
        assert!(service.reveal_granted("a", now + Duration::from_secs(60)));
        assert!(!service.reveal_granted("b", now), "another entry");
        assert!(
            !service.reveal_granted("a", now + REVEAL_GRANT),
            "too long ago"
        );
        service.grant_reveal("a", now);
        service.lock();
        service.unlock(key(), now);
        assert!(!service.reveal_granted("a", now), "a lock forgets it");
    }
}
