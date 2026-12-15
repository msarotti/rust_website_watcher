use crate::fuel::client::{search_fuel_prices_with_config, FuelApiConfig, FuelError};
use crate::fuel::models::FuelSearchRequest;
use crate::rest;
use hyper::{Body, Response, StatusCode};
use reqwest::Client;

const FUEL_HTML: &str = include_str!("../template/fuel.html");
const FUEL_CSS: &str = include_str!("../style/fuel.css");

pub fn serve_fuel_page() -> Response<Body> {
    rest::html_response(FUEL_HTML)
}

pub fn serve_fuel_css() -> Response<Body> {
    rest::css_response(FUEL_CSS)
}

pub async fn handle_post_fuel(body: Body, client: &Client) -> Response<Body> {
    handle_post_fuel_with_config(body, client, &FuelApiConfig::default()).await
}

pub async fn handle_get_fuel(query: Option<&str>, client: &Client) -> Response<Body> {
    handle_get_fuel_with_config(query, client, &FuelApiConfig::default()).await
}

pub(crate) async fn handle_post_fuel_with_config(
    body: Body,
    client: &Client,
    config: &FuelApiConfig,
) -> Response<Body> {
    let bytes = match rest::read_limited_body(body, rest::MAX_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(err) => return rest::json_error_response(StatusCode::PAYLOAD_TOO_LARGE, err),
    };

    let payload = match serde_json::from_slice::<FuelSearchRequest>(&bytes) {
        Ok(payload) => payload,
        Err(err) => {
            return rest::json_error_response(
                StatusCode::BAD_REQUEST,
                format!("Invalid JSON payload: {}", err),
            );
        }
    };

    respond_fuel_search(client, payload, config).await
}

pub(crate) async fn handle_get_fuel_with_config(
    query: Option<&str>,
    client: &Client,
    config: &FuelApiConfig,
) -> Response<Body> {
    let lat = match parse_optional_f64(rest::query_param(query, "lat"), "lat") {
        Ok(val) => val,
        Err(err) => return rest::json_error_response(StatusCode::BAD_REQUEST, err),
    };

    let lng = match parse_optional_f64(rest::query_param(query, "lng"), "lng") {
        Ok(val) => val,
        Err(err) => return rest::json_error_response(StatusCode::BAD_REQUEST, err),
    };

    let radius = match parse_optional_u32(rest::query_param(query, "radius"), "radius") {
        Ok(val) => val,
        Err(err) => return rest::json_error_response(StatusCode::BAD_REQUEST, err),
    };

    let payload = FuelSearchRequest {
        location: rest::query_param(query, "location"),
        lat,
        lng,
        radius,
        fuel_type: rest::query_param(query, "fuel_type"),
        service: rest::query_param(query, "service"),
        sort: rest::query_param(query, "sort"),
    };

    respond_fuel_search(client, payload, config).await
}

async fn respond_fuel_search(
    client: &Client,
    payload: FuelSearchRequest,
    config: &FuelApiConfig,
) -> Response<Body> {
    match search_fuel_prices_with_config(client, payload, config).await {
        Ok(response) => rest::json_response(StatusCode::OK, &response),
        Err(err) => {
            let status = match err {
                FuelError::BadRequest(_) => StatusCode::BAD_REQUEST,
                FuelError::NotFound(_) => StatusCode::NOT_FOUND,
                FuelError::Upstream(_) => StatusCode::BAD_GATEWAY,
            };
            rest::json_error_response(status, err.message())
        }
    }
}

fn parse_optional_f64(raw: Option<String>, field: &str) -> Result<Option<f64>, String> {
    match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(value) => value
            .parse::<f64>()
            .map(Some)
            .map_err(|_| format!("Invalid numeric value for '{}': '{}'.", field, value)),
    }
}

fn parse_optional_u32(raw: Option<String>, field: &str) -> Result<Option<u32>, String> {
    match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(value) => value
            .parse::<u32>()
            .map(Some)
            .map_err(|_| format!("Invalid integer value for '{}': '{}'.", field, value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fuel::models::FuelSearchResponse;
    use crate::web_checker::build_http_client;
    use hyper::header;
    use hyper::service::{make_service_fn, service_fn};
    use hyper::{Request, Server};
    use std::convert::Infallible;
    use std::net::SocketAddr;

    const MOCK_MISE_RESPONSE: &str = r#"{
        "success": true,
        "center": { "lat": 41.9028, "lng": 12.4964 },
        "results": [
            {
                "id": 54404,
                "name": "PORTA MAGGIORE 8",
                "fuels": [
                    { "id": 1, "price": 1.879, "name": "Benzina", "fuelId": 1, "isSelf": false },
                    { "id": 2, "price": 1.849, "name": "Benzina", "fuelId": 1, "isSelf": true },
                    { "id": 3, "price": 1.729, "name": "Gasolio", "fuelId": 2, "isSelf": true }
                ],
                "location": { "lat": 41.8947, "lng": 12.49348 },
                "insertDate": "2026-12-15T10:06:56+01:00",
                "address": "Via Prenestina 8, Roma",
                "brand": "Api-Ip",
                "distance": "0.9325"
            },
            {
                "id": 52684,
                "name": "IP TERMINI",
                "fuels": [
                    { "id": 4, "price": 1.819, "name": "Benzina", "fuelId": 1, "isSelf": true },
                    { "id": 5, "price": 0.729, "name": "GPL", "fuelId": 4, "isSelf": false }
                ],
                "location": { "lat": 41.9011, "lng": 12.5047 },
                "insertDate": "2026-12-14T16:56:56+01:00",
                "address": null,
                "brand": "Eni",
                "distance": "0.7126"
            }
        ]
    }"#;

    const MOCK_NOMINATIM_RESPONSE: &str = r#"[
        {
            "lat": "41.902782",
            "lon": "12.496366",
            "display_name": "Roma, Roma Capitale, Lazio, Italia"
        }
    ]"#;

    #[test]
    fn fuel_handlers_geocode_and_query_mise_end_to_end() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let mock_make_svc = make_service_fn(|_| async {
                Ok::<_, Infallible>(service_fn(|req: Request<Body>| async move {
                    let resp = match req.uri().path() {
                        "/ospzApi/search/zone" => Response::builder()
                            .status(StatusCode::OK)
                            .header(header::CONTENT_TYPE, "application/json")
                            .body(Body::from(MOCK_MISE_RESPONSE))
                            .unwrap(),
                        "/nominatim" => {
                            let q = rest::query_param(req.uri().query(), "q").unwrap_or_default();
                            if q.eq_ignore_ascii_case("nowhere-city") {
                                Response::builder()
                                    .status(StatusCode::OK)
                                    .header(header::CONTENT_TYPE, "application/json")
                                    .body(Body::from("[]"))
                                    .unwrap()
                            } else {
                                Response::builder()
                                    .status(StatusCode::OK)
                                    .header(header::CONTENT_TYPE, "application/json")
                                    .body(Body::from(MOCK_NOMINATIM_RESPONSE))
                                    .unwrap()
                            }
                        }
                        _ => Response::builder()
                            .status(StatusCode::NOT_FOUND)
                            .body(Body::empty())
                            .unwrap(),
                    };
                    Ok::<_, Infallible>(resp)
                }))
            });

            let mock_server =
                Server::bind(&SocketAddr::from(([127, 0, 0, 1], 0))).serve(mock_make_svc);
            let mock_addr = mock_server.local_addr();
            let mock_handle = tokio::spawn(mock_server);

            let config = FuelApiConfig {
                mise_zone_url: format!("http://{}/ospzApi/search/zone", mock_addr),
                nominatim_search_url: format!("http://{}/nominatim", mock_addr),
            };
            let client = build_http_client().unwrap();

            // 1. POST by city name (triggers geocoding + MISE lookup)
            let post_res = handle_post_fuel_with_config(
                Body::from(r#"{"location":"Roma","radius":5,"fuel_type":"benzina","service":"self","sort":"price"}"#),
                &client,
                &config,
            )
            .await;
            assert_eq!(post_res.status(), StatusCode::OK);
            let body_bytes = hyper::body::to_bytes(post_res.into_body()).await.unwrap();
            let parsed: FuelSearchResponse = serde_json::from_slice(&body_bytes).unwrap();
            assert_eq!(parsed.total_stations, 2);
            assert_eq!(parsed.resolved_location, "Roma, Roma Capitale, Lazio, Italia");
            // Sorted by price ascending: IP TERMINI (1.819) before PORTA MAGGIORE 8 (1.849)
            assert_eq!(parsed.stations[0].name, "IP TERMINI");
            assert_eq!(parsed.stations[0].min_price, Some(1.819));
            assert_eq!(parsed.summary.lowest_benzina, Some(1.819));
            assert!(parsed.stations.iter().all(|s| s.fuels.iter().all(|f| f.is_self)));

            // 2. GET by direct coordinates (skips geocoding)
            let get_res = handle_get_fuel_with_config(
                Some("lat=41.9028&lng=12.4964&radius=3&sort=distance"),
                &client,
                &config,
            )
            .await;
            assert_eq!(get_res.status(), StatusCode::OK);
            let get_bytes = hyper::body::to_bytes(get_res.into_body()).await.unwrap();
            let get_parsed: FuelSearchResponse = serde_json::from_slice(&get_bytes).unwrap();
            assert_eq!(get_parsed.total_stations, 2);
            assert_eq!(get_parsed.stations[0].name, "IP TERMINI");
            assert_eq!(get_parsed.summary.lowest_gasolio, Some(1.729));
            assert_eq!(get_parsed.summary.lowest_gpl, Some(0.729));

            // 3. Unknown place returns 404
            let not_found_res = handle_post_fuel_with_config(
                Body::from(r#"{"location":"nowhere-city"}"#),
                &client,
                &config,
            )
            .await;
            assert_eq!(not_found_res.status(), StatusCode::NOT_FOUND);

            // 4. Empty location returns 400
            let bad_res = handle_post_fuel_with_config(
                Body::from(r#"{"location":"   "}"#),
                &client,
                &config,
            )
            .await;
            assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

            // 5. HTML page serves cleanly
            let page = serve_fuel_page();
            assert_eq!(page.status(), StatusCode::OK);
            let html = hyper::body::to_bytes(page.into_body()).await.unwrap();
            let html_str = String::from_utf8(html.to_vec()).unwrap();
            assert!(html_str.contains("Prezzi Carburanti"));

            mock_handle.abort();
        });
    }
}
