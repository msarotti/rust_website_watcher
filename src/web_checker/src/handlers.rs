use crate::rest;
use crate::web_checker::checker::{check_url, CheckResult};
use hyper::{Body, Response, StatusCode};
use reqwest::Client;
use serde::Deserialize;

const INDEX_HTML: &str = include_str!("../template/index.html");
const CHECKER_CSS: &str = include_str!("../style/checker.css");

#[derive(Debug, Deserialize)]
struct CheckRequest {
    url: String,
}

fn error_result(status_text: &str, error: String) -> CheckResult {
    CheckResult {
        url: String::new(),
        final_url: None,
        reachable: false,
        status: None,
        status_text: Some(status_text.to_string()),
        elapsed_ms: 0,
        error: Some(error),
    }
}

pub fn serve_checker_page() -> Response<Body> {
    rest::html_response(INDEX_HTML)
}

pub fn serve_checker_css() -> Response<Body> {
    rest::css_response(CHECKER_CSS)
}

pub async fn handle_post_check(body: Body, client: &Client) -> Response<Body> {
    let bytes = match rest::read_limited_body(body, rest::MAX_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(err) => {
            return rest::json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &error_result("Payload Too Large", err),
            );
        }
    };

    let payload = match serde_json::from_slice::<CheckRequest>(&bytes) {
        Ok(payload) => payload,
        Err(err) => {
            return rest::json_response(
                StatusCode::BAD_REQUEST,
                &error_result("Bad Request", format!("Invalid JSON payload: {}", err)),
            );
        }
    };

    let result = check_url(client, &payload.url).await;
    let status = if result.is_invalid_url() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    rest::json_response(status, &result)
}

pub async fn handle_get_check(query: Option<&str>, client: &Client) -> Response<Body> {
    let url_param = rest::query_param(query, "url").unwrap_or_default();

    let result = check_url(client, &url_param).await;
    let status = if result.is_invalid_url() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    rest::json_response(status, &result)
}
