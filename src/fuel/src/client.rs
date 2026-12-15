use crate::fuel::models::{
    Coordinates, FuelPrice, FuelSearchRequest, FuelSearchResponse, FuelStation, FuelSummary,
    LocationInput, MiseStation, MiseZoneRequest, MiseZoneResponse, NominatimPlace,
    NormalizedFuelQuery, SortOrder, MISE_PORTAL_URL,
};
use reqwest::Client;
use std::cmp::Ordering;
use std::time::{Duration, Instant};
use url::Url;

const MISE_ZONE_API_URL: &str = "https://carburanti.mise.gov.it/ospzApi/search/zone";
const NOMINATIM_SEARCH_URL: &str = "https://nominatim.openstreetmap.org/search";
const UPSTREAM_TIMEOUT_SECS: u64 = 10;
const USER_AGENT: &str = "web_checker/0.1 (Osservaprezzi Carburanti lookup)";

#[derive(Debug, Clone)]
pub struct FuelApiConfig {
    pub mise_zone_url: String,
    pub nominatim_search_url: String,
}

impl Default for FuelApiConfig {
    fn default() -> Self {
        Self {
            mise_zone_url: MISE_ZONE_API_URL.to_string(),
            nominatim_search_url: NOMINATIM_SEARCH_URL.to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum FuelError {
    BadRequest(String),
    NotFound(String),
    Upstream(String),
}

impl FuelError {
    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(msg) | Self::NotFound(msg) | Self::Upstream(msg) => msg,
        }
    }
}

pub async fn search_fuel_prices_with_config(
    client: &Client,
    req: FuelSearchRequest,
    config: &FuelApiConfig,
) -> Result<FuelSearchResponse, FuelError> {
    let query = NormalizedFuelQuery::from_request(req).map_err(FuelError::BadRequest)?;
    let start = Instant::now();

    let (coords, query_label, resolved_location) = match &query.location {
        LocationInput::Coordinates {
            lat,
            lng,
            query_label,
        } => (
            Coordinates {
                lat: *lat,
                lng: *lng,
            },
            query_label.clone(),
            query_label.clone(),
        ),
        LocationInput::PlaceName(place) => {
            let (coords, display_name) =
                geocode_place(client, place, &config.nominatim_search_url).await?;
            (coords, place.clone(), display_name)
        }
    };

    let mise_response =
        fetch_mise_zone(client, coords, query.radius_km, &config.mise_zone_url).await?;
    let elapsed_ms = start.elapsed().as_millis() as u64;

    let mut stations = transform_stations(mise_response.results, &query);
    sort_stations(&mut stations, query.sort);

    let summary = build_summary(&stations);
    let total_stations = stations.len();
    let center = mise_response.center.unwrap_or(coords);

    Ok(FuelSearchResponse {
        query: query_label,
        resolved_location,
        center,
        radius_km: query.radius_km,
        elapsed_ms,
        total_stations,
        summary,
        stations,
        source: MISE_PORTAL_URL.to_string(),
    })
}

async fn geocode_place(
    client: &Client,
    place: &str,
    base_url: &str,
) -> Result<(Coordinates, String), FuelError> {
    let url = Url::parse_with_params(
        base_url,
        &[
            ("format", "json"),
            ("limit", "1"),
            ("countrycodes", "it"),
            ("q", place),
        ],
    )
    .map_err(|e| FuelError::Upstream(format!("Invalid geocoder URL: {}", e)))?;

    let resp = client
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(reqwest::header::ACCEPT, "application/json")
        .timeout(Duration::from_secs(UPSTREAM_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| FuelError::Upstream(format!("Geocoding request failed: {}", e)))?;

    if !resp.status().is_success() {
        return Err(FuelError::Upstream(format!(
            "Geocoding service returned HTTP {}",
            resp.status()
        )));
    }

    let places: Vec<NominatimPlace> = resp
        .json()
        .await
        .map_err(|e| FuelError::Upstream(format!("Invalid geocoding response: {}", e)))?;

    let first = places.into_iter().next().ok_or_else(|| {
        FuelError::NotFound(format!(
            "Posizione '{}' non trovata in Italia. Prova con un comune, un indirizzo o coordinate 'lat, lng'.",
            place
        ))
    })?;

    let lat = first
        .lat
        .parse::<f64>()
        .map_err(|_| FuelError::Upstream("Geocoder returned invalid latitude.".to_string()))?;
    let lng = first
        .lon
        .parse::<f64>()
        .map_err(|_| FuelError::Upstream("Geocoder returned invalid longitude.".to_string()))?;

    Ok((Coordinates { lat, lng }, first.display_name))
}

async fn fetch_mise_zone(
    client: &Client,
    coords: Coordinates,
    radius_km: u32,
    mise_url: &str,
) -> Result<MiseZoneResponse, FuelError> {
    let payload = MiseZoneRequest {
        points: vec![coords],
        radius: radius_km,
    };

    let resp = client
        .post(mise_url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(reqwest::header::ACCEPT, "application/json")
        .header(reqwest::header::REFERER, MISE_PORTAL_URL)
        .timeout(Duration::from_secs(UPSTREAM_TIMEOUT_SECS))
        .json(&payload)
        .send()
        .await
        .map_err(|e| FuelError::Upstream(format!("MISE API request failed: {}", e)))?;

    if !resp.status().is_success() {
        return Err(FuelError::Upstream(format!(
            "MISE Osservaprezzi API returned HTTP {}",
            resp.status()
        )));
    }

    let parsed: MiseZoneResponse = resp
        .json()
        .await
        .map_err(|e| FuelError::Upstream(format!("Invalid MISE API JSON response: {}", e)))?;

    if !parsed.success {
        return Err(FuelError::Upstream(
            "MISE Osservaprezzi API returned an unsuccessful response.".to_string(),
        ));
    }

    Ok(parsed)
}

fn parse_distance_km(value: Option<serde_json::Value>) -> Option<f64> {
    match value? {
        serde_json::Value::Number(n) => n.as_f64().filter(|v| v.is_finite() && *v >= 0.0),
        serde_json::Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0),
        _ => None,
    }
}

fn transform_stations(
    raw_stations: Vec<MiseStation>,
    query: &NormalizedFuelQuery,
) -> Vec<FuelStation> {
    raw_stations
        .into_iter()
        .filter_map(|station| {
            let mut fuels: Vec<FuelPrice> = station
                .fuels
                .into_iter()
                .filter(|f| f.price.is_finite() && f.price > 0.0)
                .filter(|f| query.service.matches(f.is_self))
                .filter(|f| match &query.fuel_type {
                    None => true,
                    Some(filter) => f.name.to_ascii_lowercase().contains(filter),
                })
                .map(|f| FuelPrice {
                    name: f.name.trim().to_string(),
                    price: f.price,
                    is_self: f.is_self,
                    fuel_id: f.fuel_id,
                })
                .collect();

            if fuels.is_empty() {
                return None;
            }

            fuels.sort_by(|a, b| compare_f64(Some(a.price), Some(b.price)));
            let min_price = fuels.first().map(|f| f.price);

            let name = station
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Distributore senza nome")
                .to_string();

            let brand = station
                .brand
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Altro")
                .to_string();

            let address = station
                .address
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);

            Some(FuelStation {
                id: station.id,
                name,
                brand,
                address,
                lat: station.location.map(|loc| loc.lat),
                lng: station.location.map(|loc| loc.lng),
                distance_km: parse_distance_km(station.distance),
                updated_at: station.insert_date,
                min_price,
                fuels,
            })
        })
        .collect()
}

fn sort_stations(stations: &mut [FuelStation], order: SortOrder) {
    stations.sort_by(|a, b| match order {
        SortOrder::Price => compare_f64(a.min_price, b.min_price)
            .then_with(|| compare_f64(a.distance_km, b.distance_km)),
        SortOrder::Distance => compare_f64(a.distance_km, b.distance_km)
            .then_with(|| compare_f64(a.min_price, b.min_price)),
    });
}

fn compare_f64(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn build_summary(stations: &[FuelStation]) -> FuelSummary {
    let mut summary = FuelSummary::default();

    for station in stations {
        for fuel in &station.fuels {
            let lower = fuel.name.to_ascii_lowercase();
            let slot = if lower.contains("benzina") {
                Some(&mut summary.lowest_benzina)
            } else if lower.contains("gasolio") || lower.contains("diesel") {
                Some(&mut summary.lowest_gasolio)
            } else if lower.contains("gpl") {
                Some(&mut summary.lowest_gpl)
            } else if lower.contains("metano") {
                Some(&mut summary.lowest_metano)
            } else {
                None
            };

            if let Some(target) = slot {
                *target = Some(match *target {
                    Some(prev) => prev.min(fuel.price),
                    None => fuel.price,
                });
            }
        }
    }

    summary
}
