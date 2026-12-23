use super::constants::MINUTE_MS;

pub const RESUME_DELAYS_MS: [f64; 3] = [1_000.0, 2_000.0, 4_000.0];
pub const RESUME_RETRY_MS: f64 = 8_000.0;
pub const RESUME_LIMIT_MS: f64 = 5.0 * MINUTE_MS;

pub fn next_resume_ms(retries: usize, lost_for_ms: f64) -> Option<f64> {
    if lost_for_ms >= RESUME_LIMIT_MS {
        return None;
    }
    let delay = RESUME_DELAYS_MS.get(retries).copied().unwrap_or(RESUME_RETRY_MS);
    Some(delay.min(RESUME_LIMIT_MS - lost_for_ms))
}
