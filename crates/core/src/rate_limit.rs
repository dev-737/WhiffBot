use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub burst: u32,
    pub refill_every: Duration,
}

impl Limit {
    pub const fn new(burst: u32, refill_every: Duration) -> Self {
        Limit { burst, refill_every }
    }
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    last_refill: Instant,
}

#[derive(Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<(u64, &'static str), Bucket>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn try_take(&self, user_id: u64, action: &'static str, limit: Limit) -> Result<(), Duration> {
        let now = Instant::now();
        let mut buckets = self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let bucket = buckets.entry((user_id, action)).or_insert(Bucket {
            tokens: f64::from(limit.burst),
            last_refill: now,
        });

        let refill_seconds = limit.refill_every.as_secs_f64().max(f64::EPSILON);
        let earned = now.saturating_duration_since(bucket.last_refill).as_secs_f64() / refill_seconds;
        bucket.tokens = (bucket.tokens + earned).min(f64::from(limit.burst));
        bucket.last_refill = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else {
            let missing = 1.0 - bucket.tokens;
            Err(Duration::from_secs_f64(missing * refill_seconds))
        }
    }

    pub fn forget_idle(&self, idle_for: Duration) {
        let now = Instant::now();
        let mut buckets = self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        buckets.retain(|_, bucket| now.saturating_duration_since(bucket.last_refill) < idle_for);
    }
}
