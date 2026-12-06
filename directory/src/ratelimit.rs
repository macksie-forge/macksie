use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BUCKETS: usize = 10_000;

/// Fixed-window per-IP rate limits. Cheap, in-memory, and DDoS-tolerant:
/// no disk writes on the hot path, bounded memory, O(1) per check.
pub struct RateLimiter {
    inner: Mutex<Inner>,
    config: RateLimitConfig,
}

#[derive(Clone, Copy, Debug)]
pub struct RateLimitConfig {
    /// PUT registrations per IP per minute.
    pub registrations_per_minute: u32,
    /// GET lookups/device listings per IP per minute.
    pub lookups_per_minute: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            registrations_per_minute: 12,
            lookups_per_minute: 240,
        }
    }
}

impl RateLimitConfig {
    pub fn from_env() -> Self {
        let read = |name: &str, fallback: u32| -> u32 {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(fallback)
        };

        Self {
            registrations_per_minute: read(
                "DIRECTORY_RATE_LIMIT_REGISTRATIONS",
                Self::default().registrations_per_minute,
            ),
            lookups_per_minute: read(
                "DIRECTORY_RATE_LIMIT_LOOKUPS",
                Self::default().lookups_per_minute,
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum BucketKind {
    Registration,
    Lookup,
}

struct Bucket {
    window_start: u64,
    count: u32,
}

#[derive(Default)]
struct Inner {
    buckets: HashMap<(String, BucketKind), Bucket>,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            config,
        }
    }

    /// `Ok(())` if the request is within limits, `Err(retry_after_seconds)`
    /// if the caller must wait before retrying.
    pub fn check_registration(&self, ip: &str) -> Result<(), u64> {
        self.check(
            ip,
            BucketKind::Registration,
            self.config.registrations_per_minute,
        )
    }

    /// `Ok(())` if the request is within limits, `Err(retry_after_seconds)`
    /// if the caller must wait before retrying.
    pub fn check_lookup(&self, ip: &str) -> Result<(), u64> {
        self.check(ip, BucketKind::Lookup, self.config.lookups_per_minute)
    }

    fn check(&self, ip: &str, kind: BucketKind, limit: u32) -> Result<(), u64> {
        let now = now_unix().map_err(|_| 60_u64)?;
        self.check_at(ip, kind, limit, now)
    }

    fn check_at(&self, ip: &str, kind: BucketKind, limit: u32, now: u64) -> Result<(), u64> {
        let window = now / 60;
        let key = (ip.to_string(), kind);

        let mut inner = self.inner.lock().map_err(|_| 60_u64)?;

        if inner.buckets.len() >= MAX_BUCKETS {
            inner
                .buckets
                .retain(|_, bucket| bucket.window_start == window);
        }
        if inner.buckets.len() >= MAX_BUCKETS && !inner.buckets.contains_key(&key) {
            return Err(60 - (now % 60));
        }

        let bucket = inner.buckets.entry(key).or_insert(Bucket {
            window_start: window,
            count: 0,
        });

        if bucket.window_start != window {
            bucket.window_start = window;
            bucket.count = 0;
        }

        if bucket.count >= limit {
            return Err(60 - (now % 60));
        }

        bucket.count += 1;

        Ok(())
    }
}

fn now_unix() -> Result<u64, ()> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_up_to_the_limit_then_blocks() {
        let limiter = RateLimiter::new(RateLimitConfig {
            registrations_per_minute: 2,
            lookups_per_minute: 240,
        });

        assert!(limiter.check_registration("1.2.3.4").is_ok());
        assert!(limiter.check_registration("1.2.3.4").is_ok());
        assert!(limiter.check_registration("1.2.3.4").is_err());
        assert!(limiter.check_registration("1.2.3.4").is_err());
    }

    #[test]
    fn different_ips_do_not_share_a_bucket() {
        let limiter = RateLimiter::new(RateLimitConfig {
            registrations_per_minute: 1,
            lookups_per_minute: 240,
        });

        assert!(limiter.check_registration("1.2.3.4").is_ok());
        assert!(limiter.check_registration("1.2.3.4").is_err());
        assert!(limiter.check_registration("5.6.7.8").is_ok());
    }

    #[test]
    fn registrations_and_lookups_are_independent() {
        let limiter = RateLimiter::new(RateLimitConfig {
            registrations_per_minute: 1,
            lookups_per_minute: 1,
        });

        assert!(limiter.check_registration("9.9.9.9").is_ok());
        assert!(limiter.check_registration("9.9.9.9").is_err());
        assert!(limiter.check_lookup("9.9.9.9").is_ok());
        assert!(limiter.check_lookup("9.9.9.9").is_err());
    }

    #[test]
    fn window_rollover_allows_more_requests() {
        let limiter = RateLimiter::new(RateLimitConfig {
            registrations_per_minute: 1,
            lookups_per_minute: 240,
        });

        assert!(
            limiter
                .check_at("7.7.7.7", BucketKind::Registration, 1, 59)
                .is_ok()
        );
        assert!(
            limiter
                .check_at("7.7.7.7", BucketKind::Registration, 1, 59)
                .is_err()
        );
        assert!(
            limiter
                .check_at("7.7.7.7", BucketKind::Registration, 1, 60)
                .is_ok()
        );
    }

    #[test]
    fn source_table_fails_closed_at_the_memory_bound() {
        let limiter = RateLimiter::new(RateLimitConfig::default());
        for index in 0..MAX_BUCKETS {
            assert!(
                limiter
                    .check_at(&format!("source-{index}"), BucketKind::Lookup, 1, 120,)
                    .is_ok()
            );
        }
        assert!(
            limiter
                .check_at("overflow", BucketKind::Lookup, 1, 120)
                .is_err()
        );
        assert_eq!(
            limiter
                .inner
                .lock()
                .expect("rate limit state")
                .buckets
                .len(),
            MAX_BUCKETS
        );
    }
}
