use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::error::AppError;

const WINDOW: Duration = Duration::from_secs(60);

pub struct RateLimiter {
    max_attempts: u32,
    clients: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl RateLimiter {
    pub fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts,
            clients: Mutex::default(),
        }
    }

    pub fn check(&self, ip: IpAddr) -> Result<(), AppError> {
        let mut clients = self.clients.lock().unwrap_or_else(|e| e.into_inner());
        clients.retain(|_, (_, start)| start.elapsed() < WINDOW);

        let (attempts, _) = clients.entry(ip).or_insert((0, Instant::now()));
        *attempts += 1;
        if *attempts > self.max_attempts {
            return Err(AppError::TooManyAttempts);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_each_client_separately() {
        let limiter = RateLimiter::new(2);
        let (a, b) = ([10, 0, 0, 1].into(), [10, 0, 0, 2].into());
        assert!(limiter.check(a).is_ok());
        assert!(limiter.check(a).is_ok());
        assert_eq!(limiter.check(a), Err(AppError::TooManyAttempts));
        assert!(limiter.check(b).is_ok());
    }
}
