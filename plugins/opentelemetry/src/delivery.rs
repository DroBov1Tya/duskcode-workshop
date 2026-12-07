//! When to send: an interval after the last attempt, and after a failure with pauses
//! that grow until one succeeds.

use serde::{Deserialize, Serialize};

/// First pause after a failed send; it doubles with each failure in a row.
const FIRST_RETRY_MS: u64 = 30_000;
/// The longest pause between retries.
const MAX_RETRY_MS: u64 = 3_600_000;
/// A send that started this long ago and never finished no longer blocks the next.
const STALE_SEND_MS: u64 = 120_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Delivery {
    pub last_success_ms: u64,
    pub last_attempt_ms: u64,
    pub last_error: Option<String>,
    /// Failed sends in a row.
    pub failures: u32,
    /// When a failed send is tried again; 0 when none failed.
    pub retry_at_ms: u64,
    /// When the send under way began; 0 when none is.
    pub sending_since_ms: u64,
}

pub fn retry_delay_ms(failures: u32) -> u64 {
    let doublings = failures.saturating_sub(1).min(16);
    (FIRST_RETRY_MS << doublings).min(MAX_RETRY_MS)
}

impl Delivery {
    /// When the next automatic send is due; none when only Send now sends.
    pub fn next_ms(&self, interval_secs: u64) -> Option<u64> {
        match (interval_secs, self.failures) {
            (0, _) => None,
            (_, 0) => Some(self.last_attempt_ms + interval_secs * 1000),
            _ => Some(self.retry_at_ms),
        }
    }

    pub fn due(&self, interval_secs: u64, now: u64) -> bool {
        self.next_ms(interval_secs).is_some_and(|next| now >= next)
    }

    pub fn busy(&self, now: u64) -> bool {
        self.sending_since_ms != 0 && now < self.sending_since_ms + STALE_SEND_MS
    }

    pub fn start(&mut self, now: u64) {
        self.sending_since_ms = now;
        self.last_attempt_ms = now;
    }

    /// Records a send's end: `error` when any part failed, `warning` when the receiver
    /// took the batch but said it refused some of it.
    pub fn finish(&mut self, now: u64, error: Option<String>, warning: Option<String>) {
        self.sending_since_ms = 0;
        match error {
            Some(error) => {
                self.failures = self.failures.saturating_add(1);
                self.retry_at_ms = now + retry_delay_ms(self.failures);
                self.last_error = Some(error);
            }
            None => {
                self.failures = 0;
                self.retry_at_ms = 0;
                self.last_success_ms = now;
                self.last_error = warning;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_back_off_up_to_an_hour() {
        let delays: Vec<u64> = (1..=9).map(retry_delay_ms).collect();
        assert_eq!(
            delays,
            [
                30_000, 60_000, 120_000, 240_000, 480_000, 960_000, 1_920_000, 3_600_000, 3_600_000
            ]
        );
        assert_eq!(retry_delay_ms(u32::MAX), MAX_RETRY_MS);
    }

    #[test]
    fn the_schedule_follows_the_outcome() {
        let mut delivery = Delivery::default();
        assert!(!delivery.due(0, 1_000), "0 sends only on Send now");
        assert!(
            delivery.due(300, 1_765_000_000_000),
            "the first batch goes at once"
        );

        delivery.start(1_000);
        assert!(delivery.busy(2_000));
        delivery.finish(2_000, Some("HTTP 503".into()), None);
        assert!(!delivery.busy(2_000));
        assert_eq!(
            (delivery.failures, delivery.next_ms(300)),
            (1, Some(32_000))
        );
        delivery.start(32_000);
        delivery.finish(32_000, Some("HTTP 503".into()), None);
        assert_eq!(delivery.next_ms(300), Some(92_000));

        delivery.start(92_000);
        delivery.finish(93_000, None, None);
        assert_eq!((delivery.failures, delivery.last_error.clone()), (0, None));
        assert_eq!(delivery.last_success_ms, 93_000);
        assert!(!delivery.due(300, 391_999));
        assert!(delivery.due(300, 392_000));
        assert!(
            delivery.due(60, 152_000),
            "a new interval counts from the last attempt"
        );
    }
}
