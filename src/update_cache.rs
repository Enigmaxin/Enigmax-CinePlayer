//! Persistent request throttling; manual requests still respect server cooldowns.
#[derive(Default, Debug)]
pub struct Cache {
    pub automatic_after: u64,
    pub manual_after: u64,
    pub blocked_until: u64,
    pub status: String,
}
impl Cache {
    pub fn decode(bytes: &[u8]) -> Self {
        if bytes.len() > 8192 {
            return Self::default();
        }
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return Self::default();
        };
        if v["format"] != 1 {
            return Self::default();
        }
        Self {
            automatic_after: v["automatic_after"].as_u64().unwrap_or(0),
            manual_after: v["manual_after"].as_u64().unwrap_or(0),
            blocked_until: v["blocked_until"].as_u64().unwrap_or(0),
            status: v["status"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(1024)
                .collect(),
        }
    }
    pub fn wait(&self, now: u64, manual: bool) -> u64 {
        // A rollback must not turn a local throttle into a multi-day lockout.
        // updater.ps1 caps genuine server deadlines at seven days.
        let server = self.blocked_until.saturating_sub(now);
        let server = if server <= 604800 {
            server
        } else if self.manual_after >= 60
            && self.manual_after - 60 > now
            && self.blocked_until.saturating_sub(self.manual_after - 60) <= 604800
            && self.manual_after - 60 - now <= 604800
        {
            self.blocked_until.saturating_sub(self.manual_after - 60)
        } else {
            0
        };
        let (deadline, limit) = if manual {
            (self.manual_after, 60)
        } else {
            (self.automatic_after, self.interval())
        };
        let remaining = deadline.saturating_sub(now);
        server.max(if remaining <= limit { remaining } else { 0 })
    }
    fn interval(&self) -> u64 {
        if matches!(self.status.as_str(), "ok" | "no-release") {
            43200
        } else {
            900
        }
    }
    pub fn record(&mut self, now: u64, status: &str, retry: u64) {
        self.status = status.into();
        self.blocked_until = retry;
        self.manual_after = now.saturating_add(60);
        self.automatic_after = now.saturating_add(self.interval());
    }
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"format":1,"automatic_after":self.automatic_after,"manual_after":self.manual_after,"blocked_until":self.blocked_until,"status":self.status})).unwrap()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_cache_and_manual_cooldowns_survive_restarts() {
        let mut c = Cache::default();
        c.record(1000, "ok", 0);
        let c = Cache::decode(&c.encode());
        assert_eq!(c.wait(1001, false), 43199);
        assert_eq!(c.wait(1001, true), 59);
        assert_eq!(c.wait(1060, true), 0);
    }
    #[test]
    fn clock_recovery_preserves_real_server_waits() {
        let mut c = Cache::default();
        c.record(200000, "ok", 0);
        for now in [199999, 196400, 113600] {
            assert_eq!(c.wait(now, true), 0);
            assert_eq!(c.wait(now, false), 0);
        }
        c.record(200000, "limited", 201000);
        assert_eq!(c.wait(199900, true), 1100);
        assert_eq!(c.wait(199900, false), 1100);
        assert_eq!(c.wait(201000, false), 0);
        c.record(200000, "limited", 804800);
        assert_eq!(c.wait(199999, true), 604800);
        let broken = Cache {
            manual_after: u64::MAX,
            automatic_after: u64::MAX,
            blocked_until: u64::MAX,
            ..Default::default()
        };
        assert_eq!(broken.wait(200000, true), 0);
        assert_eq!(broken.wait(200000, false), 0);
    }
    #[test]
    fn server_blocks_manual_and_automatic_even_after_restarts() {
        let mut c = Cache::default();
        c.record(1000, "limited", 90000);
        let c = Cache::decode(&c.encode());
        assert_eq!(c.wait(80000, true), 10000);
        assert_eq!(c.wait(80000, false), 10000);
        assert_eq!(c.wait(90001, true), 0);
        assert_eq!(Cache::decode(b"corrupt").wait(0, true), 0);
    }
}
