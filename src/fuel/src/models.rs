use serde::{Deserialize, Serialize};

pub const DEFAULT_RADIUS_KM: u32 = 5;
pub const MIN_RADIUS_KM: u32 = 1;
pub const MAX_RADIUS_KM: u32 = 10;
pub const MISE_PORTAL_URL: &str = "https://carburanti.mise.gov.it/ospzSearch";

#[derive(Debug, Clone, Deserialize)]
pub struct FuelSearchRequest {
    pub location: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub radius: Option<u32>,
    pub fuel_type: Option<String>,
    pub service: Option<String>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceFilter {
    All,
    SelfService,
    Served,
}

impl ServiceFilter {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(Self::All),
            Some(val) => match val.to_ascii_lowercase().as_str() {
                "all" | "tutti" => Ok(Self::All),
                "self" | "self-service" => Ok(Self::SelfService),
                "served" | "servito" => Ok(Self::Served),
                other => Err(format!(
                    "Invalid service filter '{}': expected all, self, or served.",
                    other
                )),
            },
        }
    }

    pub fn matches(self, is_self: bool) -> bool {
        match self {
            Self::All => true,
            Self::SelfService => is_self,
            Self::Served => !is_self,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Price,
    Distance,
}

impl SortOrder {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(Self::Price),
            Some(val) => match val.to_ascii_lowercase().as_str() {
                "price" | "prezzo" => Ok(Self::Price),
                "distance" | "distanza" => Ok(Self::Distance),
                other => Err(format!(
                    "Invalid sort order '{}': expected price or distance.",
                    other
                )),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LocationInput {
    Coordinates {
        lat: f64,
        lng: f64,
        query_label: String,
    },
    PlaceName(String),
}

#[derive(Debug, Clone)]
pub struct NormalizedFuelQuery {
    pub location: LocationInput,
    pub radius_km: u32,
    pub fuel_type: Option<String>,
    pub service: ServiceFilter,
    pub sort: SortOrder,
}

impl NormalizedFuelQuery {
    pub fn from_request(req: FuelSearchRequest) -> Result<Self, String> {
        let radius_km = req.radius.unwrap_or(DEFAULT_RADIUS_KM);
        if !(MIN_RADIUS_KM..=MAX_RADIUS_KM).contains(&radius_km) {
            return Err(format!(
                "Radius must be between {} and {} km.",
                MIN_RADIUS_KM, MAX_RADIUS_KM
            ));
        }

        let service = ServiceFilter::parse(req.service.as_deref())?;
        let sort = SortOrder::parse(req.sort.as_deref())?;
        let fuel_type = req
            .fuel_type
            .as_deref()
            .map(str::trim)
            .filter(|s| {
                !s.is_empty() && !s.eq_ignore_ascii_case("all") && !s.eq_ignore_ascii_case("tutti")
            })
            .map(|s| s.to_ascii_lowercase());

        let location = match (req.lat, req.lng) {
            (Some(lat), Some(lng)) => {
                validate_coordinates(lat, lng)?;
                let query_label = req
                    .location
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("{:.5}, {:.5}", lat, lng));
                LocationInput::Coordinates {
                    lat,
                    lng,
                    query_label,
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                return Err("Both 'lat' and 'lng' must be provided together.".to_string());
            }
            (None, None) => {
                let raw = req.location.unwrap_or_default();
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return Err(
                        "Specify a location (city, address, or 'lat, lng' coordinates)."
                            .to_string(),
                    );
                }
                if let Some((lat, lng)) = parse_coordinates_str(trimmed) {
                    LocationInput::Coordinates {
                        lat,
                        lng,
                        query_label: format!("{:.5}, {:.5}", lat, lng),
                    }
                } else {
                    LocationInput::PlaceName(trimmed.to_string())
                }
            }
        };

        Ok(Self {
            location,
            radius_km,
            fuel_type,
            service,
            sort,
        })
    }
}

pub fn validate_coordinates(lat: f64, lng: f64) -> Result<(), String> {
    if !lat.is_finite() || !lng.is_finite() {
        return Err("Coordinates must be finite numbers.".to_string());
    }
    if !(-90.0..=90.0).contains(&lat) {
        return Err("Latitude must be between -90 and 90.".to_string());
    }
    if !(-180.0..=180.0).contains(&lng) {
        return Err("Longitude must be between -180 and 180.".to_string());
    }
    Ok(())
}

pub fn parse_coordinates_str(raw: &str) -> Option<(f64, f64)> {
    let parts: Vec<&str> = if raw.contains(',') {
        raw.split(',').map(str::trim).collect()
    } else if raw.contains(';') {
        raw.split(';').map(str::trim).collect()
    } else {
        raw.split_whitespace().collect()
    };

    if parts.len() != 2 {
        return None;
    }

    let lat = parts[0].parse::<f64>().ok()?;
    let lng = parts[1].parse::<f64>().ok()?;
    validate_coordinates(lat, lng).ok()?;
    Some((lat, lng))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Coordinates {
    pub lat: f64,
    pub lng: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelPrice {
    pub name: String,
    pub price: f64,
    pub is_self: bool,
    pub fuel_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelStation {
    pub id: u64,
    pub name: String,
    pub brand: String,
    pub address: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub distance_km: Option<f64>,
    pub updated_at: Option<String>,
    pub min_price: Option<f64>,
    pub fuels: Vec<FuelPrice>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FuelSummary {
    pub lowest_benzina: Option<f64>,
    pub lowest_gasolio: Option<f64>,
    pub lowest_gpl: Option<f64>,
    pub lowest_metano: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelSearchResponse {
    pub query: String,
    pub resolved_location: String,
    pub center: Coordinates,
    pub radius_km: u32,
    pub elapsed_ms: u64,
    pub total_stations: usize,
    pub summary: FuelSummary,
    pub stations: Vec<FuelStation>,
    pub source: String,
}

// --- Upstream MISE Osservaprezzi DTOs ---

#[derive(Debug, Serialize)]
pub(crate) struct MiseZoneRequest {
    pub points: Vec<Coordinates>,
    pub radius: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MiseZoneResponse {
    pub success: bool,
    pub center: Option<Coordinates>,
    #[serde(default)]
    pub results: Vec<MiseStation>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MiseStation {
    pub id: u64,
    pub name: Option<String>,
    pub brand: Option<String>,
    pub address: Option<String>,
    pub location: Option<Coordinates>,
    pub insert_date: Option<String>,
    pub distance: Option<serde_json::Value>,
    #[serde(default)]
    pub fuels: Vec<MiseFuel>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MiseFuel {
    pub price: f64,
    pub name: String,
    pub fuel_id: Option<i32>,
    #[serde(default)]
    pub is_self: bool,
}

// --- Upstream Nominatim Geocoding DTO ---

#[derive(Debug, Deserialize)]
pub(crate) struct NominatimPlace {
    pub lat: String,
    pub lon: String,
    pub display_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_coordinate_strings_and_rejects_invalid_ones() {
        assert_eq!(
            parse_coordinates_str("41.9028, 12.4964"),
            Some((41.9028, 12.4964))
        );
        assert_eq!(
            parse_coordinates_str("45.4642 9.1900"),
            Some((45.4642, 9.19))
        );
        assert_eq!(
            parse_coordinates_str("45.4642;9.1900"),
            Some((45.4642, 9.19))
        );
        assert_eq!(parse_coordinates_str("95.0, 12.0"), None);
        assert_eq!(parse_coordinates_str("Milano"), None);
        assert_eq!(parse_coordinates_str("41.9028"), None);
    }

    #[test]
    fn validates_radius_and_filters() {
        let bad_radius = FuelSearchRequest {
            location: Some("Roma".to_string()),
            lat: None,
            lng: None,
            radius: Some(25),
            fuel_type: None,
            service: None,
            sort: None,
        };
        assert!(NormalizedFuelQuery::from_request(bad_radius).is_err());

        let valid = FuelSearchRequest {
            location: Some("41.9028, 12.4964".to_string()),
            lat: None,
            lng: None,
            radius: Some(5),
            fuel_type: Some("Benzina".to_string()),
            service: Some("self".to_string()),
            sort: Some("distance".to_string()),
        };
        let norm = NormalizedFuelQuery::from_request(valid).unwrap();
        assert_eq!(norm.radius_km, 5);
        assert_eq!(norm.fuel_type.as_deref(), Some("benzina"));
        assert_eq!(norm.service, ServiceFilter::SelfService);
        assert_eq!(norm.sort, SortOrder::Distance);
        assert!(matches!(norm.location, LocationInput::Coordinates { .. }));
    }
}
