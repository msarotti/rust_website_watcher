use crate::checker::{check_url, CheckResult};
use hyper::body::HttpBody;
use hyper::header;
use hyper::{Body, Response, StatusCode};
use reqwest::Client;
use serde::{Deserialize, Serialize};

const MAX_BODY_BYTES: usize = 8 * 1024;

#[derive(Debug, Deserialize)]
struct CheckRequest {
    url: String,
}

fn json_response<T: Serialize>(status: StatusCode, payload: &T) -> Response<Body> {
    let body = serde_json::to_string(payload)
        .unwrap_or_else(|_| r#"{"error":"Serialization error"}"#.to_string());

    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(body))
        .unwrap()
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

async fn read_limited_body(mut body: Body, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = body.data().await {
        let chunk = chunk.map_err(|e| format!("Failed to read request body: {}", e))?;
        if bytes.len() + chunk.len() > limit {
            return Err("Request body too large.".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub async fn handle_post_check(body: Body, client: &Client) -> Response<Body> {
    let bytes = match read_limited_body(body, MAX_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(err) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &error_result("Payload Too Large", err),
            );
        }
    };

    let payload = match serde_json::from_slice::<CheckRequest>(&bytes) {
        Ok(payload) => payload,
        Err(err) => {
            return json_response(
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
    json_response(status, &result)
}

pub async fn handle_get_check(query: Option<&str>, client: &Client) -> Response<Body> {
    let url_param = url::form_urlencoded::parse(query.unwrap_or("").as_bytes())
        .find(|(key, _)| key == "url")
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();

    let result = check_url(client, &url_param).await;
    let status = if result.is_invalid_url() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    json_response(status, &result)
}

pub fn health_response() -> Response<Body> {
    json_response(StatusCode::OK, &serde_json::json!({ "status": "ok" }))
}

pub fn not_found_response() -> Response<Body> {
    json_response(
        StatusCode::NOT_FOUND,
        &serde_json::json!({ "error": "Not found" }),
    )
}
