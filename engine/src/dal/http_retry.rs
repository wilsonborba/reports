//! Shared bounded JSON HTTP GET helper for server-to-server producer clients.

use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;

use crate::core::error::ReportError;

/// Maximum retry attempts on transient network, timeout, 429, or 5xx responses.
pub const DEFAULT_HTTP_ATTEMPTS: usize = 3;

/// Fetches a JSON response with bounded retries and sanitized errors (never logs secrets or full URLs).
pub async fn get_json_bounded(
    client: &reqwest::Client,
    url: &str,
    label: &str,
    max_attempts: usize,
) -> Result<Value, ReportError> {
    let attempts = max_attempts.max(1);
    let mut last_error: Option<ReportError> = None;
    for attempt in 0..attempts {
        match client.get(url).send().await {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    return response
                        .json::<Value>()
                        .await
                        .map_err(|e| ReportError::Unavailable(format!("{label} body: {e}")));
                }
                let retryable = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
                let err = ReportError::Unavailable(format!("{label} returned {status}"));
                if !retryable || attempt + 1 >= attempts {
                    return Err(err);
                }
                last_error = Some(err);
            }
            Err(e) => {
                let err = ReportError::Unavailable(format!("{label}: {}", e.without_url()));
                if attempt + 1 >= attempts {
                    return Err(err);
                }
                last_error = Some(err);
            }
        }
        let backoff_ms = 100u64.saturating_mul(1u64 << attempt.min(4));
        tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
    }
    Err(last_error.unwrap_or_else(|| ReportError::Unavailable(format!("{label}: request failed"))))
}
