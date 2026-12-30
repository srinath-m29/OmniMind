use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate, Utc};

use crate::types::ModelWithBudget;

/// Tracks billing cycle keys, sliding 60-second RPM/TPM windows, and budget guardrails.
pub struct QuotaManager {
    rpm_windows: Mutex<HashMap<String, VecDeque<(Instant, u64)>>>,
}

impl QuotaManager {
    pub fn new() -> Self {
        Self {
            rpm_windows: Mutex::new(HashMap::new()),
        }
    }

    /// Computes active billing month key (`YYYY-MM`) respecting the configured cycle day (1..=28).
    pub fn current_month_key(billing_cycle_day: u8) -> String {
        let now = Utc::now().date_naive();
        Self::month_key_for_date(now, billing_cycle_day)
    }

    pub fn month_key_for_date(date: NaiveDate, billing_cycle_day: u8) -> String {
        let cycle_day = billing_cycle_day.clamp(1, 28) as u32;
        if date.day() >= cycle_day {
            format!("{:04}-{:02}", date.year(), date.month())
        } else if date.month() == 1 {
            format!("{:04}-12", date.year() - 1)
        } else {
            format!("{:04}-{:02}", date.year(), date.month() - 1)
        }
    }

    pub fn current_date_key() -> String {
        Utc::now().format("%Y-%m-%d").to_string()
    }

    pub fn record_sliding_window(&self, model_id: &str, tokens: u64) {
        let mut map = self.rpm_windows.lock().expect("rpm_windows mutex poisoned");
        let queue = map.entry(model_id.to_string()).or_default();
        let now = Instant::now();
        Self::prune_older_than_60s(queue, now);
        queue.push_back((now, tokens));
    }

    pub fn current_minute_usage(&self, model_id: &str) -> (u32, u64) {
        let mut map = self.rpm_windows.lock().expect("rpm_windows mutex poisoned");
        let Some(queue) = map.get_mut(model_id) else {
            return (0, 0);
        };
        Self::prune_older_than_60s(queue, Instant::now());
        let reqs = queue.len() as u32;
        let toks: u64 = queue.iter().map(|(_, t)| *t).sum();
        (reqs, toks)
    }

    fn prune_older_than_60s(queue: &mut VecDeque<(Instant, u64)>, now: Instant) {
        let cutoff = Duration::from_secs(60);
        while let Some((ts, _)) = queue.front() {
            if now.duration_since(*ts) > cutoff {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    /// Returns `(is_within_budget, budget_pct_used, skip_reason)`.
    pub fn check_budget_and_limits(
        &self,
        item: &ModelWithBudget,
    ) -> (bool, f64, Option<String>) {
        let m = &item.model;
        let tok_pct = if m.monthly_token_budget > 0 {
            (item.tokens_used_month as f64 / m.monthly_token_budget as f64) * 100.0
        } else {
            0.0
        };
        let req_pct = if m.monthly_request_budget > 0 {
            (item.requests_used_month as f64 / m.monthly_request_budget as f64) * 100.0
        } else {
            0.0
        };
        let budget_pct = tok_pct.max(req_pct);

        if m.auto_skip_on_budget {
            if m.monthly_token_budget > 0 && item.tokens_used_month >= m.monthly_token_budget {
                return (
                    false,
                    budget_pct,
                    Some("Monthly token budget reached (100%)".into()),
                );
            }
            if m.monthly_request_budget > 0 && item.requests_used_month >= m.monthly_request_budget
            {
                return (
                    false,
                    budget_pct,
                    Some("Monthly request budget reached (100%)".into()),
                );
            }
        }

        if m.rpd_limit > 0 && item.requests_used_today >= m.rpd_limit as u64 {
            return (
                false,
                budget_pct,
                Some(format!("Daily RPD limit ({}) reached", m.rpd_limit)),
            );
        }
        if m.tpd_limit > 0 && item.tokens_used_today >= m.tpd_limit {
            return (
                false,
                budget_pct,
                Some(format!("Daily TPD limit ({}) reached", m.tpd_limit)),
            );
        }

        let (rpm_now, tpm_now) = self.current_minute_usage(&m.id);
        if m.rpm_limit > 0 && rpm_now >= m.rpm_limit {
            return (
                false,
                budget_pct,
                Some(format!("Minute RPM limit ({}) reached", m.rpm_limit)),
            );
        }
        if m.tpm_limit > 0 && tpm_now >= m.tpm_limit {
            return (
                false,
                budget_pct,
                Some(format!("Minute TPM limit ({}) reached", m.tpm_limit)),
            );
        }

        (true, budget_pct, None)
    }

    /// Escalating cooldown: base * 2^(failures), capped at 30 minutes, honoring Retry-After if larger.
    pub fn compute_cooldown_secs(
        base_cooldown_secs: u32,
        consecutive_failures: u32,
        retry_after_secs: Option<u64>,
    ) -> u64 {
        let exp = consecutive_failures.min(5);
        let escalated = (base_cooldown_secs as u64).saturating_mul(1u64 << exp).min(1800);
        retry_after_secs.unwrap_or(0).max(escalated)
    }
}

impl Default for QuotaManager {
    fn default() -> Self {
        Self::new()
    }
}
