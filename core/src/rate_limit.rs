//! Bounded per-source request limiting for the LAN listener.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_SOURCES: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RequestClass {
    Pairing,
    Upload,
    Federation,
    General,
}

impl RequestClass {
    fn allowance(self) -> u32 {
        match self {
            Self::Pairing => 20,
            Self::Upload => 30,
            Self::Federation => 120,
            Self::General => 240,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct WindowState {
    started: Instant,
    count: u32,
}

#[derive(Debug, Default)]
pub struct LanRateLimiter {
    windows: Mutex<HashMap<(IpAddr, RequestClass), WindowState>>,
}

impl LanRateLimiter {
    pub fn check(&self, source: IpAddr, class: RequestClass) -> Result<(), u64> {
        self.check_at(source, class, Instant::now())
    }

    fn check_at(&self, source: IpAddr, class: RequestClass, now: Instant) -> Result<(), u64> {
        let mut windows = self.windows.lock().map_err(|_| WINDOW.as_secs())?;
        windows.retain(|_, state| now.saturating_duration_since(state.started) < WINDOW);

        if windows.len() >= MAX_SOURCES && !windows.contains_key(&(source, class)) {
            return Err(WINDOW.as_secs());
        }

        let state = windows.entry((source, class)).or_insert(WindowState {
            started: now,
            count: 0,
        });
        let elapsed = now.saturating_duration_since(state.started);
        if elapsed >= WINDOW {
            *state = WindowState {
                started: now,
                count: 0,
            };
        }
        if state.count >= class.allowance() {
            return Err(WINDOW.saturating_sub(elapsed).as_secs().max(1));
        }
        state.count += 1;
        Ok(())
    }
}

pub fn classify_path(path: &str) -> RequestClass {
    if path.starts_with("/api/v1/pairing/") {
        RequestClass::Pairing
    } else if path == "/api/v1/files/upload" {
        RequestClass::Upload
    } else if path.starts_with("/api/v1/federation/") {
        RequestClass::Federation
    } else {
        RequestClass::General
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn pairing_is_limited_independently_per_source_and_window() {
        let limiter = LanRateLimiter::default();
        let first = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2));
        let start = Instant::now();

        for _ in 0..RequestClass::Pairing.allowance() {
            assert!(
                limiter
                    .check_at(first, RequestClass::Pairing, start)
                    .is_ok()
            );
        }
        assert!(
            limiter
                .check_at(first, RequestClass::Pairing, start)
                .is_err()
        );
        assert!(
            limiter
                .check_at(second, RequestClass::Pairing, start)
                .is_ok()
        );
        assert!(
            limiter
                .check_at(first, RequestClass::Pairing, start + WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn route_classes_are_explicit() {
        assert_eq!(
            classify_path("/api/v1/pairing/start"),
            RequestClass::Pairing
        );
        assert_eq!(classify_path("/api/v1/files/upload"), RequestClass::Upload);
        assert_eq!(
            classify_path("/api/v1/federation/kin"),
            RequestClass::Federation
        );
        assert_eq!(classify_path("/api/v1/health"), RequestClass::General);
    }

    #[test]
    fn every_class_enforces_its_own_budget() {
        let source = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7));
        let start = Instant::now();

        for class in [
            RequestClass::Pairing,
            RequestClass::Upload,
            RequestClass::Federation,
            RequestClass::General,
        ] {
            let limiter = LanRateLimiter::default();
            for _ in 0..class.allowance() {
                assert!(limiter.check_at(source, class, start).is_ok());
            }
            assert!(limiter.check_at(source, class, start).is_err());
        }
    }

    #[test]
    fn source_table_is_bounded_and_fails_closed() {
        let limiter = LanRateLimiter::default();
        let start = Instant::now();
        for value in 0..MAX_SOURCES {
            let source = IpAddr::V4(Ipv4Addr::from((value as u32) + 1));
            assert!(
                limiter
                    .check_at(source, RequestClass::General, start)
                    .is_ok()
            );
        }
        let overflow = IpAddr::V4(Ipv4Addr::from((MAX_SOURCES as u32) + 1));
        assert!(
            limiter
                .check_at(overflow, RequestClass::General, start)
                .is_err()
        );
    }
}
