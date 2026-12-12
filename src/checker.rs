use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use url::Url;

const REQUEST_TIMEOUT_SECS: u64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub url: String,
    pub final_url: Option<String>,
    pub reachable: bool,
    pub status: Option<u16>,
    pub status_text: Option<String>,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

impl CheckResult {
    pub fn invalid_url(raw_url: &str, error: String) -> Self {
        Self {
            url: raw_url.trim().to_string(),
            final_url: None,
            reachable: false,
            status: None,
            status_text: Some("Invalid URL".to_string()),
            elapsed_ms: 0,
            error: Some(error),
        }
    }

    pub fn is_invalid_url(&self) -> bool {
        self.status_text.as_deref() == Some("Invalid URL")
    }
}

pub fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))
}

pub fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty.".to_string());
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{}", trimmed)
    };

    let parsed = Url::parse(&candidate).map_err(|e| format!("Invalid URL: {}", e))?;

    match parsed.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(format!(
                "Unsupported URL scheme '{}': only http and https are allowed.",
                scheme
            ));
        }
    }

    if parsed.host_str().is_none() {
        return Err("Invalid URL: missing host.".to_string());
    }

    Ok(parsed.to_string())
}

pub async fn check_url(client: &Client, raw_url: &str) -> CheckResult {
    let normalized = match normalize_url(raw_url) {
        Ok(url) => url,
        Err(err) => return CheckResult::invalid_url(raw_url, err),
    };

    let start = Instant::now();
    let response = client.get(&normalized).send().await;
    let elapsed_ms = start.elapsed().as_millis() as u64;

    match response {
        Ok(resp) => {
            let status = resp.status();
            let final_url = resp.url().to_string();
            let reachable = status.is_success();
            let error = if reachable {
                None
            } else {
                Some(format!("Site returned status: {}", status))
            };

            CheckResult {
                url: normalized,
                final_url: Some(final_url),
                reachable,
                status: Some(status.as_u16()),
                status_text: Some(status.to_string()),
                elapsed_ms,
                error,
            }
        }
        Err(e) => CheckResult {
            url: normalized,
            final_url: None,
            reachable: false,
            status: None,
            status_text: None,
            elapsed_ms,
            error: Some(format!("Network error: {}", e)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_url_adds_https_when_missing() {
        assert_eq!(
            normalize_url("example.com").unwrap(),
            "https://example.com/"
        );
        assert_eq!(
            normalize_url("  http://localhost:8080/test ").unwrap(),
            "http://localhost:8080/test"
        );
    }

    #[test]
    fn normalize_url_rejects_empty_and_unsupported_schemes() {
        assert!(normalize_url("").is_err());
        assert!(normalize_url("   ").is_err());
        assert!(normalize_url("ftp://example.com").is_err());
        assert!(normalize_url("file:///etc/passwd").is_err());
    }
}
