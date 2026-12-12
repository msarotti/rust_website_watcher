use crate::checker::{check_url, CheckResult};
use hyper::body::HttpBody;
use hyper::header;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Method, Request, Response, Server, StatusCode};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::net::SocketAddr;

const INDEX_HTML: &str = include_str!("index.html");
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

async fn handle_post_check(body: Body, client: &Client) -> Response<Body> {
    let bytes = match read_limited_body(body, MAX_BODY_BYTES).await {
        Ok(b) => b,
        Err(err) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &error_result("Payload Too Large", err),
            );
        }
    };

    let payload = match serde_json::from_slice::<CheckRequest>(&bytes) {
        Ok(p) => p,
        Err(e) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &error_result("Bad Request", format!("Invalid JSON payload: {}", e)),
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

async fn handle_get_check(query: Option<&str>, client: &Client) -> Response<Body> {
    let url_param = url::form_urlencoded::parse(query.unwrap_or("").as_bytes())
        .find(|(k, _)| k == "url")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();

    let result = check_url(client, &url_param).await;
    let status = if result.is_invalid_url() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    json_response(status, &result)
}

pub async fn handle_request(
    req: Request<Body>,
    client: Client,
) -> Result<Response<Body>, Infallible> {
    let response = match (req.method(), req.uri().path()) {
        (&Method::GET, "/") | (&Method::GET, "/index.html") => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(INDEX_HTML))
            .unwrap(),

        (&Method::GET, "/health") => {
            json_response(StatusCode::OK, &serde_json::json!({ "status": "ok" }))
        }

        (&Method::POST, "/api/check") => handle_post_check(req.into_body(), &client).await,

        (&Method::GET, "/api/check") => handle_get_check(req.uri().query(), &client).await,

        _ => json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({ "error": "Not found" }),
        ),
    };

    Ok(response)
}

pub async fn run_server(port: u16, client: Client) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let make_svc = make_service_fn(move |_| {
        let client = client.clone();
        async move {
            Ok::<_, Infallible>(service_fn(move |req| {
                handle_request(req, client.clone())
            }))
        }
    });

    let server = Server::try_bind(&addr)
        .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?
        .serve(make_svc);

    println!("Web Checker UI running at http://{}", addr);
    println!("Press Ctrl+C to stop.");

    server.await.map_err(|e| format!("Server error: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::build_http_client;

    #[test]
    fn web_routes_and_api_work_end_to_end() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let mock_make_svc = make_service_fn(|_| async {
                Ok::<_, Infallible>(service_fn(|req: Request<Body>| async move {
                    let resp = match req.uri().path() {
                        "/ok" => Response::builder()
                            .status(StatusCode::OK)
                            .body(Body::from("hello"))
                            .unwrap(),
                        _ => Response::builder()
                            .status(StatusCode::NOT_FOUND)
                            .body(Body::from("missing"))
                            .unwrap(),
                    };
                    Ok::<_, Infallible>(resp)
                }))
            });

            let mock_server =
                Server::bind(&SocketAddr::from(([127, 0, 0, 1], 0))).serve(mock_make_svc);
            let mock_addr = mock_server.local_addr();
            let mock_handle = tokio::spawn(mock_server);

            let client = build_http_client().unwrap();

            // 1. GET / serves the embedded HTML page
            let html_res = handle_request(
                Request::builder()
                    .method(Method::GET)
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
                client.clone(),
            )
            .await
            .unwrap();
            assert_eq!(html_res.status(), StatusCode::OK);
            let html_bytes = hyper::body::to_bytes(html_res.into_body()).await.unwrap();
            let html_str = String::from_utf8(html_bytes.to_vec()).unwrap();
            assert!(html_str.contains("Link Desk"));

            // 2. POST /api/check against reachable local endpoint
            let ok_url = format!("http://{}/ok", mock_addr);
            let post_ok = Request::builder()
                .method(Method::POST)
                .uri("/api/check")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"url":"{}"}}"#, ok_url)))
                .unwrap();
            let ok_res = handle_request(post_ok, client.clone()).await.unwrap();
            assert_eq!(ok_res.status(), StatusCode::OK);
            let ok_body = hyper::body::to_bytes(ok_res.into_body()).await.unwrap();
            let parsed_ok: CheckResult = serde_json::from_slice(&ok_body).unwrap();
            assert!(parsed_ok.reachable);
            assert_eq!(parsed_ok.status, Some(200));
            assert!(parsed_ok.error.is_none());

            // 3. POST /api/check against 404 local endpoint
            let missing_url = format!("http://{}/nope", mock_addr);
            let post_404 = Request::builder()
                .method(Method::POST)
                .uri("/api/check")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"url":"{}"}}"#, missing_url)))
                .unwrap();
            let missing_res = handle_request(post_404, client.clone()).await.unwrap();
            assert_eq!(missing_res.status(), StatusCode::OK);
            let missing_body = hyper::body::to_bytes(missing_res.into_body())
                .await
                .unwrap();
            let parsed_404: CheckResult = serde_json::from_slice(&missing_body).unwrap();
            assert!(!parsed_404.reachable);
            assert_eq!(parsed_404.status, Some(404));
            assert!(parsed_404.error.is_some());

            // 4. POST /api/check with invalid JSON returns 400
            let bad_req = Request::builder()
                .method(Method::POST)
                .uri("/api/check")
                .body(Body::from("not json"))
                .unwrap();
            let bad_res = handle_request(bad_req, client.clone()).await.unwrap();
            assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

            // 5. Unknown route returns 404
            let nf_req = Request::builder()
                .method(Method::GET)
                .uri("/does-not-exist")
                .body(Body::empty())
                .unwrap();
            let nf_res = handle_request(nf_req, client).await.unwrap();
            assert_eq!(nf_res.status(), StatusCode::NOT_FOUND);

            mock_handle.abort();
        });
    }
}
