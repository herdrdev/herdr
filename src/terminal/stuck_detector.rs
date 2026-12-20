use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentActivity {
    Idle,
    Working,
    Blocked,
    Done,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckVerdict {
    NotApplicable,
    Healthy,
    SuspectedStuck { elapsed: Duration },
}

#[derive(Debug, Clone)]
pub struct StuckConfig {
    pub timeout: Duration,
    pub enabled: bool,
}

impl Default for StuckConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(180),
            enabled: true,
        }
    }
}

pub fn normalize_screen_output(raw: &str) -> String {
    let spinners = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏', '|', '/', '-', '\\'];
    raw.lines()
        .map(|line| {
            let trimmed = line.trim();
            let without_spinners: String = trimmed
                .chars()
                .filter(|c| !spinners.contains(c))
                .collect();
            let mut out = String::with_capacity(without_spinners.len());
            let mut prev_space = false;
            for ch in without_spinners.chars() {
                if ch.is_ascii_digit() {
                    continue;
                }
                if ch.is_whitespace() {
                    if !prev_space {
                        out.push(' ');
                        prev_space = true;
                    }
                } else {
                    out.push(ch);
                    prev_space = false;
                }
            }
            out.trim().to_string()
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Clone)]
pub struct StuckDetector {
    config: StuckConfig,
    last_fingerprint: Option<String>,
    last_progress_at: Option<Instant>,
}

impl StuckDetector {
    pub fn new(config: StuckConfig) -> Self {
        Self {
            config,
            last_fingerprint: None,
            last_progress_at: None,
        }
    }

    pub fn observe(&mut self, activity: AgentActivity, raw_output: &str, now: Instant) -> StuckVerdict {
        if !self.config.enabled || activity != AgentActivity::Working {
            self.last_fingerprint = None;
            self.last_progress_at = None;
            return StuckVerdict::NotApplicable;
        }

        let fingerprint = normalize_screen_output(raw_output);
        match &self.last_fingerprint {
            Some(prev) if prev == &fingerprint => {
                let since = self.last_progress_at.unwrap_or(now);
                let elapsed = now.saturating_duration_since(since);
                if elapsed >= self.config.timeout {
                    StuckVerdict::SuspectedStuck { elapsed }
                } else {
                    StuckVerdict::Healthy
                }
            }
            _ => {
                self.last_fingerprint = Some(fingerprint);
                self.last_progress_at = Some(now);
                StuckVerdict::Healthy
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_only_change_does_not_reset_timer() {
        let mut det = StuckDetector::new(StuckConfig {
            timeout: Duration::from_secs(60),
            enabled: true,
        });
        let t0 = Instant::now();

        assert_eq!(
            det.observe(AgentActivity::Working, "⠋ Building 12 tokens", t0),
            StuckVerdict::Healthy
        );
        assert_eq!(
            det.observe(AgentActivity::Working, "⠙ Building 48 tokens", t0 + Duration::from_secs(30)),
            StuckVerdict::Healthy
        );
        assert_eq!(
            det.observe(AgentActivity::Working, "⠹ Building 99 tokens", t0 + Duration::from_secs(65)),
            StuckVerdict::SuspectedStuck {
                elapsed: Duration::from_secs(65),
            }
        );
    }

    #[test]
    fn real_output_change_resets_stuck_state() {
        let mut det = StuckDetector::new(StuckConfig {
            timeout: Duration::from_secs(60),
            enabled: true,
        });
        let t0 = Instant::now();

        det.observe(AgentActivity::Working, "Step 1", t0);
        assert_eq!(
            det.observe(AgentActivity::Working, "Step 1", t0 + Duration::from_secs(70)),
            StuckVerdict::SuspectedStuck {
                elapsed: Duration::from_secs(70),
            }
        );
        assert_eq!(
            det.observe(AgentActivity::Working, "Step 2: running tests", t0 + Duration::from_secs(75)),
            StuckVerdict::Healthy
        );
    }

    #[test]
    fn non_working_state_is_not_applicable() {
        let mut det = StuckDetector::new(StuckConfig::default());
        let t0 = Instant::now();

        assert_eq!(
            det.observe(AgentActivity::Blocked, "Waiting for approval", t0),
            StuckVerdict::NotApplicable
        );
    }
}