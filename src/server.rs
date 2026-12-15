use crate::fuel;
use crate::rest;
use crate::web_checker;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Method, Request, Response, Server};
use reqwest::Client;
use std::convert::Infallible;
use std::net::SocketAddr;

const HOME_HTML: &str = include_str!("home.html");
const NAV_JS: &str = include_str!("nav.js");
const BASE_CSS: &str = include_str!("styles/base.css");
const NAV_CSS: &str = include_str!("styles/nav.css");
const HOME_CSS: &str = include_str!("styles/home.css");

pub async fn handle_request(
    req: Request<Body>,
    client: Client,
) -> Result<Response<Body>, Infallible> {
    let response = match (req.method(), req.uri().path()) {
        (&Method::GET, "/") | (&Method::GET, "/index.html") => rest::html_response(HOME_HTML),

        (&Method::GET, "/checker") | (&Method::GET, "/checker/") => {
            web_checker::serve_checker_page()
        }

        (&Method::GET, "/fuel") | (&Method::GET, "/fuel/") => fuel::serve_fuel_page(),

        (&Method::GET, "/assets/nav.js") => rest::js_response(NAV_JS),

        (&Method::GET, "/assets/base.css") => rest::css_response(BASE_CSS),

        (&Method::GET, "/assets/nav.css") => rest::css_response(NAV_CSS),

        (&Method::GET, "/assets/home.css") => rest::css_response(HOME_CSS),

        (&Method::GET, "/assets/checker.css") => web_checker::serve_checker_css(),

        (&Method::GET, "/assets/fuel.css") => fuel::serve_fuel_css(),

        (&Method::GET, "/health") => rest::health_response(),

        (&Method::POST, "/api/check") => {
            web_checker::handle_post_check(req.into_body(), &client).await
        }

        (&Method::GET, "/api/check") => {
            web_checker::handle_get_check(req.uri().query(), &client).await
        }

        (&Method::POST, "/api/fuel") => fuel::handle_post_fuel(req.into_body(), &client).await,

        (&Method::GET, "/api/fuel") => fuel::handle_get_fuel(req.uri().query(), &client).await,

        _ => rest::not_found_response(),
    };

    Ok(response)
}

pub async fn run_server(port: u16, client: Client) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let make_svc = make_service_fn(move |_| {
        let client = client.clone();
        async move { Ok::<_, Infallible>(service_fn(move |req| handle_request(req, client.clone()))) }
    });

    let server = Server::try_bind(&addr)
        .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?
        .serve(make_svc);

    println!("Home UI running at http://{}", addr);
    println!("Web Checker UI running at http://{}/checker", addr);
    println!("Fuel Prices UI running at http://{}/fuel", addr);
    println!("Press Ctrl+C to stop.");

    server.await.map_err(|e| format!("Server error: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_checker::build_http_client;
    use crate::web_checker::checker::CheckResult;
    use hyper::{header, StatusCode};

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

            // 1. GET / serves the embedded Home page with unified nav and links to /checker and /fuel
            let home_res = handle_request(
                Request::builder()
                    .method(Method::GET)
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
                client.clone(),
            )
            .await
            .unwrap();
            assert_eq!(home_res.status(), StatusCode::OK);
            let home_bytes = hyper::body::to_bytes(home_res.into_body()).await.unwrap();
            let home_str = String::from_utf8(home_bytes.to_vec()).unwrap();
            assert!(home_str.contains(r#"href="/checker""#));
            assert!(home_str.contains(r#"href="/fuel""#));
            assert!(home_str.contains("/assets/base.css"));
            assert!(home_str.contains("/assets/home.css"));
            assert!(home_str.contains("/assets/nav.js"));
            assert!(home_str.contains("<app-nav"));
            assert!(!home_str.contains("<style"));

            // 1b. GET /checker serves the embedded Link Desk HTML page with unified nav
            let html_res = handle_request(
                Request::builder()
                    .method(Method::GET)
                    .uri("/checker")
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
            assert!(html_str.contains("/assets/base.css"));
            assert!(html_str.contains("/assets/checker.css"));
            assert!(html_str.contains("/assets/nav.js"));
            assert!(html_str.contains("<app-nav"));
            assert!(!html_str.contains("<style"));

            // 1c. GET /assets/nav.js serves the shared navigation component without embedded CSS
            let nav_res = handle_request(
                Request::builder()
                    .method(Method::GET)
                    .uri("/assets/nav.js")
                    .body(Body::empty())
                    .unwrap(),
                client.clone(),
            )
            .await
            .unwrap();
            assert_eq!(nav_res.status(), StatusCode::OK);
            assert_eq!(
                nav_res.headers().get(header::CONTENT_TYPE).unwrap(),
                "application/javascript; charset=utf-8"
            );
            let nav_bytes = hyper::body::to_bytes(nav_res.into_body()).await.unwrap();
            let nav_str = String::from_utf8(nav_bytes.to_vec()).unwrap();
            assert!(nav_str.contains("customElements.define(\"app-nav\""));
            assert!(nav_str.contains("\"/assets/nav.css\""));
            assert!(!nav_str.contains("createElement(\"style\")"));
            assert!(nav_str.contains("\"/checker\""));
            assert!(nav_str.contains("\"/fuel\""));

            // 1d. GET /assets/*.css serves all dedicated stylesheets
            for css_route in [
                "/assets/base.css",
                "/assets/nav.css",
                "/assets/home.css",
                "/assets/checker.css",
                "/assets/fuel.css",
            ] {
                let css_res = handle_request(
                    Request::builder()
                        .method(Method::GET)
                        .uri(css_route)
                        .body(Body::empty())
                        .unwrap(),
                    client.clone(),
                )
                .await
                .unwrap();
                assert_eq!(
                    css_res.status(),
                    StatusCode::OK,
                    "failed route {}",
                    css_route
                );
                assert_eq!(
                    css_res.headers().get(header::CONTENT_TYPE).unwrap(),
                    "text/css; charset=utf-8"
                );
                let css_bytes = hyper::body::to_bytes(css_res.into_body()).await.unwrap();
                assert!(!css_bytes.is_empty(), "empty stylesheet {}", css_route);
            }

            // 1d. GET /assets/*.css serves all dedicated stylesheets
            for css_route in [
                "/assets/base.css",
                "/assets/nav.css",
                "/assets/home.css",
                "/assets/checker.css",
                "/assets/fuel.css",
            ] {
                let css_res = handle_request(
                    Request::builder()
                        .method(Method::GET)
                        .uri(css_route)
                        .body(Body::empty())
                        .unwrap(),
                    client.clone(),
                )
                .await
                .unwrap();
                assert_eq!(
                    css_res.status(),
                    StatusCode::OK,
                    "failed route {}",
                    css_route
                );
                assert_eq!(
                    css_res.headers().get(header::CONTENT_TYPE).unwrap(),
                    "text/css; charset=utf-8"
                );
                let css_bytes = hyper::body::to_bytes(css_res.into_body()).await.unwrap();
                assert!(!css_bytes.is_empty(), "empty stylesheet {}", css_route);
            }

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

            // 5. GET /fuel serves the fuel prices HTML page
            let fuel_page_res = handle_request(
                Request::builder()
                    .method(Method::GET)
                    .uri("/fuel")
                    .body(Body::empty())
                    .unwrap(),
                client.clone(),
            )
            .await
            .unwrap();
            assert_eq!(fuel_page_res.status(), StatusCode::OK);
            let fuel_html_bytes = hyper::body::to_bytes(fuel_page_res.into_body())
                .await
                .unwrap();
            let fuel_html_str = String::from_utf8(fuel_html_bytes.to_vec()).unwrap();
            assert!(fuel_html_str.contains("Prezzi Carburanti"));
            assert!(fuel_html_str.contains("/assets/base.css"));
            assert!(fuel_html_str.contains("/assets/fuel.css"));
            assert!(fuel_html_str.contains("/assets/nav.js"));
            assert!(fuel_html_str.contains("<app-nav"));
            assert!(!fuel_html_str.contains("<style"));

            // 6. POST /api/fuel with invalid JSON returns 400
            let bad_fuel_req = Request::builder()
                .method(Method::POST)
                .uri("/api/fuel")
                .body(Body::from("not json"))
                .unwrap();
            let bad_fuel_res = handle_request(bad_fuel_req, client.clone()).await.unwrap();
            assert_eq!(bad_fuel_res.status(), StatusCode::BAD_REQUEST);

            // 7. Unknown route returns 404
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
