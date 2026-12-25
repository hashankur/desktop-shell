use std::time::Duration;

// how long after a first failure to try again
const FIRST: Duration = Duration::from_secs(15);

/*
 * how long a service that fetches waits before the next try: its interval
 * after one that worked. after a failure it tries again soon, then half as
 * often each time, so a login before the network is up, or a short drop,
 * doesn't leave old numbers for a whole interval, and a long one isn't hammered
 */
#[derive(Default)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    pub fn note(&mut self, worked: bool) {
        self.failures = if worked {
            0
        } else {
            self.failures.saturating_add(1)
        };
    }

    pub fn wait(&self, interval: Duration) -> Duration {
        let Some(earlier) = self.failures.checked_sub(1) else {
            return interval;
        };

        FIRST
            .saturating_mul(2_u32.saturating_pow(earlier))
            .min(interval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_secs(15 * 60);

    #[test]
    fn waits_the_interval_while_it_works() {
        let mut backoff = Backoff::default();
        assert_eq!(backoff.wait(INTERVAL), INTERVAL);

        backoff.note(false);
        backoff.note(true);
        assert_eq!(backoff.wait(INTERVAL), INTERVAL);
    }

    #[test]
    fn tries_soon_after_a_failure_then_less_often_up_to_the_interval() {
        let mut backoff = Backoff::default();
        let mut waits = Vec::new();

        for _ in 0..8 {
            backoff.note(false);
            waits.push(backoff.wait(INTERVAL).as_secs());
        }

        assert_eq!(waits, [15, 30, 60, 120, 240, 480, 900, 900]);
    }

    #[test]
    fn a_long_outage_never_overflows() {
        let backoff = Backoff { failures: u32::MAX };

        assert_eq!(backoff.wait(INTERVAL), INTERVAL);
    }
}
